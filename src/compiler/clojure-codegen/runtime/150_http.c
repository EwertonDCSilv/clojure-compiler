
/*
 * Strict bounded HTTP/1.x request parser (ADR-0013 Gate 4, §5).
 *
 * One-shot parse of a complete request buffer into a request map
 * {:method kw :path str :headers map :body nil|str}, or a thrown categorized
 * error map {:cljn.error/domain :http :kind k :operation :parse :status n}.
 * This is a purpose-built parser for the P1 grammar, not a general web parser.
 * It accepts only identity framing with zero or one Content-Length and rejects
 * Transfer-Encoding, chunked bodies, folded headers, NUL, bare CR/LF, invalid
 * tokens/versions, duplicate/negative lengths, and limit overflow. Incomplete
 * input is never accepted as a complete request.
 *
 * GC: parsing runs in a bounded no-GC region (input is size-limited), so partial
 * request/header structures need not be individually rooted. On a thrown error
 * the exception handler restores gc_disabled.
 *
 * Planned: an incremental socket read loop bounds and buffers bytes before
 * calling this; sockets, poll, and signal handling are separate Gate 4 work.
 */

#define HTTP_MAX_REQUEST (64 * 1024)
#define HTTP_MAX_HEADERS 100

/* Build and throw a categorized parse error (caller already disabled the GC). */
static void http_throw(const char *kind, int status) {
    Value m = cljn_map_alloc(4);
    cljn_map_set(m, 0, cljn_kw("cljn.error/domain", 17), cljn_kw("http", 4));
    cljn_map_set(m, 1, cljn_kw("kind", 4), cljn_kw(kind, (long)strlen(kind)));
    cljn_map_set(m, 2, cljn_kw("operation", 9), cljn_kw("parse", 5));
    cljn_map_set(m, 3, cljn_kw("status", 6), MK_FIX(status));
    cljn_throw(m);
}

/* RFC 7230 token character (field-name and method bytes). */
static int http_token_char(unsigned char c) {
    if (c >= 'a' && c <= 'z') return 1;
    if (c >= 'A' && c <= 'Z') return 1;
    if (c >= '0' && c <= '9') return 1;
    switch (c) {
        case '!': case '#': case '$': case '%': case '&': case '\'': case '*':
        case '+': case '-': case '.': case '^': case '_': case '`': case '|':
        case '~':
            return 1;
        default:
            return 0;
    }
}

/* (parse-http-request s) -> request map, or throws a categorized error. */
Value cljn_parse_http_request(Value sv) {
    if (obj_type(sv) != T_STR) die("parse-http-request: esperava string");
    Str *s = (Str *)sv;
    const char *p = s->data;
    int64_t n = (int64_t)s->len;
    gc_disabled++; /* bounded input; no collection while building the map */

    if (n > HTTP_MAX_REQUEST) http_throw("request-too-large", 413);
    for (int64_t i = 0; i < n; i++) {
        if (p[i] == 0) http_throw("malformed-request", 400); /* NUL forbidden */
    }

    /* ----- request line: METHOD SP path SP HTTP/1.x CRLF ----- */
    int64_t i = 0;
    int64_t ms = i;
    while (i < n && http_token_char((unsigned char)p[i]) &&
           p[i] >= 'A' && p[i] <= 'Z')
        i++;
    if (i == ms || i >= n || p[i] != ' ') http_throw("malformed-request", 400);
    int64_t mlen = i - ms;
    i++; /* SP */

    int64_t ps = i;
    while (i < n && p[i] != ' ' && p[i] != '\r' && p[i] != '\n') i++;
    if (i == ps || i >= n || p[i] != ' ' || p[ps] != '/')
        http_throw("malformed-request", 400);
    int64_t plen = i - ps;
    int64_t path_start = ps;
    i++; /* SP */

    int64_t vs = i;
    while (i < n && p[i] != '\r' && p[i] != '\n') i++;
    int64_t vlen = i - vs;
    if (vlen != 8 || memcmp(p + vs, "HTTP/1.", 7) != 0 ||
        (p[vs + 7] != '0' && p[vs + 7] != '1'))
        http_throw("malformed-request", 400);
    if (i + 1 >= n || p[i] != '\r' || p[i + 1] != '\n')
        http_throw(i >= n ? "incomplete" : "malformed-request",
                   i >= n ? 400 : 400);
    i += 2; /* CRLF */

    /* method -> lowercase keyword; copy for the temporary lowercase buffer */
    char mbuf[32];
    if (mlen > 31) http_throw("malformed-request", 400);
    for (int64_t k = 0; k < mlen; k++) mbuf[k] = (char)(p[ms + k] - 'A' + 'a');
    Value method = cljn_kw(mbuf, (long)mlen);
    Value path = cljn_str_from(p + path_start, (long)plen);

    /* ----- headers until empty line ----- */
    Value headers = cljn_map_alloc(0);
    int64_t content_length = -1;
    int header_count = 0;
    for (;;) {
        if (i + 1 < n && p[i] == '\r' && p[i + 1] == '\n') { i += 2; break; }
        if (i >= n) http_throw("incomplete", 400);
        if (p[i] == ' ' || p[i] == '\t') http_throw("malformed-request", 400); /* folded */
        if (++header_count > HTTP_MAX_HEADERS) http_throw("headers-too-large", 431);

        int64_t ns = i;
        while (i < n && http_token_char((unsigned char)p[i])) i++;
        if (i == ns || i >= n || p[i] != ':') http_throw("malformed-request", 400);
        int64_t nlen = i - ns;
        i++; /* ':' */
        while (i < n && (p[i] == ' ' || p[i] == '\t')) i++; /* OWS */
        int64_t vstart = i;
        while (i < n && p[i] != '\r' && p[i] != '\n') i++;
        int64_t vend = i;
        while (vend > vstart && (p[vend - 1] == ' ' || p[vend - 1] == '\t')) vend--; /* trailing OWS */
        if (i + 1 >= n || p[i] != '\r' || p[i + 1] != '\n')
            http_throw(i >= n ? "incomplete" : "malformed-request", 400);
        i += 2; /* CRLF */

        /* lowercase field-name into a bounded buffer */
        char nbuf[256];
        if (nlen > 255) http_throw("headers-too-large", 431);
        for (int64_t k = 0; k < nlen; k++) {
            char c = p[ns + k];
            nbuf[k] = (c >= 'A' && c <= 'Z') ? (char)(c - 'A' + 'a') : c;
        }
        if (nlen == 17 && memcmp(nbuf, "transfer-encoding", 17) == 0)
            http_throw("malformed-request", 400); /* unsupported framing */
        if (nlen == 14 && memcmp(nbuf, "content-length", 14) == 0) {
            int64_t cl = 0;
            if (vend == vstart) http_throw("malformed-request", 400);
            for (int64_t k = vstart; k < vend; k++) {
                if (p[k] < '0' || p[k] > '9') http_throw("malformed-request", 400);
                cl = cl * 10 + (p[k] - '0');
                if (cl > HTTP_MAX_REQUEST) http_throw("request-too-large", 413);
            }
            if (content_length >= 0 && content_length != cl)
                http_throw("malformed-request", 400); /* divergent lengths */
            content_length = cl;
        }
        Value hk = cljn_kw(nbuf, (long)nlen);
        Value hv = cljn_str_from(p + vstart, (long)(vend - vstart));
        headers = cljn_assoc(headers, hk, hv);
    }

    /* ----- body: exactly Content-Length bytes, nothing trailing ----- */
    Value body = NIL;
    int64_t remaining = n - i;
    if (content_length >= 0) {
        if (remaining < content_length) http_throw("incomplete", 400);
        if (remaining > content_length) http_throw("malformed-request", 400);
        body = cljn_str_from(p + i, (long)content_length);
    } else if (remaining > 0) {
        http_throw("malformed-request", 400); /* body without Content-Length */
    }

    Value req = cljn_map_alloc(4);
    cljn_map_set(req, 0, cljn_kw("method", 6), method);
    cljn_map_set(req, 1, cljn_kw("path", 4), path);
    cljn_map_set(req, 2, cljn_kw("headers", 7), headers);
    cljn_map_set(req, 3, cljn_kw("body", 4), body);
    gc_disabled--;
    return req;
}

/* Reason phrase for a status code (empty when unknown; the status is authoritative). */
static const char *http_reason(int64_t s) {
    switch (s) {
        case 200: return "OK";
        case 201: return "Created";
        case 202: return "Accepted";
        case 204: return "No Content";
        case 301: return "Moved Permanently";
        case 302: return "Found";
        case 303: return "See Other";
        case 304: return "Not Modified";
        case 400: return "Bad Request";
        case 401: return "Unauthorized";
        case 403: return "Forbidden";
        case 404: return "Not Found";
        case 405: return "Method Not Allowed";
        case 408: return "Request Timeout";
        case 413: return "Payload Too Large";
        case 431: return "Request Header Fields Too Large";
        case 500: return "Internal Server Error";
        case 503: return "Service Unavailable";
        default: return "";
    }
}
/* Throw the categorized serialize error map for `kind`.
 * GC: builds the map in a no-GC region, because its keyword arguments are
 * unrooted between allocations; the unwind restores `gc_disabled`. */
static void http_ser_throw(const char *kind) {
    gc_disabled++;
    Value m = cljn_map_alloc(3);
    cljn_map_set(m, 0, cljn_kw("cljn.error/domain", 17), cljn_kw("http", 4));
    cljn_map_set(m, 1, cljn_kw("kind", 4), cljn_kw(kind, (long)strlen(kind)));
    cljn_map_set(m, 2, cljn_kw("operation", 9), cljn_kw("serialize", 9));
    cljn_throw(m);
}

/* Most application headers a response may carry (array-map limit of P1). */
#define HTTP_MAX_RESPONSE_HEADERS 64

/*
 * A validated response view (#476). Pointers borrow from the response map, so
 * the map must stay rooted until the view is written. `order` lists header
 * indices in lowercase lexical order for deterministic bytes (ADR-0013 §5).
 */
typedef struct {
    int64_t status;
    const char *reason;
    const char *body;
    size_t body_len;
    Map *headers; /* NULL when the response has no :headers */
    int order[HTTP_MAX_RESPONSE_HEADERS];
    int nheaders;
    int keep_alive; /* omit `connection: close`: the connection persists (ADR-0025) */
} HttpResp;

/*
 * Look up the keyword `name` in `map` without allocating. Keywords are interned
 * (#478): when no live keyword has this text, no map holds it as a key. Does not
 * allocate or collect; `map` must be rooted.
 */
static Value http_get_named(Value map, const char *name, size_t len) {
    Value key = kw_intern_find(name, len);
    return key ? cljn_map_get(map, key) : NIL;
}

/* Header lines value `hv` yields: each element of a vector, else one (#646). */
static int64_t http_header_lines(Value hv) {
    return obj_type(hv) == T_VEC ? ((PVec *)hv)->count : 1;
}

/* Line `i` of value `hv`: element `i` of a vector, else `hv` itself (#646). */
static Value http_header_line(Value hv, int64_t i) {
    return obj_type(hv) == T_VEC ? pv_nth((PVec *)hv, i) : hv;
}

/* Throw :invalid-header unless `v` is a string free of CR, LF and NUL. */
static void http_check_header_text(Value v) {
    if (obj_type(v) != T_STR) http_ser_throw("invalid-header");
    Str *vs = (Str *)v;
    for (size_t j = 0; j < vs->len; j++) {
        char c = vs->data[j];
        if (c == '\r' || c == '\n' || c == 0) http_ser_throw("invalid-header");
    }
}

/*
 * Throw unless header `hk` (a token keyword, not content-length or
 * transfer-encoding) maps to a valid string or to a non-empty vector of valid
 * strings, one response line each (#646).
 */
static void http_check_header(Value hk, Value hv) {
    int vt = obj_type(hv);
    if (obj_type(hk) != T_KW || (vt != T_STR && vt != T_VEC)) http_ser_throw("invalid-header");
    Str *kn = (Str *)hk;
    if ((kn->len == 14 && memcmp(kn->data, "content-length", 14) == 0) ||
        (kn->len == 17 && memcmp(kn->data, "transfer-encoding", 17) == 0)) {
        http_ser_throw("reserved-header");
    }
    for (size_t j = 0; j < kn->len; j++) {
        if (!http_token_char((unsigned char)kn->data[j])) http_ser_throw("invalid-header");
    }
    int64_t lines = http_header_lines(hv);
    if (lines == 0) http_ser_throw("invalid-header");
    for (int64_t i = 0; i < lines; i++) http_check_header_text(http_header_line(hv, i));
}

/* Lexical comparison of two header-name keywords (shorter prefix first). */
static int http_header_cmp(const Str *a, const Str *b) {
    size_t m = a->len < b->len ? a->len : b->len;
    int cmp = memcmp(a->data, b->data, m);
    if (cmp != 0) return cmp;
    return (a->len < b->len) ? -1 : (a->len > b->len ? 1 : 0);
}

/* Validate the :headers array-map into `r` and sort its indices (n <= 64). */
static void http_resp_read_headers(Value headers, HttpResp *r) {
    r->headers = NULL;
    r->nheaders = 0;
    if (headers == NIL) return;
    if (obj_type(headers) != T_MAP) http_ser_throw("unsupported-headers");
    Map *hm = (Map *)headers;
    if (hm->n > HTTP_MAX_RESPONSE_HEADERS) http_ser_throw("unsupported-headers");
    int n = (int)hm->n;
    for (int k = 0; k < n; k++) {
        http_check_header(hm->kv[2 * k], hm->kv[2 * k + 1]);
        r->order[k] = k;
    }
    for (int i = 1; i < n; i++) { /* insertion sort: n is small */
        int cur = r->order[i];
        int j = i - 1;
        while (j >= 0 && http_header_cmp((Str *)hm->kv[2 * cur], (Str *)hm->kv[2 * r->order[j]]) < 0) {
            r->order[j + 1] = r->order[j];
            j--;
        }
        r->order[j + 1] = cur;
    }
    r->headers = hm;
    r->nheaders = n;
}

/*
 * Validate `resp` into the view `r` (#476). Throws the categorized
 * serialize error for an invalid status, body or header; dies when `resp`
 * is not a map. GC: does not allocate except to build a thrown error.
 */
static void http_resp_read(Value resp, HttpResp *r) {
    int rt = obj_type(resp);
    if (rt != T_MAP && rt != T_HMAP) die("serialize-http-response: esperava mapa");
    Value status_v = http_get_named(resp, "status", 6);
    if (!IS_FIX(status_v)) http_ser_throw("invalid-status");
    r->status = FIX(status_v);
    if (r->status < 100 || r->status > 599) http_ser_throw("invalid-status");
    r->reason = http_reason(r->status);
    r->keep_alive = 0;
    Value body = http_get_named(resp, "body", 4);
    r->body = NULL;
    r->body_len = 0;
    if (obj_type(body) == T_STR) {
        r->body = ((Str *)body)->data;
        r->body_len = ((Str *)body)->len;
    } else if (obj_type(body) == T_BYTES) {
        r->body = (const char *)((Bytes *)body)->data;
        r->body_len = (size_t)((Bytes *)body)->len;
    } else if (body != NIL) {
        http_ser_throw("invalid-body");
    }
    http_resp_read_headers(http_get_named(resp, "headers", 7), r);
}

/* Number of decimal characters of the non-negative `x`. */
static size_t http_decimal_width(uint64_t x) {
    size_t n = 1;
    while (x >= 10) {
        x /= 10;
        n++;
    }
    return n;
}

/* Decimal characters of the widest uint64_t, 18446744073709551615. */
#define HTTP_DECIMAL_MAX 20

/* Write the decimal digits of `x` to `out`, which holds HTTP_DECIMAL_MAX bytes,
 * without a terminator, and return their count. Status codes and body lengths
 * take this path instead of printf (#676). Pure; O(digits). */
static size_t http_decimal_digits(char *out, uint64_t x) {
    size_t n = http_decimal_width(x);
    for (size_t i = n; i > 0; i--) {
        out[i - 1] = (char)('0' + x % 10);
        x /= 10;
    }
    return n;
}

/* Append the decimal digits of `x` to `b`. */
static void sb_decimal(SB *b, uint64_t x) {
    char digits[HTTP_DECIMAL_MAX];
    sb_write(b, digits, http_decimal_digits(digits, x));
}

static const char HTTP_STATUS_PREFIX[] = "HTTP/1.1 ";
static const char HTTP_LENGTH_PREFIX[] = "content-length: ";
static const char HTTP_CLOSE_TRAILER[] = "\r\nconnection: close\r\n\r\n";
static const char HTTP_KEEP_TRAILER[] = "\r\n\r\n";

/* Header block terminator after content-length: with `connection: close` unless
 * the connection persists. */
static const char *http_resp_trailer(const HttpResp *r, size_t *len) {
    *len = r->keep_alive ? sizeof HTTP_KEEP_TRAILER - 1 : sizeof HTTP_CLOSE_TRAILER - 1;
    return r->keep_alive ? HTTP_KEEP_TRAILER : HTTP_CLOSE_TRAILER;
}

/* Exact byte size of the response `http_resp_write` produces from `r`. */
static size_t http_resp_size(const HttpResp *r) {
    size_t n = sizeof HTTP_STATUS_PREFIX - 1 + http_decimal_width((uint64_t)r->status) + 1 +
               strlen(r->reason) + 2;
    for (int i = 0; i < r->nheaders; i++) {
        int k = r->order[i];
        size_t name_len = ((Str *)r->headers->kv[2 * k])->len;
        Value hv = r->headers->kv[2 * k + 1];
        int64_t lines = http_header_lines(hv);
        for (int64_t j = 0; j < lines; j++) n += name_len + 2 + ((Str *)http_header_line(hv, j))->len + 2;
    }
    size_t trailer;
    (void)http_resp_trailer(r, &trailer);
    n += sizeof HTTP_LENGTH_PREFIX - 1 + http_decimal_width(r->body_len) + trailer;
    return n + r->body_len;
}

/*
 * Append the HTTP/1.1 bytes of `r` to `b` after one reservation of the exact
 * size: status line, sorted application headers (one line per element of a
 * vector value, in vector order), computed content-length,
 * `connection: close` unless `r->keep_alive`, and the body. Ownership: `b`
 * stays with the caller.
 */
static void http_resp_write(const HttpResp *r, SB *b) {
    sb_reserve(b, http_resp_size(r));
    sb_write(b, HTTP_STATUS_PREFIX, sizeof HTTP_STATUS_PREFIX - 1);
    sb_decimal(b, (uint64_t)r->status);
    sb_putc(b, ' ');
    sb_str(b, r->reason);
    sb_write(b, "\r\n", 2);
    for (int i = 0; i < r->nheaders; i++) {
        Str *kn = (Str *)r->headers->kv[2 * r->order[i]];
        Value hv = r->headers->kv[2 * r->order[i] + 1];
        int64_t lines = http_header_lines(hv);
        for (int64_t j = 0; j < lines; j++) {
            Str *vs = (Str *)http_header_line(hv, j);
            sb_write(b, kn->data, kn->len);
            sb_write(b, ": ", 2);
            sb_write(b, vs->data, vs->len);
            sb_write(b, "\r\n", 2);
        }
    }
    sb_write(b, HTTP_LENGTH_PREFIX, sizeof HTTP_LENGTH_PREFIX - 1);
    sb_decimal(b, r->body_len);
    size_t trailer;
    const char *end = http_resp_trailer(r, &trailer);
    sb_write(b, end, trailer);
    sb_write(b, r->body, r->body_len);
}

/* (serialize-http-response resp) -> string com os bytes da resposta HTTP/1.1.
 * Revalida status/headers/corpo, computa Content-Length e força Connection: close
 * (ADR-0013 §5). Emite os headers da aplicação em ordem lexical (determinística,
 * array-map com até 64 headers); um valor vetor de strings vira uma linha por
 * elemento, na ordem do vetor (#646). Não confia na normalização em Clojure.
 * GC: aloca só a string de resultado (#476); `resp` deve estar rooteado.
 * Throws: erro categorizado de :serialize para status/headers/corpo inválidos. */
Value cljn_serialize_http_response(Value resp) {
    HttpResp r;
    http_resp_read(resp, &r);
    SB b;
    sb_init(&b);
    http_resp_write(&r, &b);
    Value out = cljn_str_from(b.p, (long)b.len);
    free(b.p);
    return out;
}
