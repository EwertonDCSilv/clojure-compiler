/*
 * Dynamic Vars, writers, readers, and UTF-8 stream primitives.
 *
 * The single-threaded runtime stores built-in dynamic Vars in a global table.
 * print/println target the Writer in *out*; read-line/read-char consume *in*.
 * Rebinding helpers save and restore prior Values, including exceptional exit.
 *
 * ABI: DynVar IDs must match dyn_var_id in clojure-analyzer.
 * GC: initialized dynamic Var values are permanent roots.
 */

CLJN_INTERNAL Value dyn_vars[NDYNVAR];
/* Mark the values of the built-in dynamic Vars. */
static void gc_mark_dynvars(void) {
    for (int i = 0; i < NDYNVAR; i++) gc_mark(dyn_vars[i]);
}

/* Allocate an open Writer of kind `kind` with no buffer and no FILE*, as used
 * for the standard streams. GC: a safepoint. */
CLJN_INTERNAL Value mk_std_writer(int kind) {
    Writer *w = (Writer *)obj_alloc(sizeof(Writer), T_WRITER);
    w->kind = kind;
    w->buf = NULL;
    w->len = 0;
    w->cap = 0;
    w->fp = NULL;
    w->closed = 0;
    return (Value)w;
}
/* UTF-8 helpers for immediate characters and stream decoding. */
static int utf8_encode(uint32_t cp, char *out) {
    if (cp < 0x80) { out[0] = (char)cp; return 1; }
    if (cp < 0x800) {
        out[0] = (char)(0xC0 | (cp >> 6));
        out[1] = (char)(0x80 | (cp & 0x3F));
        return 2;
    }
    if (cp < 0x10000) {
        out[0] = (char)(0xE0 | (cp >> 12));
        out[1] = (char)(0x80 | ((cp >> 6) & 0x3F));
        out[2] = (char)(0x80 | (cp & 0x3F));
        return 3;
    }
    out[0] = (char)(0xF0 | (cp >> 18));
    out[1] = (char)(0x80 | ((cp >> 12) & 0x3F));
    out[2] = (char)(0x80 | ((cp >> 6) & 0x3F));
    out[3] = (char)(0x80 | (cp & 0x3F));
    return 4;
}
/* Length of the UTF-8 sequence announced by lead byte `c`. */
CLJN_INTERNAL int utf8_len(unsigned char c) {
    if (c < 0x80) return 1;
    if ((c >> 5) == 0x6) return 2;
    if ((c >> 4) == 0xE) return 3;
    if ((c >> 3) == 0x1E) return 4;
    return 1; /* Invalid or continuation byte advances as one byte. */
}
/* Decode the code point at `p` and store its byte length in `*nout`. A sequence
 * longer than `avail` bytes, or a stray byte, decodes as that single byte.
 * Continuation bytes and overlong forms are not validated. */
CLJN_INTERNAL uint32_t utf8_decode(const char *p, int64_t avail, int *nout) {
    unsigned char c0 = (unsigned char)p[0];
    int n = utf8_len(c0);
    if (n > avail) n = 1;
    uint32_t cp;
    if (n == 1) cp = c0;
    else if (n == 2) cp = ((c0 & 0x1F) << 6) | (p[1] & 0x3F);
    else if (n == 3) cp = ((uint32_t)(c0 & 0x0F) << 12) | ((p[1] & 0x3F) << 6) | (p[2] & 0x3F);
    else cp = ((uint32_t)(c0 & 0x07) << 18) | ((uint32_t)(p[1] & 0x3F) << 12) | ((p[2] & 0x3F) << 6) | (p[3] & 0x3F);
    *nout = n;
    return cp;
}

/* Allocate an open Reader of kind `kind` over `src`, with no FILE*, no
 * pushback and the class java.lang.Object. GC: a safepoint; the caller roots
 * `src`. */
CLJN_INTERNAL Value mk_reader(int kind, Value src) {
    Reader *r = (Reader *)obj_alloc(sizeof(Reader), T_READER);
    r->kind = kind;
    GC_INIT(r->src, src);
    r->pos = 0;
    r->fp = NULL;
    r->pushback = NIL;
    r->closed = 0;
    r->jclass = NIL;
    return (Value)r;
}

/* Set the JVM class of reader `r`, which the caller roots, to the class named
 * by NUL-terminated `name` (#1085) and return `r`. GC: allocates the
 * symbol. */
CLJN_INTERNAL Value reader_with_class(Value r, const char *name) {
    cljn_gc_push(r);
    Value cls = cljn_sym(name, (long)strlen(name));
    GC_WRITE(((Reader *)gc_stack[gc_sp - 1]), ((Reader *)gc_stack[gc_sp - 1])->jclass, cls);
    cljn_gc_popn(1);
    return r;
}

/*
 * `(__cljn-reader-class! r c)`: makes class name symbol `c` the JVM class of
 * native reader `r` (#1085), as a reader constructor that returns a native
 * reader does, and returns `r`. Another `r` is returned unchanged. Does not
 * allocate. ABI: counterpart `reader_class` in
 * clojure-codegen/src/runtime_abi.rs.
 */
Value cljn_reader_class(Value r, Value c) {
    if (obj_type(r) == T_READER && obj_type(c) == T_SYM) {
        GC_WRITE(((Reader *)r), ((Reader *)r)->jclass, c);
    }
    return r;
}
/* Read a dynamic Var, lazily constructing standard stream wrappers. */
CLJN_INTERNAL Value dynvar_get(int id) {
    if (dyn_vars[id] == 0) {
        if (id == VAR_OUT) dyn_vars[VAR_OUT] = mk_std_writer(WR_STDOUT);
        else if (id == VAR_ERR) dyn_vars[VAR_ERR] = mk_std_writer(WR_STDERR);
        else if (id == VAR_FLUSH) dyn_vars[VAR_FLUSH] = TRUEV;
        /* clojure.main, which runs the JVM oracle, binds it to true. */
        else if (id == VAR_PRINT_NS_MAPS) dyn_vars[VAR_PRINT_NS_MAPS] = TRUEV;
        else if (id == VAR_IN) {
            dyn_vars[VAR_IN] = mk_reader(RD_STDIN, NIL);
            reader_with_class(dyn_vars[VAR_IN], "clojure.lang.LineNumberingPushbackReader");
        }
        else dyn_vars[id] = NIL;
    }
    return dyn_vars[id];
}

/*
 * Write `n` WTF-8 bytes to `fp` as UTF-8, replacing each unpaired surrogate (3
 * bytes ED A0..BF xx) by '?', as the JVM's UTF-8 encoder does (#322). Bytes without
 * surrogates are written in one call. Does not allocate.
 */
static void writer_emit(FILE *fp, const char *p, size_t n) {
    const char *end = p + n;
    while (p < end) {
        const char *mark = memchr(p, 0xED, (size_t)(end - p));
        if (mark == NULL) {
            fwrite(p, 1, (size_t)(end - p), fp);
            return;
        }
        if (end - mark >= 3 && (unsigned char)mark[1] >= 0xA0) {
            fwrite(p, 1, (size_t)(mark - p), fp);
            fputc('?', fp);
            p = mark + 3;
        } else {
            fwrite(p, 1, (size_t)(mark + 1 - p), fp);
            p = mark + 1;
        }
    }
}

/* Write bytes to a standard stream or file (as UTF-8), or to a growable string
 * buffer (kept as WTF-8). */
CLJN_INTERNAL void writer_write(Value w, const char *p, size_t n) {
    Writer *wr = (Writer *)w;
    if (wr->kind == WR_STDOUT) { writer_emit(stdout, p, n); return; }
    if (wr->kind == WR_STDERR) { writer_emit(stderr, p, n); return; }
    if (wr->kind == WR_FILE) { if (wr->fp) writer_emit((FILE *)wr->fp, p, n); return; }
    if (wr->len + n > wr->cap) {
        size_t c = wr->cap ? wr->cap : 64;
        while (wr->len + n > c) c *= 2;
        wr->buf = (char *)xrealloc(wr->buf, c);
        wr->cap = c;
    }
    memcpy(wr->buf + wr->len, p, n);
    wr->len += n;
}

/* Allocate an empty string-capture Writer. */
Value cljn_string_writer(void) {
    return mk_std_writer(WR_STRING);
}
/* Copy a string Writer's accumulated bytes into a runtime string. */
Value cljn_writer_to_string(Value w) {
    Writer *wr = (Writer *)w;
    return cljn_str_from(wr->buf ? wr->buf : "", (long)wr->len);
}

/* Return a built-in dynamic Var selected by tagged fixnum ID. */
Value cljn_var_get(Value id) { return dynvar_get((int)FIX(id)); }

/*
 * Minimum ISA (ADR-0032, #1381). On x86-64 the runtime is compiled with
 * `-mpopcnt`, so `__builtin_popcount` is the POPCNT instruction, which raises
 * SIGILL on a CPU without it. The process entry refuses such a CPU first, with
 * a diagnostic instead of the signal. Cranelift code uses the baseline ISA.
 */
#define CPUID1_ECX_POPCNT (1u << 23)

#if defined(__x86_64__) && defined(__POPCNT__)
#define ISA_REQUIRED_ECX CPUID1_ECX_POPCNT
#else
#define ISA_REQUIRED_ECX 0u
#endif

/*
 * Whether the CPUID leaf 1 ECX bits `ecx` hold every bit of `required`: 0
 * when they do; otherwise writes the refusal to `out` and returns 1.
 */
static int isa_check(FILE *out, uint32_t ecx, uint32_t required) {
    if ((ecx & required) == required) return 0;
    fputs("erro: este processador não tem a extensão POPCNT, que este binário "
          "exige (x86-64 com POPCNT, ADR-0032)\n", out);
    return 1;
}

/* The ECX bits of CPUID leaf 1, which every x86-64 CPU has; 0 elsewhere. */
static uint32_t cpuid1_ecx(void) {
#if defined(__x86_64__)
    uint32_t eax = 1, ebx, ecx = 0, edx;
    __asm__ volatile("cpuid" : "+a"(eax), "=b"(ebx), "+c"(ecx), "=d"(edx));
    (void)ebx;
    (void)edx;
    return ecx;
#else
    return 0;
#endif
}

/* Exits with status 1 before any POPCNT runs when the CPU lacks it. */
static void require_isa(void) {
    if (ISA_REQUIRED_ECX != 0 && isa_check(stderr, cpuid1_ecx(), ISA_REQUIRED_ECX) != 0) {
        exit(1);
    }
}

/*
 * Capture arguments after argv[0] in the *command-line-args* dynamic Var.
 *
 * ABI: called once by generated main with raw argc and argv, before any other
 * runtime entry; it first exits with status 1 on a CPU below the minimum ISA.
 * GC: the bounded no-GC region protects the unrooted partial vector; the final
 * vector becomes reachable from the permanently marked dynamic-Var table.
 */
void cljn_set_args(int64_t argc, char **argv) {
    require_isa();
    gc_disabled++;
    Value v = cljn_vec_empty();
    for (int64_t i = 1; i < argc; i++) {
        v = cljn_conj(v, cljn_str_from(argv[i], (long)strlen(argv[i])));
    }
    gc_disabled--;
    dyn_vars[VAR_ARGS] = v;
}

/* Allocate a Reader positioned at the start of a runtime string. Its class is
 * clojure.lang.LineNumberingPushbackReader, the class of `with-in-str`'s
 * `*in*` (#1085). GC: roots `s` while the reader and its class are built. */
Value cljn_string_reader(Value s) {
    if (obj_type(s) != T_STR) die("with-in-str: esperava string");
    cljn_gc_push(s);
    Value r = mk_reader(RD_STRING, gc_stack[gc_sp - 1]);
    cljn_gc_popn(1);
    return reader_with_class(r, "clojure.lang.LineNumberingPushbackReader");
}
/* Read one line from *in* without newline, returning NIL at EOF.
 * Ownership: temporary FILE buffers are freed after the result is copied. */
Value cljn_read_line(void) {
    Value in = dynvar_get(VAR_IN);
    Reader *r = (Reader *)in;
    if (r->kind == RD_STRING) {
        Str *s = (Str *)r->src;
        if (r->pos >= (int64_t)s->len) return NIL;
        int64_t start = r->pos;
        while (r->pos < (int64_t)s->len && s->data[r->pos] != '\n') r->pos++;
        int64_t linelen = r->pos - start;
        if (r->pos < (int64_t)s->len) r->pos++;
        return cljn_str_from(s->data + start, (long)linelen);
    }
    /* Standard/file input grows a temporary buffer until newline or EOF. */
    FILE *fp = (r->kind == RD_FILE) ? (FILE *)r->fp : stdin;
    if (!fp) return NIL;
    size_t cap = 128, len = 0;
    char *buf = (char *)xalloc(cap);
    int c;
    while ((c = fgetc(fp)) != EOF && c != '\n') {
        if (len + 1 > cap) { cap *= 2; buf = (char *)xrealloc(buf, cap); }
        buf[len++] = (char)c;
    }
    if (c == EOF && len == 0) { free(buf); return NIL; }
    Value v = cljn_str_from(buf, (long)len);
    free(buf);
    return v;
}

/* Decode one UTF-8 character from *in*, returning NIL at EOF. */
Value cljn_read_char(void) {
    Value in = dynvar_get(VAR_IN);
    Reader *r = (Reader *)in;
    if (r->kind == RD_STRING) {
        Str *s = (Str *)r->src;
        if (r->pos >= (int64_t)s->len) return NIL;
        int n;
        uint32_t cp = utf8_decode(s->data + r->pos, (int64_t)s->len - r->pos, &n);
        r->pos += n;
        return MK_CHAR(cp);
    }
    FILE *fp = (r->kind == RD_FILE) ? (FILE *)r->fp : stdin;
    if (!fp) return NIL;
    int c0 = fgetc(fp);
    if (c0 == EOF) return NIL;
    int n = utf8_len((unsigned char)c0);
    char buf[4];
    buf[0] = (char)c0;
    for (int i = 1; i < n; i++) {
        int ci = fgetc(fp);
        if (ci == EOF) { n = i; break; }
        buf[i] = (char)ci;
    }
    int m;
    uint32_t cp = utf8_decode(buf, n, &m);
    return MK_CHAR(cp);
}

/* Return NIL for a non-stream, else TRUE/FALSE for a Reader/Writer's closed flag.
   The compiled cljn.io wrappers use the NIL sentinel to raise `:invalid-input`. */
Value cljn_stream_closed(Value x) {
    int t = obj_type(x);
    if (t == T_READER) return b2v(((Reader *)x)->closed != 0);
    if (t == T_WRITER) return b2v(((Writer *)x)->closed != 0);
    return NIL;
}
/* Predicate: value is a Reader. */
Value cljn_reader_p(Value x) { return b2v(obj_type(x) == T_READER); }
/* Predicate: value is a Writer. */
Value cljn_writer_p(Value x) { return b2v(obj_type(x) == T_WRITER); }
/* Predicate: value is a file/string stream that may be closed (not a standard
   stream, which cljn.io/close! must reject). */
Value cljn_closeable_p(Value x) {
    int t = obj_type(x);
    if (t == T_READER) { int64_t k = ((Reader *)x)->kind; return b2v(k == RD_STRING || k == RD_FILE || k == RD_BYTES); }
    if (t == T_WRITER) { int64_t k = ((Writer *)x)->kind; return b2v(k == WR_STRING || k == WR_FILE || k == WR_BYTES); }
    return b2v(0);
}

/* Decode one UTF-8 character from an explicit Reader, honoring one pushed-back
   character; returns NIL at end of input. Aborts on a non-Reader (the wrapper
   validates first). */
Value cljn_read_char_from(Value rv) {
    if (obj_type(rv) != T_READER) die("read-char: esperava reader");
    Reader *r = (Reader *)rv;
    if (r->pushback != NIL) {
        Value c = r->pushback;
        r->pushback = NIL;
        return c;
    }
    if (r->kind == RD_STRING) {
        Str *s = (Str *)r->src;
        if (r->pos >= (int64_t)s->len) return NIL;
        int n;
        uint32_t cp = utf8_decode(s->data + r->pos, (int64_t)s->len - r->pos, &n);
        r->pos += n;
        return MK_CHAR(cp);
    }
    FILE *fp = (r->kind == RD_FILE) ? (FILE *)r->fp : stdin;
    if (!fp) return NIL;
    int c0 = fgetc(fp);
    if (c0 == EOF) return NIL;
    int n = utf8_len((unsigned char)c0);
    char buf[4];
    buf[0] = (char)c0;
    for (int i = 1; i < n; i++) {
        int ci = fgetc(fp);
        if (ci == EOF) { n = i; break; }
        buf[i] = (char)ci;
    }
    int m;
    uint32_t cp = utf8_decode(buf, n, &m);
    return MK_CHAR(cp);
}
/* Read one line (without newline) from an explicit Reader; NIL at end of input.
   A pushed-back character is prepended to the line. */
Value cljn_read_line_from(Value rv) {
    if (obj_type(rv) != T_READER) die("read-line: esperava reader");
    Reader *r = (Reader *)rv;
    char prefix[4];
    int prefix_len = 0;
    if (r->pushback != NIL) {
        prefix_len = utf8_encode(CHAR_CP(r->pushback), prefix);
        r->pushback = NIL;
    }
    if (r->kind == RD_STRING) {
        Str *s = (Str *)r->src;
        if (prefix_len == 0 && r->pos >= (int64_t)s->len) return NIL;
        int64_t start = r->pos;
        while (r->pos < (int64_t)s->len && s->data[r->pos] != '\n') r->pos++;
        int64_t linelen = r->pos - start;
        if (r->pos < (int64_t)s->len) r->pos++;
        if (prefix_len == 0) return cljn_str_from(s->data + start, (long)linelen);
        size_t total = (size_t)prefix_len + (size_t)linelen;
        char *buf = (char *)xalloc(total);
        memcpy(buf, prefix, (size_t)prefix_len);
        memcpy(buf + prefix_len, s->data + start, (size_t)linelen);
        Value v = cljn_str_from(buf, (long)total);
        free(buf);
        return v;
    }
    FILE *fp = (r->kind == RD_FILE) ? (FILE *)r->fp : stdin;
    if (!fp) return prefix_len ? cljn_str_from(prefix, prefix_len) : NIL;
    size_t cap = 128, len = (size_t)prefix_len;
    char *buf = (char *)xalloc(cap);
    if (prefix_len) memcpy(buf, prefix, (size_t)prefix_len);
    int c;
    while ((c = fgetc(fp)) != EOF && c != '\n') {
        if (len + 1 > cap) { cap *= 2; buf = (char *)xrealloc(buf, cap); }
        buf[len++] = (char)c;
    }
    if (c == EOF && len == 0) { free(buf); return NIL; }
    Value v = cljn_str_from(buf, (long)len);
    free(buf);
    return v;
}
/* Push one immediate Char back into an explicit Reader so the next read returns
   it, requiring that at least one character was already consumed. Returns TRUE
   on success or FALSE when there is nothing to unread. */
Value cljn_unread_char_to(Value rv, Value ch) {
    if (obj_type(rv) != T_READER) die("unread-char: esperava reader");
    if (!IS_CHAR(ch)) die("unread-char: esperava char");
    Reader *r = (Reader *)rv;
    if (r->kind == RD_STRING && r->pos == 0 && r->pushback == NIL) return b2v(0);
    GC_WRITE(r, r->pushback, ch);
    return b2v(1);
}
/* Append a runtime string's UTF-8 bytes to an explicit Writer. */
Value cljn_write_to(Value wv, Value s) {
    if (obj_type(wv) != T_WRITER) die("write!: esperava writer");
    if (obj_type(s) != T_STR) die("write!: esperava string");
    Str *ss = (Str *)s;
    writer_write(wv, ss->data, ss->len);
    return NIL;
}
/* Flush an explicit Writer's file descriptor; string writers are a no-op. */
Value cljn_flush_writer(Value wv) {
    if (obj_type(wv) != T_WRITER) die("flush!: esperava writer");
    Writer *w = (Writer *)wv;
    if (w->kind == WR_FILE && w->fp) fflush((FILE *)w->fp);
    return NIL;
}
