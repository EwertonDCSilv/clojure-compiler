/*
 * Synchronous native I/O and POSIX filesystem operations.
 *
 * The frontend emits no syscalls or descriptors. This ABI owns text/binary file
 * access, paths, directories, environment lookup, file streams, close/flush,
 * output capture, and dynamic rebinding. OS failures become ex-data maps thrown
 * through cljn_throw and are therefore catchable by native try/catch.
 *
 * Ownership: temporary C strings and I/O buffers are freed locally. FILE*
 * ownership transfers to Reader/Writer objects until close or GC sweep.
 */
#include <errno.h>
#include <unistd.h>
#include <sys/stat.h>
#include <dirent.h>

/* Copy a runtime string to a NUL-terminated buffer owned by the caller. */
CLJN_INTERNAL char *io_cstr(Value s) {
    Str *p = (Str *)s;
    char *c = (char *)xalloc(p->len + 1);
    if (p->len) memcpy(c, p->data, p->len);
    c[p->len] = 0;
    return c;
}
/* Map errno to the stable :kind category stored in I/O ex-data. */
static const char *io_kind(int err) {
    switch (err) {
        case ENOENT: return "not-found";
        case EACCES: case EPERM: return "permission-denied";
        case EEXIST: return "already-exists";
        default: return "other";
    }
}
/* Build {:kind :operation :path :os-code :message} and throw it.
 * GC: path must be rooted by the caller. This function does not return. */
static void io_throw(const char *kind, const char *op, Value path, int err) {
    maybe_gc();
    gc_disabled++;
    Value m = cljn_map_alloc(5);
    cljn_map_set(m, 0, cljn_kw("kind", 4), cljn_kw(kind, (long)strlen(kind)));
    cljn_map_set(m, 1, cljn_kw("operation", 9), cljn_kw(op, (long)strlen(op)));
    cljn_map_set(m, 2, cljn_kw("path", 4), path);
    cljn_map_set(m, 3, cljn_kw("os-code", 7), MK_FIX(err));
    const char *msg = strerror(err);
    cljn_map_set(m, 4, cljn_kw("message", 7), cljn_str_from(msg, (long)strlen(msg)));
    gc_disabled--;
    cljn_throw(m);
}

/* Read a complete file in blocks and return a newly allocated runtime string.
 * An embedded resource (a java.net.URL host object, #409) returns its content
 * string without I/O or allocation, and a java.io.File reads its path (#970).
 * Any other non-string argument is fatal. */
Value cljn_slurp(Value path) {
    if (host_url_p(path)) {
        return ((HostObject *)path)->slots[1];
    }
    path = host_file_path_or_self(path);
    if (obj_type(path) != T_STR) die("slurp: path deve ser string");
    cljn_gc_push(path);
    char *cp = io_cstr(path);
    FILE *f = fopen(cp, "rb");
    free(cp);
    if (!f) io_throw(io_kind(errno), "open-reader", path, errno);
    size_t cap = 4096, len = 0;
    char *buf = (char *)xalloc(cap);
    for (;;) {
        if (len == cap) { cap *= 2; buf = (char *)xrealloc(buf, cap); }
        size_t n = fread(buf + len, 1, cap - len, f);
        len += n;
        if (n == 0) {
            if (ferror(f)) { int e = errno; fclose(f); free(buf); io_throw("other", "slurp", path, e); }
            break;
        }
    }
    fclose(f);
    Value s = cljn_str_from(buf, (long)len);
    free(buf);
    cljn_gc_popn(1);
    return s;
}

/* Truncate/write string content to path, a string or a java.io.File (#970),
 * and return NIL. */
Value cljn_spit(Value path, Value content) {
    path = host_file_path_or_self(path);
    if (obj_type(path) != T_STR) die("spit: path deve ser string");
    if (obj_type(content) != T_STR) die("spit: conteúdo deve ser string");
    char *cp = io_cstr(path);
    FILE *f = fopen(cp, "wb");
    free(cp);
    if (!f) io_throw(io_kind(errno), "spit", path, errno);
    Str *c = (Str *)content;
    if (c->len && fwrite(c->data, 1, c->len, f) != (size_t)c->len) {
        int e = errno; fclose(f); io_throw("other", "spit", path, e);
    }
    fclose(f);
    return NIL;
}

/* Return tagged boolean path existence; type errors are fatal. */
Value cljn_file_exists(Value path) {
    if (obj_type(path) != T_STR) die("file-exists?: path deve ser string");
    char *cp = io_cstr(path);
    int r = access(cp, F_OK);
    free(cp);
    return b2v(r == 0);
}

/* Copy an environment value into a runtime string, or return NIL when absent. */
Value cljn_getenv(Value name) {
    if (obj_type(name) != T_STR) die("getenv: nome deve ser string");
    char *cn = io_cstr(name);
    const char *v = getenv(cn);
    free(cn);
    return v ? cljn_str_from(v, (long)strlen(v)) : NIL;
}

extern char *getcwd(char *buf, unsigned long size);
extern char **environ;

/* Return the process working directory as a runtime string; throws structured
 * I/O ex-data when getcwd fails (for example an unreadable path). */
Value cljn_process_cwd(void) {
    char buf[4096];
    char *r = getcwd(buf, sizeof(buf));
    int e = errno;
    if (r == 0) io_throw(io_kind(e), "cwd", NIL, e);
    return cljn_str_from(buf, (long)strlen(buf));
}

/* Snapshot the process environment as an immutable map of name->value strings.
 * GC: the accumulating map is rooted across each insertion. */
Value cljn_process_environment(void) {
    Value m = cljn_map_alloc(0);
    cljn_gc_push(m);
    for (char **ep = environ; *ep != NULL; ep++) {
        const char *entry = *ep;
        const char *eq = strchr(entry, '=');
        if (eq == NULL) continue; /* skip malformed entries without '=' */
        Value k = cljn_str_from(entry, (long)(eq - entry));
        cljn_gc_push(k);
        Value v = cljn_str_from(eq + 1, (long)strlen(eq + 1));
        cljn_gc_push(v);
        Value nm = cljn_map_assoc(gc_stack[gc_sp - 3], k, v);
        gc_stack[gc_sp - 3] = nm;
        cljn_gc_popn(2);
    }
    Value out = gc_stack[gc_sp - 1];
    cljn_gc_popn(1);
    return out;
}

/* Throw {:kind :invalid-input} when the current *out* is a closed writer, so
 * pr/prn/newline observe the same error contract as the cljn.io stream API. */
void cljn_out_check(void) {
    Writer *w = (Writer *)dynvar_get(VAR_OUT);
    if (w->closed) {
        gc_disabled++;
        Value m = cljn_map_alloc(1);
        cljn_map_set(m, 0, cljn_kw("kind", 4), cljn_kw("invalid-input", 13));
        gc_disabled--;
        cljn_throw(m);
    }
}

/* Write one newline to the current *out* after verifying it is open. */
void cljn_out_newline(void) {
    cljn_out_check();
    writer_write(dynvar_get(VAR_OUT), "\n", 1);
}

/* Create one directory, throwing structured I/O ex-data on failure. */
Value cljn_mkdir(Value path) {
    if (obj_type(path) != T_STR) die("mkdir: path deve ser string");
    char *cp = io_cstr(path);
    int r = mkdir(cp, 0777);
    int e = errno;
    free(cp);
    if (r != 0) io_throw(io_kind(e), "mkdir", path, e);
    return NIL;
}
/* Create every missing path component like `mkdir -p`; EEXIST is accepted. */
Value cljn_mkdirs(Value path) {
    if (obj_type(path) != T_STR) die("mkdirs: path deve ser string");
    char *cp = io_cstr(path);
    for (char *p = cp + (cp[0] == '/' ? 1 : 0); *p; p++) {
        if (*p == '/') {
            *p = 0;
            if (cp[0] && mkdir(cp, 0777) != 0 && errno != EEXIST) {
                int e = errno; free(cp); io_throw(io_kind(e), "mkdirs", path, e);
            }
            *p = '/';
        }
    }
    if (mkdir(cp, 0777) != 0 && errno != EEXIST) {
        int e = errno; free(cp); io_throw(io_kind(e), "mkdirs", path, e);
    }
    free(cp);
    return NIL;
}
/* Return a vector of directory entry names excluding "." and "..". */
Value cljn_list_dir(Value path) {
    if (obj_type(path) != T_STR) die("list-dir: path deve ser string");
    char *cp = io_cstr(path);
    DIR *d = opendir(cp);
    free(cp);
    if (!d) io_throw(io_kind(errno), "list-dir", path, errno);
    gc_disabled++;
    Value v = cljn_vec_empty();
    struct dirent *e;
    while ((e = readdir(d)) != NULL) {
        if (!strcmp(e->d_name, ".") || !strcmp(e->d_name, "..")) continue;
        v = cljn_conj(v, cljn_str_from(e->d_name, (long)strlen(e->d_name)));
    }
    gc_disabled--;
    closedir(d);
    return v;
}
/* Remove a file or empty directory and return NIL. */
Value cljn_delete_file(Value path) {
    if (obj_type(path) != T_STR) die("delete-file: path deve ser string");
    char *cp = io_cstr(path);
    int r = remove(cp);
    int e = errno;
    free(cp);
    if (r != 0) io_throw(io_kind(e), "delete-file", path, e);
    return NIL;
}
/* Rename one filesystem entry and return NIL. */
Value cljn_rename(Value from, Value to) {
    if (obj_type(from) != T_STR || obj_type(to) != T_STR) die("rename: esperava strings");
    char *cf = io_cstr(from);
    char *ct = io_cstr(to);
    int r = rename(cf, ct);
    int e = errno;
    free(cf); free(ct);
    if (r != 0) io_throw(io_kind(e), "rename", from, e);
    return NIL;
}
/* Return tagged boolean indicating whether path names a directory. */
Value cljn_directoryp(Value path) {
    if (obj_type(path) != T_STR) die("directory?: path deve ser string");
    char *cp = io_cstr(path);
    struct stat st;
    int ok = (stat(cp, &st) == 0) && S_ISDIR(st.st_mode);
    free(cp);
    return b2v(ok);
}
/* Return tagged boolean indicating whether path names a regular file. */
Value cljn_filep(Value path) {
    if (obj_type(path) != T_STR) die("file?: path deve ser string");
    char *cp = io_cstr(path);
    struct stat st;
    int ok = (stat(cp, &st) == 0) && S_ISREG(st.st_mode);
    free(cp);
    return b2v(ok);
}
/* Return the file size in bytes; throws structured I/O ex-data if stat fails. */
Value cljn_file_size(Value path) {
    if (obj_type(path) != T_STR) die("file-size: path deve ser string");
    char *cp = io_cstr(path);
    struct stat st;
    int r = stat(cp, &st);
    int e = errno;
    free(cp);
    if (r != 0) io_throw(io_kind(e), "file-size", path, e);
    return MK_FIX((intptr_t)st.st_size);
}
/* Return the last-modified time in whole seconds since the epoch. */
Value cljn_file_modified(Value path) {
    if (obj_type(path) != T_STR) die("file-modified: path deve ser string");
    char *cp = io_cstr(path);
    struct stat st;
    int r = stat(cp, &st);
    int e = errno;
    free(cp);
    if (r != 0) io_throw(io_kind(e), "file-modified", path, e);
    return MK_FIX((intptr_t)st.st_mtime);
}

/* Allocate a byte array and its owned external data buffer. */
static Value bytes_alloc(int64_t n) {
    Bytes *b = (Bytes *)obj_alloc(sizeof(Bytes), T_BYTES);
    b->len = n;
    b->data = (uint8_t *)gc_owned_alloc(n ? n : 1);
    return (Value)b;
}
/* Copy a runtime string's UTF-8 bytes into a byte array. */
Value cljn_bytes(Value s) {
    if (obj_type(s) != T_STR) die("bytes: esperava string");
    cljn_gc_push(s);
    Value bv = bytes_alloc(((Str *)s)->len);
    Str *ss = (Str *)s;
    memcpy(((Bytes *)bv)->data, ss->data, ss->len);
    cljn_gc_popn(1);
    return bv;
}
/* Copy raw bytes to a runtime string without UTF-8 validation. */
Value cljn_bytes_to_string(Value b) {
    if (obj_type(b) != T_BYTES) die("bytes->string: esperava bytes");
    Bytes *bb = (Bytes *)b;
    return cljn_str_from((char *)bb->data, (long)bb->len);
}
/* Build a byte array from a vector of fixnums 0..255.
   ABI: aborts on a non-vector, non-fixnum element, or out-of-range value; the
   compiled cljn.io/bytes wrapper validates first, so reaching those is an
   internal error. GC: roots the source vector across allocation. */
Value cljn_bytes_of_vec(Value v) {
    if (obj_type(v) != T_VEC) die("bytes: esperava vetor");
    int64_t n = ((PVec *)v)->count;
    cljn_gc_push(v);
    Value bv = bytes_alloc(n);
    for (int64_t i = 0; i < n; i++) {
        Value e = cljn_nth(v, MK_FIX(i));
        if (!IS_FIX(e)) die("bytes: elemento não é inteiro");
        int64_t byte = FIX(e);
        if (byte < 0 || byte > 255) die("bytes: byte fora de 0..255");
        ((Bytes *)bv)->data[i] = (uint8_t)byte;
    }
    cljn_gc_popn(1);
    return bv;
}
/* Convert a byte array to a persistent vector of fixnums 0..255.
   GC: roots the source and disables collection while conjoining. */
Value cljn_bytes_to_vec(Value b) {
    if (obj_type(b) != T_BYTES) die("bytes->vector: esperava bytes");
    cljn_gc_push(b);
    gc_disabled++;
    Value v = cljn_vec_empty();
    Bytes *bb = (Bytes *)b;
    for (int64_t i = 0; i < bb->len; i++) {
        v = cljn_conj(v, MK_FIX((int64_t)bb->data[i]));
    }
    gc_disabled--;
    cljn_gc_popn(1);
    return v;
}
/* Return TRUE when the byte array holds well-formed UTF-8, else FALSE.
   Rejects overlong forms, surrogates, and out-of-range code points. */
Value cljn_valid_utf8(Value b) {
    if (obj_type(b) != T_BYTES) return b2v(0);
    Bytes *bb = (Bytes *)b;
    const uint8_t *d = bb->data;
    int64_t n = bb->len, i = 0;
    while (i < n) {
        uint8_t c = d[i];
        int extra;
        uint32_t cp;
        if (c < 0x80) {
            i++;
            continue;
        } else if ((c & 0xE0) == 0xC0) {
            extra = 1;
            cp = (uint32_t)(c & 0x1F);
            if (c < 0xC2) return b2v(0);
        } else if ((c & 0xF0) == 0xE0) {
            extra = 2;
            cp = (uint32_t)(c & 0x0F);
        } else if ((c & 0xF8) == 0xF0) {
            extra = 3;
            cp = (uint32_t)(c & 0x07);
            if (c > 0xF4) return b2v(0);
        } else {
            return b2v(0);
        }
        if (i + extra >= n) return b2v(0);
        for (int k = 1; k <= extra; k++) {
            uint8_t cc = d[i + k];
            if ((cc & 0xC0) != 0x80) return b2v(0);
            cp = (cp << 6) | (uint32_t)(cc & 0x3F);
        }
        if (cp > 0x10FFFF) return b2v(0);
        if (cp >= 0xD800 && cp <= 0xDFFF) return b2v(0);
        if (extra == 2 && cp < 0x800) return b2v(0);
        if (extra == 3 && cp < 0x10000) return b2v(0);
        i += extra + 1;
    }
    return b2v(1);
}
/* Return byte at tagged fixnum index as a fixnum from 0 through 255. */
Value cljn_bget(Value b, Value i) {
    if (obj_type(b) != T_BYTES) die("bget: esperava bytes");
    if (!IS_FIX(i)) die("bget: índice deve ser inteiro");
    int64_t idx = FIX(i);
    Bytes *bb = (Bytes *)b;
    if (idx < 0 || idx >= bb->len) die("bget: índice fora dos limites");
    return MK_FIX((int64_t)bb->data[idx]);
}

/* Byte input stream: a Reader cursor over a byte array. */
Value cljn_byte_input_stream(Value b) {
    if (obj_type(b) != T_BYTES) die("byte-input-stream: esperava bytes");
    return mk_reader(RD_BYTES, b);
}
/* Byte output stream: a Writer accumulating bytes in its growable buffer. */
Value cljn_byte_output_stream(void) { return mk_std_writer(WR_BYTES); }
/* Read up to n bytes from a byte-input Reader into a new array, advancing the
   cursor. GC: roots the reader across allocation. */
Value cljn_read_bytes(Value rv, Value nv) {
    if (obj_type(rv) != T_READER) die("read-bytes: esperava reader");
    if (!IS_FIX(nv)) die("read-bytes: n deve ser inteiro");
    Reader *r = (Reader *)rv;
    Bytes *src = (Bytes *)r->src;
    int64_t n = FIX(nv);
    int64_t avail = src->len - r->pos;
    if (n > avail) n = avail;
    if (n < 0) n = 0;
    cljn_gc_push(rv);
    Value out = bytes_alloc(n);
    if (n) memcpy(((Bytes *)out)->data, ((Bytes *)((Reader *)rv)->src)->data + r->pos, (size_t)n);
    r->pos += n;
    cljn_gc_popn(1);
    return out;
}
/* Append a byte array to a byte-output Writer. */
Value cljn_write_bytes(Value wv, Value b) {
    if (obj_type(wv) != T_WRITER) die("write-bytes!: esperava writer");
    if (obj_type(b) != T_BYTES) die("write-bytes!: esperava bytes");
    Bytes *bb = (Bytes *)b;
    writer_write(wv, (const char *)bb->data, (size_t)bb->len);
    return NIL;
}
/* Return a copy of a byte-output Writer's accumulated bytes. */
Value cljn_output_bytes(Value wv) {
    if (obj_type(wv) != T_WRITER) die("output-bytes: esperava writer");
    Writer *w = (Writer *)wv;
    cljn_gc_push(wv);
    Value out = bytes_alloc((int64_t)w->len);
    if (w->len) memcpy(((Bytes *)out)->data, ((Writer *)wv)->buf, w->len);
    cljn_gc_popn(1);
    return out;
}
/* Read up to n items from a Reader: characters for text sources returned as a
   string, or bytes for byte sources returned as a byte array. */
Value cljn_read_block(Value rv, Value nv) {
    if (obj_type(rv) != T_READER) die("read-block!: esperava reader");
    if (!IS_FIX(nv)) die("read-block!: n deve ser inteiro");
    Reader *r = (Reader *)rv;
    int64_t n = FIX(nv);
    if (n < 0) n = 0;
    if (r->kind == RD_BYTES) return cljn_read_bytes(rv, nv);
    if (r->kind == RD_STRING) {
        Str *s = (Str *)r->src;
        int64_t start = r->pos, count = 0;
        while (count < n && r->pos < (int64_t)s->len) {
            int len = utf8_len((unsigned char)s->data[r->pos]);
            if (r->pos + len > (int64_t)s->len) len = 1;
            r->pos += len;
            count++;
        }
        return cljn_str_from(s->data + start, (long)(r->pos - start));
    }
    FILE *fp = (r->kind == RD_FILE) ? (FILE *)r->fp : stdin;
    if (!fp) return cljn_str_from("", 0);
    char *buf = (char *)xalloc(n ? n : 1);
    size_t got = fread(buf, 1, (size_t)n, fp);
    Value v = cljn_str_from(buf, (long)got);
    free(buf);
    return v;
}
/* Predicate: value is a byte-input Reader. */
Value cljn_byte_input_p(Value x) {
    return b2v(obj_type(x) == T_READER && ((Reader *)x)->kind == RD_BYTES);
}
/* Predicate: value is a byte-output Writer. */
Value cljn_byte_output_p(Value x) {
    return b2v(obj_type(x) == T_WRITER && ((Writer *)x)->kind == WR_BYTES);
}
/* Read a complete file in binary mode into a byte array. */
Value cljn_slurp_bytes(Value path) {
    if (obj_type(path) != T_STR) die("slurp-bytes: path deve ser string");
    cljn_gc_push(path);
    char *cp = io_cstr(path);
    FILE *f = fopen(cp, "rb");
    free(cp);
    if (!f) io_throw(io_kind(errno), "slurp-bytes", path, errno);
    size_t cap = 4096, len = 0;
    char *buf = (char *)xalloc(cap);
    for (;;) {
        if (len == cap) { cap *= 2; buf = (char *)xrealloc(buf, cap); }
        size_t n = fread(buf + len, 1, cap - len, f);
        len += n;
        if (n == 0) {
            if (ferror(f)) { int e = errno; fclose(f); free(buf); io_throw("other", "slurp-bytes", path, e); }
            break;
        }
    }
    fclose(f);
    Value bv = bytes_alloc((int64_t)len);
    memcpy(((Bytes *)bv)->data, buf, len);
    free(buf);
    cljn_gc_popn(1);
    return bv;
}
/* Write a byte array to a truncated binary file and return NIL. */
Value cljn_spit_bytes(Value path, Value b) {
    if (obj_type(path) != T_STR) die("spit-bytes: path deve ser string");
    if (obj_type(b) != T_BYTES) die("spit-bytes: esperava bytes");
    char *cp = io_cstr(path);
    FILE *f = fopen(cp, "wb");
    free(cp);
    if (!f) io_throw(io_kind(errno), "spit-bytes", path, errno);
    Bytes *bb = (Bytes *)b;
    if (bb->len && fwrite(bb->data, 1, bb->len, f) != (size_t)bb->len) {
        int e = errno; fclose(f); io_throw("other", "spit-bytes", path, e);
    }
    fclose(f);
    return NIL;
}

/*
 * Join two paths textually with POSIX separator semantics.
 *
 * An absolute second operand wins. The result does not normalize `.` or `..`.
 */
Value cljn_path_join(Value a, Value b) {
    if (obj_type(a) != T_STR || obj_type(b) != T_STR) die("path-join: esperava strings");
    Str *sa = (Str *)a, *sb = (Str *)b;
    if (sb->len > 0 && sb->data[0] == '/') return b;
    if (sa->len == 0) return b;
    size_t alen = sa->len;
    while (alen > 1 && sa->data[alen - 1] == '/') alen--;
    size_t total = alen + 1 + sb->len;
    Str *s = str_obj_alloc(T_STR, total);
    sa = (Str *)a; sb = (Str *)b;
    memcpy(s->data, sa->data, alen);
    s->data[alen] = '/';
    memcpy(s->data + alen + 1, sb->data, sb->len);
    return (Value)s;
}
/* Return the textual final path component as a newly allocated string. */
Value cljn_file_name(Value p) {
    if (obj_type(p) != T_STR) die("file-name: esperava string");
    Str *s = (Str *)p;
    size_t i = s->len;
    while (i > 0 && s->data[i - 1] != '/') i--;
    return cljn_str_from(s->data + i, (long)(s->len - i));
}
/* Return the textual parent path, or NIL when no separator exists. */
Value cljn_parent(Value p) {
    if (obj_type(p) != T_STR) die("parent: esperava string");
    Str *s = (Str *)p;
    size_t i = s->len;
    while (i > 0 && s->data[i - 1] != '/') i--;
    if (i == 0) return NIL;
    size_t end = i;
    while (end > 1 && s->data[end - 1] == '/') end--;
    return cljn_str_from(s->data, (long)end);
}

/* Open a truncated binary FILE* and transfer ownership to a Writer object. */
Value cljn_writer(Value path) {
    if (obj_type(path) != T_STR) die("writer: path deve ser string");
    cljn_gc_push(path);
    char *cp = io_cstr(path);
    FILE *f = fopen(cp, "wb");
    free(cp);
    if (!f) io_throw(io_kind(errno), "writer", path, errno);
    Writer *w = (Writer *)obj_alloc(sizeof(Writer), T_WRITER);
    w->kind = WR_FILE;
    w->buf = NULL;
    w->len = 0;
    w->cap = 0;
    w->fp = f;
    w->closed = 0;
    cljn_gc_popn(1);
    return (Value)w;
}
/* Open a binary FILE* and transfer ownership to a Reader object. */
Value cljn_reader(Value path) {
    if (obj_type(path) != T_STR) die("reader: path deve ser string");
    cljn_gc_push(path);
    char *cp = io_cstr(path);
    FILE *f = fopen(cp, "rb");
    free(cp);
    if (!f) io_throw(io_kind(errno), "reader", path, errno);
    Reader *r = (Reader *)obj_alloc(sizeof(Reader), T_READER);
    r->kind = RD_FILE;
    r->src = NIL;
    r->pos = 0;
    r->fp = f;
    r->pushback = NIL;
    r->closed = 0;
    r->jclass = NIL;
    cljn_gc_popn(1);
    /* `io/reader` of a file is a java.io.BufferedReader (#1085). */
    return reader_with_class((Value)r, "java.io.BufferedReader");
}
/* Idempotently close a Reader/Writer and mark it closed; closing releases any
   file descriptor and gates further stream I/O. A Java handle runs its
   `close` method through the bridge (#602). Other values are a no-op. */
Value cljn_close(Value x) {
    int t = obj_type(x);
    if (t == T_JAVA && jvm_hooks.op) {
        return java_close(x);
    }
    if (t == T_WRITER) {
        Writer *w = (Writer *)x;
        if (w->kind == WR_FILE && w->fp) { fclose((FILE *)w->fp); w->fp = NULL; }
        w->closed = 1;
    } else if (t == T_READER) {
        Reader *r = (Reader *)x;
        if (r->kind == RD_FILE && r->fp) { fclose((FILE *)r->fp); r->fp = NULL; }
        r->closed = 1;
    }
    return NIL;
}
/* Flush current *out* when it wraps stdout, stderr, or FILE*. A closed writer
 * raises :invalid-input, matching the pr/prn/newline stream contract. */
Value cljn_flush(void) {
    cljn_out_check();
    Writer *w = (Writer *)dynvar_get(VAR_OUT);
    if (w->kind == WR_STDOUT) fflush(stdout);
    else if (w->kind == WR_STDERR) fflush(stderr);
    else if (w->kind == WR_FILE && w->fp) fflush((FILE *)w->fp);
    return NIL;
}

/* Seek a file reader to absolute byte offset n and sync the cursor. The compiled
   wrapper validates a non-negative offset and a file reader first. */
Value cljn_seek_file(Value rv, Value nv) {
    if (obj_type(rv) != T_READER) die("seek!: esperava reader");
    Reader *r = (Reader *)rv;
    int64_t n = FIX(nv);
    if (r->kind == RD_FILE && r->fp) fseek((FILE *)r->fp, (long)n, SEEK_SET);
    r->pos = n;
    r->pushback = NIL;
    return NIL;
}
/* POSIX declarations kept explicit so the strict C-lint feature-macro level does
   not treat them as implicit. Linux x86_64 only: `off_t` is `long` (SAFETY). */
extern int ftruncate(int fildes, long length);
extern int fileno(FILE *stream);

/* Truncate a file writer to n bytes, flushing buffered output first. */
Value cljn_truncate_file(Value wv, Value nv) {
    if (obj_type(wv) != T_WRITER) die("truncate!: esperava writer");
    Writer *w = (Writer *)wv;
    int64_t n = FIX(nv);
    if (w->kind == WR_FILE && w->fp) {
        fflush((FILE *)w->fp);
        int rc = ftruncate(fileno((FILE *)w->fp), (long)n);
        (void)rc;
    }
    return NIL;
}
/* Return the current byte position of a file reader. */
Value cljn_position_file(Value rv) {
    if (obj_type(rv) != T_READER) die("position: esperava reader");
    Reader *r = (Reader *)rv;
    if (r->kind == RD_FILE && r->fp) {
        long p = ftell((FILE *)r->fp);
        return MK_FIX(p < 0 ? r->pos : (int64_t)p);
    }
    return MK_FIX(r->pos);
}
/* Predicate: value is a file-backed Reader. */
Value cljn_file_reader_p(Value x) {
    return b2v(obj_type(x) == T_READER && ((Reader *)x)->kind == RD_FILE);
}
/* Predicate: value is a file-backed Writer. */
Value cljn_file_writer_p(Value x) {
    return b2v(obj_type(x) == T_WRITER && ((Writer *)x)->kind == WR_FILE);
}

/* POSIX declarations kept explicit for the strict C-lint feature-macro level
   (SAFETY: Linux x86_64; `readlink` returns `ssize_t` = `long`). */
extern int symlink(const char *target, const char *linkpath);
extern long readlink(const char *pathname, char *buf, unsigned long bufsiz);
extern int lstat(const char *pathname, struct stat *statbuf);

/* Create a symbolic link `linkpath` pointing at `target`. Throws structured I/O
   ex-data on failure (for example when the link path already exists). */
Value cljn_create_symlink(Value target, Value linkpath) {
    if (obj_type(target) != T_STR || obj_type(linkpath) != T_STR) die("create-symlink!: esperava strings");
    cljn_gc_push(target);
    cljn_gc_push(linkpath);
    char *ct = io_cstr(target);
    char *cl = io_cstr(linkpath);
    int r = symlink(ct, cl);
    int e = errno;
    free(ct);
    free(cl);
    cljn_gc_popn(2);
    if (r != 0) io_throw(io_kind(e), "create-symlink!", linkpath, e);
    return NIL;
}
/* Read a symbolic link's target as a runtime string; throws when not a link. */
Value cljn_read_link(Value path) {
    if (obj_type(path) != T_STR) die("read-link: esperava string");
    cljn_gc_push(path);
    char *cp = io_cstr(path);
    char buf[4096];
    long n = readlink(cp, buf, sizeof(buf) - 1);
    int e = errno;
    free(cp);
    cljn_gc_popn(1);
    if (n < 0) io_throw(io_kind(e), "read-link", path, e);
    return cljn_str_from(buf, (long)n);
}
/* Predicate: path names a symbolic link (lstat + S_ISLNK). */
Value cljn_native_symlink_p(Value path) {
    if (obj_type(path) != T_STR) die("symlink?: esperava string");
    char *cp = io_cstr(path);
    struct stat st;
    int ok = (lstat(cp, &st) == 0) && S_ISLNK(st.st_mode);
    free(cp);
    return b2v(ok);
}

extern char *realpath(const char *path, char *resolved);

/* Predicate: path string is absolute (leading '/'). Pure lexical, no I/O. */
Value cljn_path_absolute(Value path) {
    if (obj_type(path) != T_STR) die("absolute?: esperava string");
    char *cp = io_cstr(path);
    int ok = cp[0] == '/';
    free(cp);
    return b2v(ok);
}

/* Lexically normalize a path string: collapse "." and resolve ".." against the
 * accumulated segments without touching the filesystem. Preserves a leading '/'
 * and returns "." for an empty relative result. Returns a fresh runtime string.
 * GC: input remains rooted; output allocated after native work completes. */
Value cljn_path_normalize(Value path) {
    if (obj_type(path) != T_STR) die("normalize: esperava string");
    cljn_gc_push(path);
    char *cp = io_cstr(path);
    long len = (long)strlen(cp);
    int absolute = cp[0] == '/';
    /* Collect kept segments as [start,end) slices into cp. */
    long *starts = (long *)malloc(sizeof(long) * (size_t)(len + 1));
    long *ends = (long *)malloc(sizeof(long) * (size_t)(len + 1));
    long nseg = 0;
    long i = 0;
    while (i < len) {
        while (i < len && cp[i] == '/') i++;
        long s = i;
        while (i < len && cp[i] != '/') i++;
        long e = i;
        if (e == s) continue;
        long slen = e - s;
        if (slen == 1 && cp[s] == '.') continue;
        if (slen == 2 && cp[s] == '.' && cp[s + 1] == '.') {
            if (nseg > 0 && !(ends[nseg - 1] - starts[nseg - 1] == 2 &&
                              cp[starts[nseg - 1]] == '.' &&
                              cp[starts[nseg - 1] + 1] == '.')) {
                nseg--; /* pop a concrete segment */
                continue;
            }
            if (absolute) continue; /* ".." above root is dropped */
        }
        starts[nseg] = s;
        ends[nseg] = e;
        nseg++;
    }
    /* Build result buffer: at most len + 2 bytes. */
    char *out = (char *)malloc((size_t)len + 2);
    long w = 0;
    if (absolute) out[w++] = '/';
    for (long k = 0; k < nseg; k++) {
        if (k > 0) out[w++] = '/';
        for (long j = starts[k]; j < ends[k]; j++) out[w++] = cp[j];
    }
    if (w == 0) out[w++] = '.'; /* empty relative result normalizes to "." */
    free(starts);
    free(ends);
    free(cp);
    cljn_gc_popn(1);
    Value r = cljn_str_from(out, w);
    free(out);
    return r;
}

/* Resolve a path to its canonical absolute form via realpath(3), following
 * symlinks and requiring every component to exist. Throws structured I/O
 * ex-data when the target is missing. GC: input rooted across the call. */
Value cljn_real_path(Value path) {
    if (obj_type(path) != T_STR) die("real-path: esperava string");
    cljn_gc_push(path);
    char *cp = io_cstr(path);
    char buf[4096];
    char *res = realpath(cp, buf);
    int e = errno;
    free(cp);
    cljn_gc_popn(1);
    if (res == 0) io_throw(io_kind(e), "real-path", path, e);
    return cljn_str_from(buf, (long)strlen(buf));
}

/* Invoke zero-arity thunk with *out* rebound to string capture.
 * Restores *out* and rethrows on exception; returns captured text normally.
 * GC: capture writer and prior *out* remain rooted across the thunk. */
Value cljn_with_out_str(Value thunk) {
    Value w = cljn_string_writer();
    cljn_gc_push(w);
    Value old = dynvar_get(VAR_OUT);
    cljn_gc_push(old);
    dyn_vars[VAR_OUT] = w;
    Handler h;
    h.prev = handler_top;
    h.saved_sp = gc_sp;
    h.saved_gc_disabled = gc_disabled;
    if (setjmp(h.env) == 0) {
        handler_top = &h;
        call_fn0(thunk);
        handler_top = h.prev;
    } else {
        handler_top = h.prev;
        gc_sp = h.saved_sp;
        gc_disabled = h.saved_gc_disabled;
        dyn_vars[VAR_OUT] = gc_stack[h.saved_sp - 1];
        return cljn_throw(exception_value);
    }
    dyn_vars[VAR_OUT] = old;
    Value s = cljn_writer_to_string(w);
    cljn_gc_popn(2);
    return s;
}

/* Invoke thunk with dynamic Var `id` rebound to `nv`.
 * Restores on normal and exceptional exit. `i` is volatile across longjmp.
 * GC: the new and prior Values remain rooted during the body. */
Value cljn_with_binding(Value id, Value nv, Value thunk) {
    volatile int i = (int)FIX(id);
    cljn_gc_push(nv);
    Value old = dynvar_get(i);
    cljn_gc_push(old);
    dyn_vars[i] = nv;
    Handler h;
    h.prev = handler_top;
    h.saved_sp = gc_sp;
    h.saved_gc_disabled = gc_disabled;
    Value r;
    if (setjmp(h.env) == 0) {
        handler_top = &h;
        r = call_fn0(thunk);
        handler_top = h.prev;
    } else {
        handler_top = h.prev;
        gc_sp = h.saved_sp;
        gc_disabled = h.saved_gc_disabled;
        dyn_vars[i] = gc_stack[h.saved_sp - 1];
        return cljn_throw(exception_value);
    }
    dyn_vars[i] = old;
    cljn_gc_popn(2);
    return r;
}
