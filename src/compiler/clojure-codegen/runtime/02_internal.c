/*
 * Internal entry points shared between runtime modules (#1210).
 *
 * Each prototype names a function or object that one module defines and
 * another module uses, as `make runtime-inventory` records it
 * (config/runtime-inventory.tsv, `require` records that cross a module of
 * clojure-codegen/src/runtime_modules.rs). In the single translation unit
 * they are `static` and these are forward declarations; built per module
 * (CLJN_SPLIT_RUNTIME) they are hidden globals, so each module compiles on
 * its own. A test checks that every cross-module reference is declared here.
 *
 * ABI: internal only. None of these is part of the generated-code ABI of
 * 01_abi.c, and none is exported from an executable.
 */

/* 10_gc.c */
void cljn_gc_popn(Value n);
void cljn_gc_push(Value v);
CLJN_INTERNAL _Noreturn void die(const char *m);
CLJN_INTERNAL void gc_collect_at_phase_boundary(void);
CLJN_INTERNAL_DATA int gc_disabled;
CLJN_INTERNAL void *gc_owned_alloc(size_t n);
CLJN_INTERNAL void gc_register_finalizer(int type, GcFinalizer finalize);
CLJN_INTERNAL void maybe_gc(void);
CLJN_INTERNAL Obj *obj_alloc(size_t size, int type);
CLJN_INTERNAL int obj_type(Value v);
CLJN_INTERNAL Str *str_obj_alloc(int type, size_t len);
CLJN_INTERNAL void *xalloc(size_t n);
CLJN_INTERNAL void *xrealloc(void *old, size_t n);

/* 20_values_and_functions.c */
CLJN_INTERNAL Value kw_intern_find(const char *p, size_t len);
CLJN_INTERNAL int64_t num_int64(Value v);
CLJN_INTERNAL int num_is_int64(Value v);
CLJN_INTERNAL Value num_long(int64_t n);

/* 30_vector.c */
CLJN_INTERNAL Value pv_nth(PVec *v, int64_t i);

/* 42_hash_maps.c */
Value cljn_map_assoc(Value map, Value k, Value v);
Value cljn_map_get(Value map, Value k);

/* 80_core_operations.c */
CLJN_INTERNAL Value b2v(int b);
CLJN_INTERNAL Value mk_float(double d);
CLJN_INTERNAL size_t named_slash(const Str *s);
CLJN_INTERNAL double num_to_double(Value v, const char *op);

/* 85_writers.c */
CLJN_INTERNAL_DATA Value dyn_vars[NDYNVAR];
CLJN_INTERNAL Value dynvar_get(int id);
CLJN_INTERNAL Value mk_reader(int kind, Value src);
CLJN_INTERNAL Value mk_std_writer(int kind);
CLJN_INTERNAL Value reader_with_class(Value r, const char *name);
CLJN_INTERNAL uint32_t utf8_decode(const char *p, int64_t avail, int *nout);
CLJN_INTERNAL int utf8_len(unsigned char c);
CLJN_INTERNAL void writer_write(Value w, const char *p, size_t n);

/* 90_print.c */
CLJN_INTERNAL void sb_init(SB *b);
CLJN_INTERNAL void sb_reserve(SB *b, size_t extra);
CLJN_INTERNAL void sb_str(SB *b, const char *s);
CLJN_INTERNAL void sb_write(SB *b, const char *s, size_t n);
/* Append one byte; inline in every module (90_print.c). */
static inline void sb_putc(SB *b, char c) {
    if (b->len == b->cap) {
        sb_reserve(b, 1);
    }
    b->p[b->len++] = c;
}

/* 98_host_objects.c */
CLJN_INTERNAL Value host_file_path_or_self(Value v);
CLJN_INTERNAL int host_url_p(Value v);
CLJN_INTERNAL Value java_close(Value handle);

/* 100_exceptions.c */
CLJN_INTERNAL Value call_fn0(Value f);
CLJN_INTERNAL Value call_fn2(Value f, Value a, Value b);
CLJN_INTERNAL_DATA Value exception_value;
CLJN_INTERNAL_DATA Handler *handler_top;

/* 130_io.c */
CLJN_INTERNAL char *io_cstr(Value s);
