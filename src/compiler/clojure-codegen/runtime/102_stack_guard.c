/*
 * Native stack guard: catchable java.lang.StackOverflowError (#1100).
 *
 * The prologue of every generated function entry compares the machine stack
 * pointer with `cljn_stack_limit` and calls cljn_throw_stack_overflow below
 * it. The throw happens at that safepoint, through the normal cljn_throw path,
 * so cljn_try restores the shadow stack and the no-GC nesting as for any other
 * exception; no longjmp leaves a signal handler.
 *
 * The limit is computed when the compiled core installs its overflow hook:
 * the top of the main-thread stack (the `[stack]` line of /proc/self/maps, or
 * the current frame where that file is unavailable) minus RLIMIT_STACK, plus
 * STACK_GUARD_RESERVE for the runtime's C frames below the deepest checked
 * generated frame. While the hook builds the error, the limit drops to
 * STACK_GUARD_FLOOR, and the handler that catches it raises the limit again.
 * An unlimited or unknown stack limit leaves the guard disabled (limit 0).
 *
 * Recursion inside the C runtime (printing, equality, hashing or GC marking of
 * deeply nested values) is not checked. A SIGSEGV handler on an alternate
 * signal stack recognizes a fault in the guard zone and exits 1 with the
 * diagnostic below; that path is not catchable. Other faults keep the default
 * action. Threads other than the main thread are not guarded.
 *
 * ABI: `cljn_stack_limit` is read by generated code through `stack_limit_data`
 * in clojure-codegen/src/runtime_abi.rs; its type is a pointer-sized unsigned
 * address.
 * GC: the installed hook is a permanent root marked by gc_mark_stack_guard.
 */
#include <fcntl.h>
#include <signal.h>
#include <sys/resource.h>

/* Bytes kept below the checked limit for C runtime frames and the hook. */
#define STACK_GUARD_RESERVE ((uintptr_t)256 * 1024)
/* Bytes above the stack bottom where the limit sits while the hook runs. */
#define STACK_GUARD_FLOOR ((uintptr_t)64 * 1024)
/* Bytes below the stack bottom still treated as a stack overflow fault: the
 * kernel's default stack guard gap. */
#define STACK_GUARD_GAP ((uintptr_t)1024 * 1024)
/* Size of the alternate signal stack of the SIGSEGV fallback. */
#define STACK_GUARD_ALT_SIZE ((size_t)64 * 1024)

/* INVARIANT: 0 (disabled) or an address above the stack bottom; generated
 * code throws StackOverflowError when the stack pointer is below it. */
uintptr_t cljn_stack_limit = 0;
/* INVARIANT: the limit outside overflow handling; 0 while disabled. */
static uintptr_t stack_guard_armed = 0;
/* INVARIANT: the lowered limit used while the hook builds the error. */
static uintptr_t stack_guard_floor = 0;
/* INVARIANT: lowest address of the main-thread stack, or 0 if unknown. */
static uintptr_t stack_guard_bottom = 0;
/* Compiled-core function of no arguments that throws StackOverflowError, or
 * 0 before the core installs it. GC: a permanent root once installed. */
static Value stack_overflow_hook = 0;

/* The value of the lowercase hexadecimal digits at `*text`, advancing
 * `*text` past them. Pure; strtoull is avoided because its locale tables add
 * resident pages to every program. Overflow wraps, as maps addresses fit. */
static uintptr_t stack_guard_hex(const char **text) {
    uintptr_t value = 0;
    for (;;) {
        char c = **text;
        uintptr_t digit;
        if (c >= '0' && c <= '9') {
            digit = (uintptr_t)(c - '0');
        } else if (c >= 'a' && c <= 'f') {
            digit = (uintptr_t)(c - 'a' + 10);
        } else {
            return value;
        }
        value = value * 16 + digit;
        (*text)++;
    }
}

/* The end address of a /proc/self/maps `line` naming `[stack]`, or 0 for any
 * other line. Pure: no allocation or I/O. */
static uintptr_t stack_guard_maps_top(const char *line) {
    if (strstr(line, "[stack]") == NULL) {
        return 0;
    }
    const char *cursor = line;
    stack_guard_hex(&cursor);
    if (cursor == line || *cursor != '-') {
        return 0;
    }
    cursor++;
    return stack_guard_hex(&cursor);
}

/* The armed limit for a stack whose highest address is `top` and whose size
 * limit is `size` bytes, or 0 when the stack is too small to keep the reserve
 * or `top` cannot hold `size` bytes. Pure. */
static uintptr_t stack_guard_limit_for(uintptr_t top, uintptr_t size) {
    if (size <= 2 * STACK_GUARD_RESERVE || top <= size) {
        return 0;
    }
    return top - size + STACK_GUARD_RESERVE;
}

/* Bytes of /proc/self/maps text held at once while scanning it. */
#define STACK_GUARD_MAPS_CHUNK 4096

/* Move the unfinished last line of `buffer[0..length)` to the front and
 * return its length; scan every complete line for the `[stack]` end, raising
 * `*top` to it. A line that fills the whole buffer is dropped. Pure. */
static size_t stack_guard_scan_lines(char *buffer, size_t length, uintptr_t *top) {
    buffer[length] = '\0';
    char *line = buffer;
    char *newline = strchr(line, '\n');
    while (newline != NULL) {
        *newline = '\0';
        uintptr_t found = stack_guard_maps_top(line);
        if (found > *top) {
            *top = found;
        }
        line = newline + 1;
        newline = strchr(line, '\n');
    }
    size_t kept = length - (size_t)(line - buffer);
    if (kept == STACK_GUARD_MAPS_CHUNK) {
        return 0;
    }
    memmove(buffer, line, kept);
    return kept;
}

/* The highest `[stack]` end in the maps text read from `fd` until end of
 * file or a read error, or `top` when none is above it. Uses a stack buffer
 * and read(2) rather than stdio, whose stream buffers raise the resident
 * size of every program by about 100 KiB. */
static uintptr_t stack_guard_scan_maps(int fd, uintptr_t top) {
    char buffer[STACK_GUARD_MAPS_CHUNK + 1];
    size_t kept = 0;
    ssize_t got = read(fd, buffer, STACK_GUARD_MAPS_CHUNK);
    while (got > 0) {
        kept = stack_guard_scan_lines(buffer, kept + (size_t)got, &top);
        got = read(fd, buffer + kept, STACK_GUARD_MAPS_CHUNK - kept);
    }
    return top;
}

/* The highest address of the main-thread stack: the `[stack]` mapping end
 * when /proc/self/maps lists it, otherwise the address of this frame, which
 * underestimates the used part by the caller's frames and the environment
 * block. Reads one file; failures fall back silently. */
static uintptr_t stack_guard_top(void) {
    /* SAFETY: the frame address, unlike a local's, stays on the machine stack
     * under sanitizers that move locals to a fake stack. */
    uintptr_t top = (uintptr_t)__builtin_frame_address(0);
    int fd = open("/proc/self/maps", O_RDONLY);
    if (fd < 0) {
        return top;
    }
    top = stack_guard_scan_maps(fd, top);
    close(fd);
    return top;
}

/* Exit 1 with the overflow diagnostic when SIGSEGV faulted in the stack guard
 * zone, the native recursion that no prologue check caught. Any other fault
 * returns; SA_RESETHAND has restored the default action, so the faulting
 * access repeats and terminates the process as before. Async-signal-safe:
 * only write(2) and _exit(2). */
static void stack_guard_on_segv(int signal_number, siginfo_t *info, void *context) {
    (void)signal_number;
    (void)context;
    uintptr_t address = (uintptr_t)info->si_addr;
    uintptr_t low = stack_guard_bottom > STACK_GUARD_GAP ? stack_guard_bottom - STACK_GUARD_GAP : 0;
    if (stack_guard_bottom == 0 || address < low || address >= stack_guard_armed) {
        return;
    }
    static const char message[] =
        "erro: java.lang.StackOverflowError: estouro da pilha nativa dentro do runtime\n";
    ssize_t written = write(STDERR_FILENO, message, sizeof message - 1);
    (void)written;
    _exit(1);
}

/* Install the SIGSEGV fallback on a malloc'd alternate stack. The stack is
 * permanent and never freed. A failed allocation or system call leaves the
 * default SIGSEGV action; the prologue check still works. */
static void stack_guard_install_segv(void) {
    stack_t alternate;
    alternate.ss_sp = malloc(STACK_GUARD_ALT_SIZE);
    if (alternate.ss_sp == NULL) {
        return;
    }
    alternate.ss_size = STACK_GUARD_ALT_SIZE;
    alternate.ss_flags = 0;
    if (sigaltstack(&alternate, NULL) != 0) {
        free(alternate.ss_sp);
        return;
    }
    struct sigaction action;
    memset(&action, 0, sizeof action);
    action.sa_sigaction = stack_guard_on_segv;
    action.sa_flags = SA_SIGINFO | SA_ONSTACK | SA_RESETHAND;
    sigemptyset(&action.sa_mask);
    if (sigaction(SIGSEGV, &action, NULL) != 0) {
        /* The alternate stack stays installed but unused. */
        return;
    }
}

/* Compute the limits of the main-thread stack and install the SIGSEGV
 * fallback, once. An unlimited or unreadable RLIMIT_STACK keeps the guard
 * disabled. */
static void stack_guard_arm(void) {
    if (stack_guard_armed != 0) {
        return;
    }
    struct rlimit limit;
    if (getrlimit(RLIMIT_STACK, &limit) != 0 || limit.rlim_cur == RLIM_INFINITY) {
        return;
    }
    uintptr_t top = stack_guard_top();
    uintptr_t armed = stack_guard_limit_for(top, (uintptr_t)limit.rlim_cur);
    if (armed == 0) {
        return;
    }
    stack_guard_bottom = armed - STACK_GUARD_RESERVE;
    stack_guard_floor = stack_guard_bottom + STACK_GUARD_FLOOR;
    stack_guard_armed = armed;
    cljn_stack_limit = armed;
    stack_guard_install_segv();
}

/* Raise the limit back to its armed value after an exception unwound to a
 * handler; called by try_restore. Does not allocate. */
static void stack_guard_rearm(void) {
    cljn_stack_limit = stack_guard_armed;
}

/*
 * `(__cljn-stack-overflow-hook! f)`: installs `f`, a function of no arguments
 * that throws java.lang.StackOverflowError, and arms the guard of the calling
 * thread's stack; returns nil. Reads /proc/self/maps once and allocates the
 * alternate signal stack on the first call. ABI: counterpart
 * `set_stack_overflow_hook` in clojure-codegen/src/runtime_abi.rs.
 */
Value cljn_set_stack_overflow_hook(Value f) {
    stack_overflow_hook = f;
    stack_guard_arm();
    return NIL;
}

/*
 * Throw java.lang.StackOverflowError through the installed hook. Generated
 * prologues call it when the stack pointer is below `cljn_stack_limit`.
 *
 * Lowers the limit to the floor so the hook has room to build the error;
 * the handler that catches it raises the limit again. Fatal, with the
 * Portuguese diagnostic, when no hook is installed, when the hook itself
 * overflows, or when the hook returns. Never returns.
 * ABI: counterpart `throw_stack_overflow` in clojure-codegen/src/runtime_abi.rs.
 */
void cljn_throw_stack_overflow(void) {
    int overflowing_hook = stack_guard_armed != 0 && cljn_stack_limit == stack_guard_floor;
    if (stack_overflow_hook == 0 || overflowing_hook) {
        die("java.lang.StackOverflowError: estouro da pilha nativa");
    }
    cljn_stack_limit = stack_guard_floor;
    call_fn0(stack_overflow_hook);
    die("java.lang.StackOverflowError: o hook de estouro da pilha retornou");
}

/* Mark the installed overflow hook. */
static void gc_mark_stack_guard(void) {
    if (stack_overflow_hook != 0) {
        gc_mark(stack_overflow_hook);
    }
}
