
/*
 * Child processes for clojure.java.shell/sh and ProcessHandle (#993).
 *
 * cljn_process_run starts a program from argv, with optional stdin text,
 * working directory and environment, waits for it, and returns its exit status
 * and captured output, as clojure.java.shell/sh does on the JVM. The parent
 * writes stdin and drains stdout and stderr with poll(2), so a child that fills
 * one pipe while the parent writes another never deadlocks. The runtime is
 * single-threaded (ADR-0023): the call blocks until the child exits.
 *
 * Ownership: the argv, envp and stdin copies and the output buffers are
 * malloc'd and freed here; every descriptor is closed before return.
 * GC: no Value is allocated between the copies of the arguments and the exit of
 * the child; the result is then built in a no-GC region.
 *
 * cljn_process_control ends the process for System/exit and suspends it for
 * Thread/sleep (#606), neither allocating, and reads the clocks of
 * System/nanoTime (#999) and System/currentTimeMillis, moved here from
 * 82_math.c so that reading them does not link libm (#1207).
 */
#include <fcntl.h>
#include <limits.h>
#include <poll.h>
#include <signal.h>
#include <sys/wait.h>
#include <time.h>
extern char **environ; /* POSIX; also declared by 130_io.c */

/* A growable byte buffer for one captured stream. */
typedef struct {
    char *p;
    size_t len;
    size_t cap;
} ProcBuf;

/* The C copies of one cljn_process_run request: NULL-terminated argv and envp
 * (envp NULL to inherit the environment), stdin text (NULL to close stdin at
 * once) and working directory (NULL for the current one). */
typedef struct {
    char **argv;
    char **envp;
    char *in;
    size_t in_len;
    char *dir;
} ProcRequest;

/* The parent's ends of the child's stdin, stdout and stderr pipes; -1 once
 * closed. */
typedef struct {
    int in, out, err;
} ProcPipes;

/* Appends `n` bytes at `src` to `b`, doubling its capacity as needed. */
static void proc_buf_append(ProcBuf *b, const char *src, size_t n) {
    if (b->len + n > b->cap) {
        size_t cap = b->cap ? b->cap : 4096;
        while (cap < b->len + n) cap *= 2;
        b->p = (char *)xrealloc(b->p, cap);
        b->cap = cap;
    }
    memcpy(b->p + b->len, src, n);
    b->len += n;
}

/* A NULL-terminated malloc'd array of C copies of the strings of vector `v`,
 * or NULL for NIL. Fatal for another value or a non-string item; the compiled
 * core validates both first. */
static char **proc_cstrings(Value v) {
    if (v == NIL) return NULL;
    if (obj_type(v) != T_VEC) die("process-run: esperava vetor de strings");
    int64_t n = FIX(cljn_count(v));
    char **out = (char **)xalloc(sizeof(char *) * (size_t)(n + 1));
    for (int64_t i = 0; i < n; i++) {
        Value s = cljn_nth(v, MK_FIX(i));
        if (obj_type(s) != T_STR) die("process-run: esperava vetor de strings");
        out[i] = io_cstr(s);
    }
    out[n] = NULL;
    return out;
}

/* Frees a proc_cstrings array; NULL is a no-op. */
static void proc_free_cstrings(char **v) {
    if (v == NULL) return;
    for (char **p = v; *p != NULL; p++) free(*p);
    free(v);
}

/* Frees the C copies of request `r`. */
static void proc_request_free(ProcRequest *r) {
    proc_free_cstrings(r->argv);
    proc_free_cstrings(r->envp);
    free(r->in);
    free(r->dir);
}

/* Closes descriptor `*fd` once and marks it closed. */
static void proc_close(int *fd) {
    if (*fd >= 0) {
        close(*fd);
        *fd = -1;
    }
}

/* In the child: wires the pipe ends `in`, `out` and `err` to descriptors 0, 1
 * and 2, enters the request's directory and replaces the process image. A
 * failure writes its errno to `report`, a close-on-exec pipe, and exits 127.
 * Only async-signal-safe calls, besides execvp's PATH search. */
static void proc_child(const ProcRequest *r, int in, int out, int err, int report) {
    if (dup2(in, 0) < 0 || dup2(out, 1) < 0 || dup2(err, 2) < 0) goto failed;
    if (r->dir != NULL && chdir(r->dir) != 0) goto failed;
    if (r->envp != NULL) environ = r->envp;
    execvp(r->argv[0], r->argv);
failed: {
    int e = errno;
    ssize_t ignored = write(report, &e, sizeof e);
    (void)ignored;
    _exit(127);
}
}

/* Reads what is available on `*fd` into `b`, closing `*fd` at end of stream. */
static void proc_drain(int *fd, ProcBuf *b) {
    char chunk[16384];
    ssize_t n = read(*fd, chunk, sizeof chunk);
    if (n > 0) {
        proc_buf_append(b, chunk, (size_t)n);
    } else if (n == 0 || errno != EINTR) {
        proc_close(fd);
    }
}

/* Writes the next part of the stdin text `in` from offset `*off`, closing
 * `*fd` once all is written or the child closed its end (EPIPE). */
static void proc_feed(int *fd, const char *in, size_t len, size_t *off) {
    ssize_t n = write(*fd, in + *off, len - *off);
    if (n > 0) *off += (size_t)n;
    if ((n < 0 && errno != EINTR && errno != EAGAIN) || *off >= len) proc_close(fd);
}

/* Exchanges data with the child until both of its outputs end: feeds stdin
 * from `r` and collects stdout into `out` and stderr into `err`.
 * INVARIANT: SIGPIPE is ignored by the caller, so a child that exits before
 * reading its stdin turns the write into EPIPE instead of killing the runtime. */
static void proc_exchange(ProcPipes *p, const ProcRequest *r, ProcBuf *out, ProcBuf *err) {
    size_t off = 0;
    while (p->out >= 0 || p->err >= 0) {
        struct pollfd fds[3] = {{p->out, POLLIN, 0}, {p->err, POLLIN, 0}, {p->in, POLLOUT, 0}};
        if (poll(fds, 3, -1) < 0) {
            if (errno == EINTR) continue;
            die("process-run: poll falhou");
        }
        if (fds[0].revents) proc_drain(&p->out, out);
        if (fds[1].revents) proc_drain(&p->err, err);
        if (fds[2].revents) proc_feed(&p->in, r->in, r->in_len, &off);
    }
    proc_close(&p->in);
}

/* The exit value of wait status `status`: the exit code, or 128 plus the
 * signal for a child killed by a signal, as java.lang.Process reports it. */
static int64_t proc_exit_value(int status) {
    if (WIFEXITED(status)) return WEXITSTATUS(status);
    if (WIFSIGNALED(status)) return 128 + WTERMSIG(status);
    return -1;
}

/* Waits for child `pid`, retrying on EINTR; returns its wait status. */
static int proc_wait(pid_t pid) {
    int status = 0;
    while (waitpid(pid, &status, 0) < 0 && errno == EINTR) {
    }
    return status;
}

/* The result vector [exit out err] of a finished child.
 * GC: built in a no-GC region, so the strings need no roots. */
static Value proc_result(int64_t exit_value, const ProcBuf *out, const ProcBuf *err) {
    gc_disabled++;
    Value v = cljn_conj(cljn_vec_empty(), MK_FIX(exit_value));
    v = cljn_conj(v, cljn_str_from(out->p ? out->p : "", (long)out->len));
    v = cljn_conj(v, cljn_str_from(err->p ? err->p : "", (long)err->len));
    gc_disabled--;
    return v;
}

/* The JVM-style text of a failed start, `error=N, <strerror>`. */
static Value proc_start_error(int e) {
    char text[256];
    int n = snprintf(text, sizeof text, "error=%d, %s", e, strerror(e));
    return cljn_str_from(text, n < 0 ? 0 : (long)n);
}

/* Creates the stdin, stdout, stderr and start-report pipes of a child, all
 * close-on-exec; returns 0, or -1 with errno set after closing any created. */
static int proc_pipes(int fds[4][2]) {
    for (int i = 0; i < 4; i++) {
        if (pipe(fds[i]) != 0 || fcntl(fds[i][0], F_SETFD, FD_CLOEXEC) != 0 ||
            fcntl(fds[i][1], F_SETFD, FD_CLOEXEC) != 0) {
            int e = errno;
            for (int j = 0; j < i; j++) {
                close(fds[j][0]);
                close(fds[j][1]);
            }
            errno = e;
            return -1;
        }
    }
    return 0;
}

/* The errno a starting child wrote to its report pipe `fd`, or 0 when exec
 * succeeded and closed the pipe; closes `fd`. */
static int proc_start_report(int fd) {
    int e = 0;
    ssize_t n;
    do {
        n = read(fd, &e, sizeof e);
    } while (n < 0 && errno == EINTR);
    close(fd);
    return n == (ssize_t)sizeof e ? e : 0;
}

/* Closes the parent's ends of every pipe in `p`. */
static void proc_close_pipes(ProcPipes *p) {
    proc_close(&p->in);
    proc_close(&p->out);
    proc_close(&p->err);
}

/* Starts request `r` in a child with the pipes `fds`, closing the child's ends
 * in the parent and storing the parent's ends in `p`. Returns the child's pid,
 * or -1 with `*start_errno` set when fork, chdir or exec failed. */
static pid_t proc_start(const ProcRequest *r, int fds[4][2], ProcPipes *p, int *start_errno) {
    pid_t pid = fork();
    if (pid == 0) proc_child(r, fds[0][0], fds[1][1], fds[2][1], fds[3][1]);
    *start_errno = pid < 0 ? errno : 0;
    close(fds[0][0]);
    close(fds[1][1]);
    close(fds[2][1]);
    close(fds[3][1]);
    *p = (ProcPipes){fds[0][1], fds[1][0], fds[2][0]};
    if (pid < 0) {
        close(fds[3][0]);
        return -1;
    }
    *start_errno = proc_start_report(fds[3][0]);
    if (*start_errno != 0) {
        proc_wait(pid);
        return -1;
    }
    return pid;
}

/* Runs request `r` to completion (see cljn_process_run). Returns the result
 * vector, or the start-error string when the pipes, fork, chdir or exec fail. */
static Value proc_run(const ProcRequest *r) {
    int fds[4][2], start_errno = 0;
    if (proc_pipes(fds) != 0) return proc_start_error(errno);
    ProcPipes p;
    pid_t pid = proc_start(r, fds, &p, &start_errno);
    if (pid < 0) {
        proc_close_pipes(&p);
        return proc_start_error(start_errno);
    }
    if (r->in == NULL) {
        proc_close(&p.in);
    } else {
        /* A blocking write of more than a pipe's capacity would wait for a
         * child that is itself blocked writing a full stdout. */
        fcntl(p.in, F_SETFL, O_NONBLOCK);
    }
    ProcBuf out = {0}, err = {0};
    proc_exchange(&p, r, &out, &err);
    Value v = proc_result(proc_exit_value(proc_wait(pid)), &out, &err);
    free(out.p);
    free(err.p);
    return v;
}

/*
 * Run program `argv` (a vector of strings, the program first) to completion.
 * `options` is the vector [in dir env]: `in` the stdin text or nil to close
 * stdin at once, `dir` the working directory or nil, `env` a vector of
 * "NAME=value" strings that replaces the environment, or nil to inherit it.
 *
 * Returns the vector [exit out err] of the exit value (the code, or 128 plus
 * the signal) and the captured UTF-8 stdout and stderr, or a string
 * `error=N, <strerror>` when the child cannot start (missing program, bad
 * directory), which the compiled core raises as IOException.
 * Blocks until the child exits; output is buffered in memory.
 * GC: every argument is copied before the fork; see the header.
 * ABI: counterpart `process_run` in clojure-codegen/src/runtime_abi.rs (binary).
 */
Value cljn_process_run(Value argv, Value options) {
    if (obj_type(argv) != T_VEC || FIX(cljn_count(argv)) < 1) die("process-run: argv vazio");
    if (obj_type(options) != T_VEC || FIX(cljn_count(options)) != 3) die("process-run: opções inválidas");
    Value in = cljn_nth(options, MK_FIX(0)), dir = cljn_nth(options, MK_FIX(1));
    ProcRequest r = {proc_cstrings(argv), proc_cstrings(cljn_nth(options, MK_FIX(2))),
                     in == NIL ? NULL : io_cstr(in), in == NIL ? 0 : ((Str *)in)->len,
                     dir == NIL ? NULL : io_cstr(dir)};
    void (*saved)(int) = signal(SIGPIPE, SIG_IGN);
    Value result = proc_run(&r);
    signal(SIGPIPE, saved);
    proc_request_free(&r);
    return result;
}

/*
 * Facts about the running process for ProcessHandle and System/getProperty
 * (#993): the vector [pid os-name os-arch] of its process id and the JVM names
 * of the operating system ("Linux", "Mac OS X") and architecture ("amd64",
 * "aarch64") the runtime was compiled for. Allocates a small vector.
 * ABI: counterpart `process_info` in clojure-codegen/src/runtime_abi.rs
 * (nullary).
 */
Value cljn_process_info(void) {
#if defined(__APPLE__)
    static const char os_name[] = "Mac OS X";
#elif defined(__linux__)
    static const char os_name[] = "Linux";
#else
    static const char os_name[] = "Unknown";
#endif
#if defined(__x86_64__)
    static const char os_arch[] = "amd64";
#elif defined(__aarch64__)
    static const char os_arch[] = "aarch64";
#else
    static const char os_arch[] = "unknown";
#endif
    gc_disabled++;
    Value v = cljn_conj(cljn_vec_empty(), num_long((int64_t)getpid()));
    v = cljn_conj(v, cljn_str_from(os_name, (long)strlen(os_name)));
    v = cljn_conj(v, cljn_str_from(os_arch, (long)strlen(os_arch)));
    gc_disabled--;
    return v;
}

/* The operation codes of `__cljn-process-control`, matching the compiled core.
 * ABI: keep in sync with core_compiled.clj. */
enum {
    PROC_EXIT = 0,
    PROC_SLEEP = 1,
    PROC_NANO_TIME = 2,
    PROC_CURRENT_TIME_MILLIS = 3
};

/* `System.nanoTime()`: nanoseconds of the C11 calendar clock, meaningful only
 * as the difference of two readings, as on the JVM. The runtime builds as
 * strict C11, which hides the monotonic clock_gettime, so a clock step shifts a
 * measured interval. A clock that cannot be read is fatal. Allocates nothing. */
static int64_t java_nano_time(void) {
    struct timespec now;
    if (timespec_get(&now, TIME_UTC) != TIME_UTC) {
        die("System/nanoTime: relógio indisponível");
    }
    return (int64_t)now.tv_sec * 1000000000 + (int64_t)now.tv_nsec;
}
/* Nanoseconds in one millisecond. */
#define PROC_NANOS_PER_MILLI 1000000

/* Suspends the process for at least `millis` milliseconds with poll(2), in
 * chunks that fit its int timeout. An interrupted wait resumes for the time
 * left on the clock of `System/nanoTime`; a deadline past that clock's range
 * saturates. A failed poll other than EINTR is
 * fatal. Allocates nothing. */
static void proc_sleep_millis(int64_t millis) {
    int64_t now = java_nano_time();
    int64_t span = millis > (INT64_MAX - now) / PROC_NANOS_PER_MILLI
                       ? INT64_MAX - now
                       : millis * PROC_NANOS_PER_MILLI;
    int64_t deadline = now + span;
    int64_t left = millis;
    while (left > 0) {
        int chunk = left > INT_MAX ? INT_MAX : (int)left;
        if (poll(NULL, 0, chunk) < 0 && errno != EINTR) {
            die("Thread/sleep: falha ao suspender o processo");
        }
        int64_t remaining = deadline - java_nano_time();
        left = remaining <= 0 ? 0 : (remaining + PROC_NANOS_PER_MILLI - 1) / PROC_NANOS_PER_MILLI;
    }
}

/*
 * `(__cljn-process-control op a b)`: PROC_EXIT flushes stdout and stderr and
 * ends the process with status `a`, an int, without unwinding, so no `finally`
 * runs, as System/exit does on the JVM. PROC_SLEEP suspends the process for `a`
 * milliseconds, a non-negative fixnum or boxed Long, and returns nil; `b` is ignored, since the
 * compiled core rounds Thread/sleep's nanoseconds up to a millisecond.
 * PROC_NANO_TIME and PROC_CURRENT_TIME_MILLIS ignore `a` and `b` and return the
 * Long of `System/nanoTime` and of `System/currentTimeMillis`, the milliseconds
 * since the Unix epoch. The core validates the operands; a non-fixnum code or
 * non-Long operand is fatal. GC: a clock allocates its boxed Long only past the
 * fixnum range; the other operations allocate nothing. ABI: counterpart
 * `process_control` in clojure-codegen/src/runtime_abi.rs (ternary).
 */
Value cljn_process_control(Value op, Value a, Value b) {
    (void)b;
    if (!IS_FIX(op) || !num_is_int64(a)) {
        die("controle de processo: operando inválido");
    }
    if (FIX(op) == PROC_NANO_TIME) return num_long(java_nano_time());
    if (FIX(op) == PROC_CURRENT_TIME_MILLIS) {
        return num_long(java_nano_time() / PROC_NANOS_PER_MILLI);
    }
    int64_t n = num_int64(a);
    if (FIX(op) == PROC_EXIT) {
        fflush(stdout);
        fflush(stderr);
        exit((int)n);
    }
    if (FIX(op) != PROC_SLEEP || n < 0) {
        die("controle de processo: operação inválida");
    }
    proc_sleep_millis(n);
    return NIL;
}
