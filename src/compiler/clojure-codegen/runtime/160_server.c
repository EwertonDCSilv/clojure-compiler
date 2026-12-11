
/*
 * Loopback HTTP/1.1 provider (ADR-0013 Gate 4, §3/§4).
 *
 * A narrow synchronous socket provider that the Clojure service loop drives; the
 * C side never retains or invokes a Clojure closure. open/port/accept/respond/
 * close manage the listener and one connection; the bounded request read reuses
 * the strict parser (150_http.c). The listener binds 127.0.0.1 unless the caller
 * names an IPv4 address (#645); port 0 yields an ephemeral port readable through
 * getsockname.
 *
 * ABI: no descriptor, sockaddr, or FILE* becomes a Clojure integer or collection.
 * GC: the handle is a leaf whose sweep closes leaked descriptors; explicit close
 * is idempotent. Read/accept use timeouts so a stuck peer cannot hang the loop.
 *
 * SIGINT/SIGTERM become a stop request through a self-pipe once the server opens,
 * or once a program without a server calls process-stop-handler! (#647).
 *
 * Planned (ADR-0013): keep-alive, statistics, multi-request lifecycle, and the
 * 1000-cycle subprocess leak gate.
 */
#include <sys/socket.h>
#include <netinet/in.h>
#include <arpa/inet.h>
#include <poll.h>
#include <sys/time.h>
#include <signal.h>
#include <fcntl.h>

#define HTTP_ACCEPT_TIMEOUT_MS 30000
#define HTTP_READ_TIMEOUT_SEC 10

/* Self-pipe stop signalling (ADR-0013 §6). The handler only sets a flag and writes
 * one byte to the pipe; it does not allocate, touch the GC, or call Clojure. A full
 * pipe cannot lose the request because the atomic flag stays set. Single server per
 * process (P1), so process-global state is sufficient; the flag is also the
 * process-wide stop request (#647). */
static volatile sig_atomic_t g_http_stop = 0;
static int g_http_stop_pipe[2] = {-1, -1};
static int g_http_signals_installed = 0;
static void http_stop_handler(int sig) {
    (void)sig;
    g_http_stop = 1;
    if (g_http_stop_pipe[1] >= 0) {
        char b = 1;
        ssize_t r = write(g_http_stop_pipe[1], &b, 1);
        (void)r;
    }
}
/* Install the stop handler once. Without a pipe (descriptor exhaustion) the
 * signals still set the flag; only the wakeup of a blocked accept is lost, and
 * poll then returns on EINTR. */
static void http_install_signals(void) {
    if (g_http_signals_installed) return;
    g_http_signals_installed = 1;
    if (pipe(g_http_stop_pipe) == 0) {
        fcntl(g_http_stop_pipe[0], F_SETFL, O_NONBLOCK);
        fcntl(g_http_stop_pipe[1], F_SETFL, O_NONBLOCK);
    }
    /* ISO C signal(); the handler only flips an atomic flag and writes one byte. */
    signal(SIGINT, http_stop_handler);
    signal(SIGTERM, http_stop_handler);
}

/* (process-stop-handler!) -> nil. Installs the SIGINT/SIGTERM handler the HTTP
 * server uses, so a program without a server, such as a consumer loop, can poll
 * process-stop-requested? and leave through its normal path, running its
 * `finally` forms (#647). Afterwards those signals no longer terminate the
 * process. Idempotent; allocates nothing. */
Value cljn_process_stop_handler(void) {
    http_install_signals();
    return NIL;
}

/* (process-stop-requested?) -> boolean. True once SIGINT or SIGTERM arrived after
 * the handler was installed (by process-stop-handler! or http-server-open), or
 * after http-server-stop. Reads the atomic flag; allocates nothing (#647). */
Value cljn_process_stop_requested(void) {
    return g_http_stop ? TRUEV : FALSEV;
}

/* Build and throw a categorized network error.
 * GC: builds the map in a no-GC region, because its keyword arguments are
 * unrooted between allocations; the unwind restores `gc_disabled` (#477). */
static void net_throw(const char *kind, const char *op, int status, int err) {
    gc_disabled++;
    Value m = cljn_map_alloc(5);
    cljn_map_set(m, 0, cljn_kw("cljn.error/domain", 17), cljn_kw("http", 4));
    cljn_map_set(m, 1, cljn_kw("kind", 4), cljn_kw(kind, (long)strlen(kind)));
    cljn_map_set(m, 2, cljn_kw("operation", 9), cljn_kw(op, (long)strlen(op)));
    cljn_map_set(m, 3, cljn_kw("status", 6), MK_FIX(status));
    cljn_map_set(m, 4, cljn_kw("os-code", 7), MK_FIX(err));
    cljn_throw(m);
}

/*
 * Make the listener non-blocking and give it the read timeout (#477).
 *
 * accept is then tried before poll, and poll runs only when no connection is
 * pending. On Linux an accepted socket inherits SO_RCVTIMEO from the listener
 * but not O_NONBLOCK, so each connection is blocking with the read timeout
 * without per-connection syscalls (checked by test_server_reuses_request_buffer).
 */
static void http_configure_listener(int fd) {
    fcntl(fd, F_SETFL, fcntl(fd, F_GETFL) | O_NONBLOCK);
    struct timeval tv;
    tv.tv_sec = HTTP_READ_TIMEOUT_SEC;
    tv.tv_usec = 0;
    setsockopt(fd, SOL_SOCKET, SO_RCVTIMEO, &tv, sizeof tv);
}
/* Port number of `port_v`; dies unless it is a fixnum in 0..65535. */
static uint16_t http_port_of(Value port_v) {
    if (!IS_FIX(port_v)) die("http-server-open: porta deve ser inteiro");
    long port = FIX(port_v);
    if (port < 0 || port > 65535) die("http-server-open: porta fora de faixa");
    return (uint16_t)port;
}

/* IPv4 address of the dotted-quad string `host_v` (#645), in network byte order.
 * Throws :invalid-host for a non-string, an empty or over-long text, or any text
 * that inet_pton rejects (names such as "localhost" and IPv6 are not resolved).
 * GC: allocates only to build the thrown error. */
static uint32_t http_host_address(Value host_v) {
    char text[INET_ADDRSTRLEN];
    struct in_addr addr;
    if (obj_type(host_v) != T_STR) net_throw("invalid-host", "open", 500, 0);
    Str *host = (Str *)host_v;
    if (host->len == 0 || host->len >= sizeof text) net_throw("invalid-host", "open", 500, 0);
    memcpy(text, host->data, (size_t)host->len);
    text[host->len] = '\0';
    if (strlen(text) != (size_t)host->len || inet_pton(AF_INET, text, &addr) != 1) {
        net_throw("invalid-host", "open", 500, 0);
    }
    return addr.s_addr;
}

/* Bind `address` (network byte order) and `port`, listen with a SOMAXCONN backlog
 * (the kernel caps it at net.core.somaxconn) and return the server handle. The
 * server accepts one connection at a time on the serving thread, so pending
 * handshakes wait in this queue; a short queue made Linux drop the final ACK and
 * stall clients for a TCP retransmission (#344).
 * GC: collects once before allocating the handle, so the garbage of program
 * startup does not share the first budget cycle with the first requests and
 * inflate the peak heap (#577); callers keep live values rooted. */
static Value http_server_listen(uint32_t address, uint16_t port) {
    int fd = socket(AF_INET, SOCK_STREAM, 0);
    if (fd < 0) net_throw("socket-failed", "open", 500, errno);
    int one = 1;
    setsockopt(fd, SOL_SOCKET, SO_REUSEADDR, &one, sizeof one);
    struct sockaddr_in addr;
    memset(&addr, 0, sizeof addr);
    addr.sin_family = AF_INET;
    addr.sin_port = htons(port);
    addr.sin_addr.s_addr = address;
    if (bind(fd, (struct sockaddr *)&addr, sizeof addr) < 0) {
        int e = errno; close(fd);
        net_throw(e == EADDRINUSE ? "address-in-use" : "bind-failed", "bind", 500, e);
    }
    if (listen(fd, SOMAXCONN) < 0) { int e = errno; close(fd); net_throw("listen-failed", "listen", 500, e); }
    http_configure_listener(fd);
    http_install_signals();
    gc_collect_at_phase_boundary();
    HttpServer *s = (HttpServer *)obj_alloc(sizeof(HttpServer), T_HTTP_SERVER);
    s->listen_fd = fd;
    s->conn_fd = -1;
    s->req_buf = NULL;
    return (Value)s;
}

/* (http-server-open port) -> handle. Binds 127.0.0.1:port (0 = ephemeral); see
 * http_server_listen for the backlog and GC contract. */
Value cljn_http_server_open(Value port_v) {
    return http_server_listen(htonl(INADDR_LOOPBACK), http_port_of(port_v));
}

/* (http-server-open port host) -> handle (#645). Binds the IPv4 address `host`
 * ("0.0.0.0" for every interface, as a container needs); an invalid host throws
 * {:cljn.error/domain :http :kind :invalid-host} before any socket is created.
 * GC: as cljn_http_server_open; `host_v` must be rooted by the caller. */
Value cljn_http_server_open_host(Value port_v, Value host_v) {
    uint16_t port = http_port_of(port_v);
    return http_server_listen(http_host_address(host_v), port);
}

/* (http-server-port server) -> the bound port (after ephemeral assignment). */
Value cljn_http_server_port(Value sv) {
    if (obj_type(sv) != T_HTTP_SERVER) die("http-server-port: esperava servidor");
    HttpServer *s = (HttpServer *)sv;
    struct sockaddr_in addr;
    socklen_t len = sizeof addr;
    if (getsockname(s->listen_fd, (struct sockaddr *)&addr, &len) < 0)
        net_throw("getsockname-failed", "port", 500, errno);
    return MK_FIX(ntohs(addr.sin_port));
}

/* Does the buffer hold a complete request? Returns total bytes needed, or -1 if
 * the header terminator has not arrived yet. */
static int64_t http_request_end(const char *buf, int64_t len) {
    int64_t hend = -1;
    for (int64_t i = 0; i + 3 < len; i++) {
        if (buf[i] == '\r' && buf[i + 1] == '\n' && buf[i + 2] == '\r' && buf[i + 3] == '\n') {
            hend = i + 4;
            break;
        }
    }
    if (hend < 0) return -1;
    /* Scan headers for Content-Length to know the body size. */
    int64_t cl = 0;
    const char *cll = "content-length:";
    for (int64_t i = 0; i < hend; i++) {
        /* case-insensitive match at line start */
        if ((i == 0 || (buf[i - 1] == '\n')) && i + 15 <= hend) {
            int ok = 1;
            for (int j = 0; j < 15; j++) {
                char c = buf[i + j];
                if (c >= 'A' && c <= 'Z') c = (char)(c - 'A' + 'a');
                if (c != cll[j]) { ok = 0; break; }
            }
            if (ok) {
                int64_t k = i + 15;
                while (k < hend && (buf[k] == ' ' || buf[k] == '\t')) k++;
                while (k < hend && buf[k] >= '0' && buf[k] <= '9') { cl = cl * 10 + (buf[k] - '0'); k++; }
                break;
            }
        }
    }
    return hend + cl;
}

/*
 * Wait until the listener has a pending connection (#477). Returns 1 when one
 * is pending and 0 when the server must stop (stop request, EINTR, or only the
 * stop pipe fired). Throws accept-timeout (408) after HTTP_ACCEPT_TIMEOUT_MS and
 * poll-failed (500) on other poll errors.
 */
static int http_wait_for_connection(HttpServer *s) {
    struct pollfd pfd[2];
    pfd[0].fd = s->listen_fd;
    pfd[0].events = POLLIN;
    pfd[1].fd = g_http_stop_pipe[0];
    pfd[1].events = POLLIN;
    int pr = poll(pfd, g_http_stop_pipe[0] >= 0 ? 2 : 1, HTTP_ACCEPT_TIMEOUT_MS);
    if (g_http_stop) return 0;
    if (pr == 0) net_throw("accept-timeout", "accept", 408, 0);
    if (pr < 0) {
        if (errno == EINTR) return 0;
        net_throw("poll-failed", "accept", 500, errno);
    }
    return (pfd[0].revents & POLLIN) != 0; /* 0: only the stop pipe fired */
}

/*
 * Accept one connection from the non-blocking listener: try accept first and
 * poll (listener plus stop pipe) only when none is pending, so a busy server
 * makes one syscall per connection. Returns the descriptor, or -1 to stop.
 * Throws accept-failed (500) on accept errors other than EAGAIN/EINTR.
 */
static int http_accept_connection(HttpServer *s) {
    for (;;) {
        int c = accept(s->listen_fd, NULL, NULL);
        if (c >= 0) return c;
        if (errno == EINTR) return -1;
        if (errno != EAGAIN && errno != EWOULDBLOCK) net_throw("accept-failed", "accept", 500, errno);
        if (!http_wait_for_connection(s)) return -1;
    }
}

/*
 * Read one complete request from `c` into the server's reusable buffer and
 * return its length (#477). Ownership: the buffer belongs to the server and is
 * freed by http-server-close or the sweep. Throws request-too-large (413),
 * incomplete (400) or read-timeout (408).
 */
static int64_t http_read_request(HttpServer *s, int c) {
    if (s->req_buf == NULL) s->req_buf = (char *)xalloc(HTTP_MAX_REQUEST);
    char *buf = s->req_buf;
    int64_t len = 0;
    for (;;) {
        int64_t need = http_request_end(buf, len);
        if (need >= 0 && len >= need) return len; /* full request buffered */
        if (need > HTTP_MAX_REQUEST || len >= HTTP_MAX_REQUEST) net_throw("request-too-large", "read", 413, 0);
        ssize_t r = recv(c, buf + len, (size_t)(HTTP_MAX_REQUEST - len), 0);
        if (r == 0) net_throw("incomplete", "read", 400, 0); /* peer closed early */
        if (r < 0) net_throw("read-timeout", "read", 408, errno);
        len += r;
    }
}

/* (http-server-accept server) -> request map, or nil when the server must stop.
 * Accepts one connection (with timeouts), reads a bounded complete request into
 * the reused buffer, and parses it strictly. Per request: accept, recv(s), and
 * no allocation of the buffer (#477). */
Value cljn_http_server_accept(Value sv) {
    if (obj_type(sv) != T_HTTP_SERVER) die("http-server-accept: esperava servidor");
    HttpServer *s = (HttpServer *)sv;
    if (g_http_stop) return NIL; /* stop requested (signal or http-server-stop) */
    int c = http_accept_connection(s);
    if (c < 0) return NIL;
    s->conn_fd = c;
    int64_t len = http_read_request(s, c);
    Value s_bytes = cljn_str_from(s->req_buf, (long)len); /* copies the request */
    return cljn_parse_http_request(s_bytes); /* throws categorized on malformed */
}

/* Send all `len` bytes of `p` on `fd`; stops early when the peer is gone. */
static void http_send_all(int fd, const char *p, size_t len) {
    size_t off = 0;
    while (off < len) {
        ssize_t w = send(fd, p + off, len - off, MSG_NOSIGNAL);
        if (w <= 0) {
            return; /* peer gone; the caller still closes */
        }
        off += (size_t)w;
    }
}

/* (http-server-respond server response) -> nil. Serializes into one buffer of
 * the exact size, sends it without an intermediate GC string (#476), frees it
 * and closes the current connection. Throws the categorized serialize error for
 * an invalid response before any byte is sent. GC: allocates no heap object;
 * `response` must be rooted. */
Value cljn_http_server_respond(Value sv, Value response) {
    if (obj_type(sv) != T_HTTP_SERVER) die("http-server-respond: esperava servidor");
    HttpServer *s = (HttpServer *)sv;
    HttpResp r;
    http_resp_read(response, &r); /* throws on invalid */
    SB b;
    sb_init(&b);
    http_resp_write(&r, &b);
    http_send_all(s->conn_fd, b.p, b.len);
    free(b.p);
    if (s->conn_fd >= 0) { close(s->conn_fd); s->conn_fd = -1; }
    return NIL;
}

/* (http-server-stop server) -> nil. Requests a graceful stop: sets the atomic flag
 * and wakes a blocked accept through the self-pipe. Safe from a dispatch path. */
Value cljn_http_server_stop(Value sv) {
    if (obj_type(sv) != T_HTTP_SERVER) die("http-server-stop: esperava servidor");
    g_http_stop = 1;
    if (g_http_stop_pipe[1] >= 0) {
        char b = 1;
        ssize_t r = write(g_http_stop_pipe[1], &b, 1);
        (void)r;
    }
    return NIL;
}

/* (http-server-close server) -> nil. Idempotent; closes connection and listener. */
Value cljn_http_server_close(Value sv) {
    if (obj_type(sv) != T_HTTP_SERVER) die("http-server-close: esperava servidor");
    HttpServer *s = (HttpServer *)sv;
    if (s->conn_fd >= 0) { close(s->conn_fd); s->conn_fd = -1; }
    if (s->listen_fd >= 0) { close(s->listen_fd); s->listen_fd = -1; }
    free(s->req_buf);
    s->req_buf = NULL;
    return NIL;
}
