/*
 * Persistent connections of the loopback HTTP provider (ADR-0025, #678).
 *
 * A server handle owns one HttpConns: a private epoll set (listener, stop pipe and
 * clients), a fixed table of client connections, and a FIFO queue of connections
 * that hold a complete request. This fragment frames requests and keeps the
 * table; 160_server.c waits on the set, raises categorized errors and writes
 * responses. Nothing here throws or allocates a Value.
 *
 * INVARIANT: a client joins the epoll set once, level-triggered, when a receive
 * first finds no complete request, and stays there until it closes (#1053).
 * The server waits only when no connection is queued or being answered, so
 * every event it handles belongs to a reading connection; an event for any other
 * state is ignored. The FIFO queue, not the epoll registration, yields at most
 * one request per connection per turn, so an idle peer never delays a ready one.
 * A client that sends right after connecting costs no epoll_ctl, and answering
 * a persistent client never rearms it. Sockets stay blocking; every receive and
 * send passes MSG_DONTWAIT.
 * Ownership: every descriptor and buffer belongs to the table, the response
 * output buffer included; http_conns_free closes and frees them all.
 */
#include <sys/socket.h>
#include <sys/epoll.h>
#include <time.h>

#define HTTP_MAX_CONNECTIONS 1024
#define HTTP_MAX_REQUESTS_PER_CONNECTION 1000
#define HTTP_KEEPALIVE_IDLE_MS 30000
#define HTTP_CONN_BUF_MIN 4096
/* Largest response buffer kept between responses; a larger one is freed after
 * its send so one big response does not pin its memory (#672). */
#define HTTP_RESP_RETAIN_MAX (64 * 1024)
/* Direct accepts tried before one epoll_wait while connections keep arriving. */
#define HTTP_EAGER_ACCEPTS 16
/* epoll user data of the two non-client descriptors; clients use their slot. */
#define HTTP_EV_LISTENER ((uint64_t)-1)
#define HTTP_EV_STOP ((uint64_t)-2)

/* Lifecycle of a connection slot: unused; reading a request; queued with a
 * complete (or oversized) request awaiting its turn; or being answered. */
enum { HTTP_CONN_FREE = 0, HTTP_CONN_READING, HTTP_CONN_QUEUED, HTTP_CONN_CURRENT };

/* One client connection: its socket, lifecycle state and receive buffer, the
 * number of requests served and the time of the last received bytes, which
 * drives the keep-alive idle timeout. */
typedef struct {
    int fd;
    int state;        /* HTTP_CONN_* */
    int registered;   /* already added to the epoll set */
    char *buf;        /* received bytes [0, len) of capacity cap */
    size_t len;
    size_t cap;
    int64_t served;   /* requests answered on this connection */
    int64_t last_ms;  /* time of the last received bytes */
} HttpConn;

/* Connection table of one server (ADR-0025): the epoll set, a fixed array of
 * HTTP_MAX_CONNECTIONS slots and a FIFO ring of slots that hold a request.
 * Owned by its HttpServer; http_conns_free releases every descriptor and buffer. */
struct HttpConns {
    int epfd;
    int current;                       /* slot being answered, or -1 */
    int eager;                         /* direct accepts left before the next wait */
    int close_current;                 /* close `current` after its response */
    int count;                         /* connections in use */
    int queue[HTTP_MAX_CONNECTIONS];   /* FIFO ring of queued slots */
    int head;
    int queued;
    SB out;                            /* response bytes, reused across responses */
    HttpConn conn[HTTP_MAX_CONNECTIONS];
};

/* Milliseconds of the C11 calendar clock. The runtime builds as strict C11, which
 * hides clock_gettime; a clock step only moves the idle deadlines of open
 * connections and the accept timeout. */
static int64_t http_now_ms(void) {
    struct timespec ts;
    timespec_get(&ts, TIME_UTC);
    return (int64_t)ts.tv_sec * 1000 + ts.tv_nsec / 1000000;
}

/* Offset just past the CRLFCRLF that ends the header block of `buf[0, len)`, or
 * -1 when it has not arrived. Pure; O(len). */
static int64_t http_header_end(const char *buf, int64_t len) {
    for (int64_t i = 0; i + 3 < len; i++) {
        if (buf[i] == '\r' && buf[i + 1] == '\n' && buf[i + 2] == '\r' && buf[i + 3] == '\n') {
            return i + 4;
        }
    }
    return -1;
}

/* `c` in ASCII lowercase. Pure. */
static char http_ascii_lower(char c) { return (c >= 'A' && c <= 'Z') ? (char)(c - 'A' + 'a') : c; }

/* Whether `buf[at, at + n)` equals the lowercase `text` without regard to ASCII
 * case. The caller guarantees the range is in bounds. Pure. */
static int http_ascii_case_equal(const char *buf, int64_t at, const char *text, size_t n) {
    for (size_t j = 0; j < n; j++) {
        if (http_ascii_lower(buf[at + (int64_t)j]) != text[j]) return 0;
    }
    return 1;
}

/* Start of the value of the header `name` (lowercase, with its colon) in
 * `buf[0, hend)`, matched at a line start without regard to case, or -1. Pure. */
static int64_t http_header_value_at(const char *buf, int64_t hend, const char *name) {
    size_t n = strlen(name);
    for (int64_t i = 0; i + (int64_t)n <= hend; i++) {
        if ((i == 0 || buf[i - 1] == '\n') && http_ascii_case_equal(buf, i, name, n)) {
            int64_t k = i + (int64_t)n;
            while (k < hend && (buf[k] == ' ' || buf[k] == '\t')) k++;
            return k;
        }
    }
    return -1;
}

/* Total bytes of the first request in `buf[0, len)` (header block plus its
 * Content-Length), or -1 while the header block is incomplete. Pure. */
static int64_t http_request_end(const char *buf, int64_t len) {
    int64_t hend = http_header_end(buf, len);
    if (hend < 0) return -1;
    int64_t k = http_header_value_at(buf, hend, "content-length:");
    int64_t cl = 0;
    while (k >= 0 && k < hend && buf[k] >= '0' && buf[k] <= '9' && cl <= HTTP_MAX_REQUEST) {
        cl = cl * 10 + (buf[k] - '0');
        k++;
    }
    return hend + cl;
}

/* Whether the request `buf[0, n)` allows its connection to stay open
 * (ADR-0025 §3): an HTTP/1.1 request line and no `Connection: close`. Pure. */
static int http_request_keeps_alive(const char *buf, int64_t n) {
    int64_t line = 0;
    while (line + 1 < n && !(buf[line] == '\r' && buf[line + 1] == '\n')) line++;
    if (line < 8 || memcmp(buf + line - 8, "HTTP/1.1", 8) != 0) return 0;
    int64_t hend = http_header_end(buf, n);
    int64_t v = hend < 0 ? -1 : http_header_value_at(buf, hend, "connection:");
    if (v < 0 || v + 5 > hend) return 1;
    return !http_ascii_case_equal(buf, v, "close", 5);
}

/* Add slot `i` to the epoll set for level-triggered input on first use; a slot
 * already registered keeps its registration. Returns 0 or the epoll_ctl result. */
static int http_conn_arm(HttpConns *cs, int i) {
    if (cs->conn[i].registered) return 0;
    struct epoll_event ev;
    ev.events = EPOLLIN;
    ev.data.u64 = (uint64_t)i;
    cs->conn[i].registered = 1;
    return epoll_ctl(cs->epfd, EPOLL_CTL_ADD, cs->conn[i].fd, &ev);
}

/* Register a descriptor that is not a client (listener or stop pipe) for
 * level-triggered input. Returns the epoll_ctl result. */
static int http_conns_watch(HttpConns *cs, int fd, uint64_t tag) {
    struct epoll_event ev;
    ev.events = EPOLLIN;
    ev.data.u64 = tag;
    return epoll_ctl(cs->epfd, EPOLL_CTL_ADD, fd, &ev);
}

/* A new empty table with its epoll descriptor, or NULL when epoll_create1 or the
 * allocation fails. Ownership: the caller frees it with http_conns_free. */
static HttpConns *http_conns_new(void) {
    HttpConns *cs = calloc(1, sizeof(HttpConns));
    if (cs == NULL) return NULL;
    cs->current = -1;
    cs->close_current = 1;
    cs->epfd = epoll_create1(EPOLL_CLOEXEC);
    if (cs->epfd < 0) {
        free(cs);
        return NULL;
    }
    return cs;
}

/* Close slot `i`: its descriptor (which also leaves the epoll set) and buffer.
 * A queued slot stays in the ring and is skipped when popped. */
static void http_conn_close(HttpConns *cs, int i) {
    HttpConn *c = &cs->conn[i];
    if (c->state == HTTP_CONN_FREE) return;
    close(c->fd);
    free(c->buf);
    memset(c, 0, sizeof *c);
    cs->count--;
}

/* Close every connection and the epoll descriptor, then free the response
 * buffer and the table. Accepts NULL. Runs once per table: from
 * http-server-close or from the server's GC finalizer, whichever comes first. */
static void http_conns_free(HttpConns *cs) {
    if (cs == NULL) return;
    for (int i = 0; i < HTTP_MAX_CONNECTIONS; i++) http_conn_close(cs, i);
    close(cs->epfd);
    free(cs->out.p);
    free(cs);
}

/* Serialize `r` into the table's output buffer, replacing the previous response,
 * and return it. After the first response, one that fits the retained capacity
 * costs no malloc, realloc or free (#672). Ownership: the buffer stays with `cs`;
 * the caller sends it and then calls http_conns_release_out. Fatal on OOM. */
static const SB *http_conns_render(HttpConns *cs, const HttpResp *r) {
    cs->out.len = 0;
    http_resp_write(r, &cs->out);
    return &cs->out;
}

/* Mark the output buffer empty after a send, whether it completed or failed.
 * A buffer grown past HTTP_RESP_RETAIN_MAX is freed instead of retained. */
static void http_conns_release_out(HttpConns *cs) {
    cs->out.len = 0;
    if (cs->out.cap <= HTTP_RESP_RETAIN_MAX) return;
    free(cs->out.p);
    cs->out.p = NULL;
    cs->out.cap = 0;
}

/* Take ownership of the accepted descriptor `fd` in a free slot, in the reading
 * state but not yet in the epoll set, or close it at once when the table is full.
 * Returns the slot or -1. */
static int http_conns_add(HttpConns *cs, int fd, int64_t now) {
    if (cs->count == HTTP_MAX_CONNECTIONS) {
        close(fd);
        return -1;
    }
    int i = 0;
    while (cs->conn[i].state != HTTP_CONN_FREE) i++;
    HttpConn *c = &cs->conn[i];
    c->fd = fd;
    c->state = HTTP_CONN_READING;
    c->last_ms = now;
    cs->count++;
    return i;
}

/* Append slot `i` to the ready queue. */
static void http_conns_enqueue(HttpConns *cs, int i) {
    cs->conn[i].state = HTTP_CONN_QUEUED;
    cs->queue[(cs->head + cs->queued) % HTTP_MAX_CONNECTIONS] = i;
    cs->queued++;
}

/* Remove and return the oldest queued slot that is still open, or -1. */
static int http_conns_dequeue(HttpConns *cs) {
    while (cs->queued > 0) {
        int i = cs->queue[cs->head];
        cs->head = (cs->head + 1) % HTTP_MAX_CONNECTIONS;
        cs->queued--;
        if (cs->conn[i].state == HTTP_CONN_QUEUED) return i;
    }
    return -1;
}

/* Whether slot `i` holds a complete request or one that can no longer fit, so
 * that the server must answer it. Pure. */
static int http_conn_has_request(const HttpConn *c) {
    int64_t need = http_request_end(c->buf, (int64_t)c->len);
    if (need >= 0) return need > HTTP_MAX_REQUEST || (int64_t)c->len >= need;
    return c->len >= HTTP_MAX_REQUEST;
}

/* Queue slot `i` if it holds a request, otherwise return it to reading, joining
 * the epoll set on first use. Closes the connection when registration fails. */
static void http_conn_continue(HttpConns *cs, int i) {
    if (cs->conn[i].len > 0 && http_conn_has_request(&cs->conn[i])) {
        http_conns_enqueue(cs, i);
        return;
    }
    cs->conn[i].state = HTTP_CONN_READING;
    if (http_conn_arm(cs, i) != 0) http_conn_close(cs, i);
}

/* Make room for more bytes in slot `c`: doubles the buffer up to
 * HTTP_MAX_REQUEST. Returns 0 when the buffer is already at the limit. */
static int http_conn_grow(HttpConn *c) {
    if (c->cap >= HTTP_MAX_REQUEST) return 0;
    size_t cap = c->cap == 0 ? HTTP_CONN_BUF_MIN : c->cap * 2;
    if (cap > HTTP_MAX_REQUEST) cap = HTTP_MAX_REQUEST;
    c->buf = (char *)xrealloc(c->buf, cap);
    c->cap = cap;
    return 1;
}

/*
 * Read what slot `i` has received, after a readiness event or speculatively
 * right after accept. A peer that closed,
 * a receive error or a full buffer without a request ends or queues the
 * connection; otherwise it is queued when a request is complete, or reads again.
 */
static void http_conn_receive(HttpConns *cs, int i, int64_t now) {
    HttpConn *c = &cs->conn[i];
    if (c->len == c->cap && !http_conn_grow(c)) {
        http_conns_enqueue(cs, i); /* answered as request-too-large */
        return;
    }
    ssize_t r = recv(c->fd, c->buf + c->len, c->cap - c->len, MSG_DONTWAIT);
    if (r == 0 || (r < 0 && errno != EAGAIN && errno != EWOULDBLOCK && errno != EINTR)) {
        http_conn_close(cs, i);
        return;
    }
    if (r > 0) {
        c->len += (size_t)r;
        c->last_ms = now;
    }
    http_conn_continue(cs, i);
}

/* Drop the first `n` received bytes of slot `c`, keeping any that follow. */
static void http_conn_consume(HttpConn *c, size_t n) {
    memmove(c->buf, c->buf + n, c->len - n);
    c->len -= n;
}

/* Close the reading connections idle for HTTP_KEEPALIVE_IDLE_MS at `now`.
 * O(HTTP_MAX_CONNECTIONS); the server calls it at most once per second. */
static void http_conns_close_idle(HttpConns *cs, int64_t now) {
    for (int i = 0; i < HTTP_MAX_CONNECTIONS && cs->count > 0; i++) {
        HttpConn *c = &cs->conn[i];
        if (c->state == HTTP_CONN_READING && now - c->last_ms >= HTTP_KEEPALIVE_IDLE_MS) {
            http_conn_close(cs, i);
        }
    }
}
