
/*
 * Loopback HTTP/1.1 provider (ADR-0013 Gate 4, §3/§4; ADR-0025).
 *
 * A narrow synchronous socket provider that the Clojure service loop drives; the
 * C side never retains or invokes a Clojure closure. accept returns the next
 * complete request from any persistent connection, respond answers the
 * connection that produced it, and the connection table of 155_http_connections.c
 * keeps the rest open. Requests are parsed by the strict parser (150_http.c).
 * The listener binds 127.0.0.1 unless the caller names an IPv4 address (#645);
 * port 0 yields an ephemeral port readable through
 * getsockname.
 *
 * ABI: no descriptor, sockaddr, or FILE* becomes a Clojure integer or collection.
 * GC: the handle is a leaf whose sweep closes leaked descriptors, through the
 * finalizer the first server registers (#1208); explicit close is idempotent. The listener is nonblocking and every client receive and send
 * passes MSG_DONTWAIT, so one stuck peer cannot hang the loop.
 *
 * SIGINT/SIGTERM become a stop request through a self-pipe once the server opens,
 * or once a program without a server calls process-stop-handler! (#647).
 */
#include <sys/socket.h>
#include <netinet/in.h>
#include <arpa/inet.h>
#include <poll.h>
#include <sys/time.h>
#include <signal.h>
#include <fcntl.h>

#define HTTP_ACCEPT_TIMEOUT_MS 30000
#define HTTP_WRITE_TIMEOUT_MS 10000
#define HTTP_IDLE_SWEEP_MS 1000
#define HTTP_EVENTS_PER_WAIT 64

/* Self-pipe stop signalling (ADR-0013 §6). The handler only sets a flag and writes
 * one byte to the pipe; it does not allocate, touch the GC, or call Clojure. A full
 * pipe cannot lose the request because the atomic flag stays set. Single server per
 * process (P1), so process-global state is sufficient; the flag is also the
 * process-wide stop request (#647). */
static volatile sig_atomic_t g_http_stop = 0;
static int g_http_stop_pipe[2] = {-1, -1};
static int g_http_signals_installed = 0;
/* SIGINT and SIGTERM handler: sets the stop flag and wakes a blocked wait through
 * the self-pipe. Async-signal-safe: it only stores the flag and calls write(2). */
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

/* Make the listener nonblocking, so an accept after a stale readiness event
 * returns EAGAIN instead of blocking (#477). */
static void http_configure_listener(int fd) {
    fcntl(fd, F_SETFL, fcntl(fd, F_GETFL) | O_NONBLOCK);
}
/* The connection table of a new server, watching `listen_fd` and the stop pipe.
 * Closes `listen_fd` and throws server-failed (500) when the table cannot be
 * created. */
static HttpConns *http_server_conns(int listen_fd) {
    HttpConns *cs = http_conns_new();
    if (cs == NULL) {
        int e = errno;
        close(listen_fd);
        net_throw("server-failed", "open", 500, e);
    }
    if (http_conns_watch(cs, listen_fd, HTTP_EV_LISTENER) != 0 ||
        (g_http_stop_pipe[0] >= 0 && http_conns_watch(cs, g_http_stop_pipe[0], HTTP_EV_STOP) != 0)) {
        int e = errno;
        http_conns_free(cs);
        close(listen_fd);
        net_throw("server-failed", "open", 500, e);
    }
    return cs;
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

/* GC finalizer of a dead T_HTTP_SERVER (#1208): close a leaked listener and
 * every connection, buffer and the epoll set (ADR-0025). The collector calls it
 * once per object, after http-server-close if that ran first. */
static void http_server_finalize(Obj *o) {
    HttpServer *hs = (HttpServer *)o;
    if (hs->listen_fd >= 0) close(hs->listen_fd);
    http_conns_free(hs->conns);
}

/* Bind `address` (network byte order) and `port`, listen with a SOMAXCONN backlog
 * (the kernel caps it at net.core.somaxconn) and return the server handle.
 * Handshakes wait in this queue between two waits of the serving thread; a short
 * queue made Linux drop the final ACK and stall clients for a TCP retransmission
 * (#344). Throws server-failed (500) when the epoll set cannot be created.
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
    HttpConns *cs = http_server_conns(fd);
    gc_register_finalizer(T_HTTP_SERVER, http_server_finalize);
    gc_collect_at_phase_boundary();
    HttpServer *s = (HttpServer *)obj_alloc(sizeof(HttpServer), T_HTTP_SERVER);
    s->listen_fd = fd;
    s->conn_fd = -1;
    s->conns = cs;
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

/*
 * Accept one pending connection and receive its first bytes at once: a client
 * usually sends its request right after connecting. Returns 1 when a connection
 * was accepted and 0 when none was pending. While accepts succeed, the next
 * request first tries a direct accept, up to HTTP_EAGER_ACCEPTS in a row, so a
 * stream of new connections costs no epoll_wait (ADR-0025 §5). Throws
 * accept-failed (500) on errors other than EAGAIN, EINTR and a handshake aborted
 * by its peer.
 */
static int http_accept_one(HttpServer *s, int64_t now) {
    HttpConns *cs = s->conns;
    int c = accept(s->listen_fd, NULL, NULL);
    if (c < 0) {
        cs->eager = 0;
        if (errno == EAGAIN || errno == EWOULDBLOCK || errno == EINTR || errno == ECONNABORTED) return 0;
        net_throw("accept-failed", "accept", 500, errno);
    }
    if (cs->eager == 0) cs->eager = HTTP_EAGER_ACCEPTS;
    int i = http_conns_add(cs, c, now);
    if (i >= 0) http_conn_receive(cs, i, now);
    return 1;
}

/* Dispatch one batch of `n` readiness events. Returns 0 when the stop pipe fired
 * and 1 otherwise. A stale event of a connection no longer reading is ignored. */
static int http_handle_events(HttpServer *s, const struct epoll_event *ev, int n, int64_t now) {
    for (int k = 0; k < n; k++) {
        uint64_t tag = ev[k].data.u64;
        if (tag == HTTP_EV_STOP) return 0;
        if (tag == HTTP_EV_LISTENER) {
            (void)http_accept_one(s, now);
        } else if (s->conns->conn[tag].state == HTTP_CONN_READING) {
            http_conn_receive(s->conns, (int)tag, now);
        }
    }
    return 1;
}

/*
 * Block until a connection holds a request and return its slot, or -1 when the
 * server must stop (stop request, stop pipe or EINTR). Idle connections are
 * closed at most once per HTTP_IDLE_SWEEP_MS. Throws accept-timeout (408) after
 * HTTP_ACCEPT_TIMEOUT_MS without a request and poll-failed (500) on wait errors.
 */
static int http_next_request(HttpServer *s) {
    HttpConns *cs = s->conns;
    int64_t start = http_now_ms();
    int64_t next_sweep = start + HTTP_IDLE_SWEEP_MS;
    struct epoll_event ev[HTTP_EVENTS_PER_WAIT];
    for (;;) {
        int i = http_conns_dequeue(cs);
        if (g_http_stop) return -1;
        if (i >= 0) return i;
        int64_t now = http_now_ms();
        if (now - start >= HTTP_ACCEPT_TIMEOUT_MS) net_throw("accept-timeout", "accept", 408, 0);
        if (now >= next_sweep) {
            http_conns_close_idle(cs, now);
            next_sweep = now + HTTP_IDLE_SWEEP_MS;
        }
        if (cs->eager > 1) {
            cs->eager--;
            if (http_accept_one(s, now)) continue;
        }
        cs->eager = cs->eager > 0 ? HTTP_EAGER_ACCEPTS : 0; /* the wait below resets the streak */
        int n = epoll_wait(cs->epfd, ev, HTTP_EVENTS_PER_WAIT, (int)(next_sweep - now));
        if (n < 0 && errno == EINTR) return -1;
        if (n < 0) net_throw("poll-failed", "accept", 500, errno);
        if (!http_handle_events(s, ev, n, http_now_ms())) return -1;
    }
}

/* Close the connection of a request that was taken but never answered. */
static void http_drop_unanswered(HttpServer *s) {
    HttpConns *cs = s->conns;
    if (cs->current < 0) return;
    http_conn_close(cs, cs->current);
    cs->current = -1;
    s->conn_fd = -1;
}

/*
 * Make slot `i` the connection being answered and return its parsed request.
 * The connection is closed after the response unless the request parses and
 * allows persistence (ADR-0025 §3). Throws request-too-large (413) for a request
 * that cannot fit and the parser's categorized errors.
 * GC: copies the request into a string; `s` must be rooted.
 */
static Value http_take_request(HttpServer *s, int i) {
    HttpConns *cs = s->conns;
    HttpConn *c = &cs->conn[i];
    c->state = HTTP_CONN_CURRENT;
    cs->current = i;
    cs->close_current = 1;
    s->conn_fd = c->fd;
    int64_t n = http_request_end(c->buf, (int64_t)c->len);
    if (n < 0 || n > HTTP_MAX_REQUEST) net_throw("request-too-large", "read", 413, 0);
    c->served++;
    int keep = http_request_keeps_alive(c->buf, n) && c->served < HTTP_MAX_REQUESTS_PER_CONNECTION;
    Value text = cljn_str_from(c->buf, (long)n); /* copies the request */
    http_conn_consume(c, (size_t)n);
    Value request = cljn_parse_http_request(text); /* throws categorized on malformed */
    cs->close_current = !keep;
    return request;
}

/* (http-server-accept server) -> request map, or nil when the server must stop.
 * Waits on every persistent connection and the listener, and returns the next
 * complete request in FIFO order, one per connection per turn (ADR-0025 §4).
 * A request taken earlier and never answered has its connection closed. */
Value cljn_http_server_accept(Value sv) {
    if (obj_type(sv) != T_HTTP_SERVER) die("http-server-accept: esperava servidor");
    HttpServer *s = (HttpServer *)sv;
    if (g_http_stop || s->conns == NULL) return NIL; /* stop requested or closed */
    http_drop_unanswered(s);
    int i = http_next_request(s);
    if (i < 0) return NIL;
    return http_take_request(s, i);
}

/* Wait up to HTTP_WRITE_TIMEOUT_MS until `fd` accepts more bytes. */
static int http_wait_writable(int fd) {
    struct pollfd pfd;
    pfd.fd = fd;
    pfd.events = POLLOUT;
    pfd.revents = 0;
    return poll(&pfd, 1, HTTP_WRITE_TIMEOUT_MS) == 1;
}

/* Send all `len` bytes of `p` on `fd` without blocking in send. Returns 1 when every byte
 * was sent and 0 when the peer is gone or stayed unwritable too long. */
static int http_send_all(int fd, const char *p, size_t len) {
    size_t off = 0;
    while (off < len) {
        ssize_t w = send(fd, p + off, len - off, MSG_NOSIGNAL | MSG_DONTWAIT);
        if (w > 0) {
            off += (size_t)w;
        } else if (w < 0 && errno == EINTR) {
            continue;
        } else if (w < 0 && (errno == EAGAIN || errno == EWOULDBLOCK) && http_wait_writable(fd)) {
            continue;
        } else {
            return 0;
        }
    }
    return 1;
}

/* After the response of the current request: close its connection, or keep it
 * and serve or await its next request. */
static void http_finish_current(HttpServer *s, int sent) {
    HttpConns *cs = s->conns;
    int i = cs->current;
    cs->current = -1;
    s->conn_fd = -1;
    if (!sent || cs->close_current) {
        http_conn_close(cs, i);
        return;
    }
    http_conn_continue(cs, i);
}

/* (http-server-respond server response) -> nil. Serializes into the server's
 * reusable output buffer, reserved once for the exact size, and sends it to the
 * connection of the current request without an intermediate GC string (#476)
 * or a per-response malloc once the buffer fits (#672). The response carries `connection: close`
 * and the connection closes unless it persists (ADR-0025 §3). Does nothing
 * without a current request. Throws the categorized serialize error for an
 * invalid response before any byte is sent; the request stays current.
 * GC: allocates no heap object; `response` must be rooted. */
Value cljn_http_server_respond(Value sv, Value response) {
    if (obj_type(sv) != T_HTTP_SERVER) die("http-server-respond: esperava servidor");
    HttpServer *s = (HttpServer *)sv;
    HttpResp r;
    http_resp_read(response, &r); /* throws on invalid */
    if (s->conns == NULL || s->conns->current < 0) return NIL;
    r.keep_alive = !s->conns->close_current;
    const SB *out = http_conns_render(s->conns, &r);
    int sent = http_send_all(s->conn_fd, out->p, out->len);
    http_conns_release_out(s->conns);
    http_finish_current(s, sent);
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

/* (http-server-close server) -> nil. Idempotent; closes every connection, the
 * epoll set and the listener. */
Value cljn_http_server_close(Value sv) {
    if (obj_type(sv) != T_HTTP_SERVER) die("http-server-close: esperava servidor");
    HttpServer *s = (HttpServer *)sv;
    http_conns_free(s->conns); /* every connection, the current one included */
    s->conns = NULL;
    s->conn_fd = -1;
    if (s->listen_fd >= 0) {
        close(s->listen_fd);
        s->listen_fd = -1;
    }
    return NIL;
}
