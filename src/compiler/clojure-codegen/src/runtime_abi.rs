//! Cranelift import declarations for the C runtime ABI: one [`Runtime`]
//! field per `cljn_*` entry point, declared once per compiled object by
//! [`declare_runtime`]. Signatures here must match the corresponding
//! `runtime/*.c` definitions exactly; nothing in this module changes them.

use cranelift_codegen::ir::{types, AbiParam};
use cranelift_module::{DataId, FuncId, Linkage, Module};
use cranelift_object::ObjectModule;

/// Cranelift imports for the C runtime ABI.
pub(crate) struct Runtime {
    // Binary (Value, Value) -> Value operations.
    pub(crate) add: FuncId,
    pub(crate) sub: FuncId,
    pub(crate) mul: FuncId,
    pub(crate) quot: FuncId,
    pub(crate) mod_: FuncId,
    pub(crate) lt: FuncId,
    pub(crate) le: FuncId,
    pub(crate) gt: FuncId,
    pub(crate) ge: FuncId,
    /// ABI: `cljn_max2` in runtime/80_core_operations.c, the non-fixnum path of `(max a b)` (#471).
    pub(crate) max2: FuncId,
    /// ABI: `cljn_min2` in runtime/80_core_operations.c, the non-fixnum path of `(min a b)` (#471).
    pub(crate) min2: FuncId,
    pub(crate) eq: FuncId,
    pub(crate) cons: FuncId,
    pub(crate) str_concat: FuncId,
    /// ABI: concatenate three converted strings in runtime/90_print.c.
    pub(crate) str_concat3: FuncId,
    /// ABI: literal-key lookup in runtime/60_records_and_dispatch.c.
    pub(crate) p_get_keyword: FuncId,
    /// ABI: literal-key lookup with fallback in runtime/60_records_and_dispatch.c.
    pub(crate) p_get_keyword_or: FuncId,
    // Unary Value -> Value operations.
    pub(crate) inc: FuncId,
    /// ABI: `cljn_unchecked_inc` in runtime/81_long_bits.c.
    pub(crate) unchecked_inc: FuncId,
    pub(crate) dec: FuncId,
    pub(crate) not_: FuncId,
    pub(crate) nilp: FuncId,
    pub(crate) emptyp: FuncId,
    pub(crate) first: FuncId,
    pub(crate) rest: FuncId,
    pub(crate) count: FuncId,
    pub(crate) to_str: FuncId,
    // Constructors, predicates, and output.
    pub(crate) empty: FuncId,       // ()->i64
    pub(crate) str_from: FuncId,    // (ptr,i64)->i64
    pub(crate) truthy: FuncId,      // (i64)->i32
    pub(crate) print: FuncId,       // (i64)->void
    pub(crate) pr: FuncId,          // (i64)->void, readable form (#350)
    pub(crate) print_space: FuncId, // ()->void
    pub(crate) print_newline: FuncId,
    pub(crate) out_check: FuncId,   // ()->void, throws on closed *out*
    pub(crate) out_newline: FuncId, // ()->void, checked newline
    // GC shadow-stack frame operations.
    pub(crate) gc_enter: FuncId, // (slot_count) -> base.
    // GC: push/pop/set lower to direct stores in these exported globals.
    pub(crate) gc_stack_data: DataId,    // Value gc_stack[]
    pub(crate) gc_sp_data: DataId,       // int64_t gc_sp
    pub(crate) const_cache_data: DataId, // Value cljn_const_cache[]
    pub(crate) const_register: FuncId,   // (id,v)->void
    // First-class function objects.
    pub(crate) make_fn: FuncId,  // (code,arity,nfree)->fn
    pub(crate) set_free: FuncId, // (fn,i,v)->void
    pub(crate) fn_free: FuncId,  // (fn,i)->v
    pub(crate) fn_code: FuncId,  // (fn)->code
    pub(crate) as_fn: FuncId,    // (v)->fn: v itself or a key/collection wrapper (#317)
    // ABI: uniform entry convention is (self, argc, argv).
    // ABI: runtime/100_exceptions.c `cljn_throw_arity` (#1064); never returns.
    pub(crate) throw_arity: FuncId,  // (argc,bytes,len)->void
    pub(crate) collect_rest: FuncId, // (argc,argv,nfixed)->list
    pub(crate) spread_args: FuncId,  // (fixed_argc,coll)->argc_total
    // Collections and runtime facilities.
    pub(crate) kw: FuncId, // (ptr,len)->kw
    // ABI: symbol entries match runtime/20_values_and_functions.c and 80_core_operations.c.
    pub(crate) sym: FuncId,     // (ptr,len)->symbol (cljn_sym)
    pub(crate) symbolp: FuncId, // (x)->bool (cljn_symbolp)
    pub(crate) seqp: FuncId,    // (x)->bool (cljn_seqp)
    // ABI: string entries match runtime/95_strings.c (issue #230).
    pub(crate) str_index_of: FuncId,    // (s,sub,from)->fixnum|nil
    pub(crate) str_starts_with: FuncId, // (s,prefix)->bool
    pub(crate) str_ends_with: FuncId,   // (s,suffix)->bool
    pub(crate) str_replace: FuncId,     // (s,match,repl)->string
    pub(crate) str_upper: FuncId,       // (s)->string
    pub(crate) str_lower: FuncId,       // (s)->string
    pub(crate) str_trim: FuncId,        // (s, fixnum side and whitespace flags)->string
    pub(crate) str_sub: FuncId,         // (s,start,end)->string (issue #229)
    pub(crate) str_capitalize: FuncId,  // (s)->string (issue #229)
    pub(crate) str_float_text: FuncId,  // (conversion,precision,x)->string (issue #649)
    pub(crate) keyword: FuncId,         // (x)->keyword|nil (cljn_keyword)
    pub(crate) keyword2: FuncId,        // (ns,name)->keyword (cljn_keyword2)
    // ABI: runtime queries match runtime/60_records_and_dispatch.c (issue #290).
    pub(crate) fnp: FuncId,       // (x)->bool (cljn_fnp)
    pub(crate) sortedp: FuncId,   // (x)->bool (cljn_sortedp)
    pub(crate) setp: FuncId,      // (x)->bool (cljn_setp, issue #308)
    pub(crate) satisfies: FuncId, // (method_id,x)->bool (cljn_satisfies)
    pub(crate) identical: FuncId, // (x,y)->bool (cljn_identical, #349)
    // ABI: runtime/81_long_bits.c `cljn_bit_and` (#859, #890).
    pub(crate) bit_and: FuncId, // (x,y)->Long (cljn_bit_and)
    // ABI: runtime/81_long_bits.c `cljn_bits`, `cljn_long`,
    // `cljn_unchecked_long` and `cljn_unchecked_int` (#890).
    pub(crate) bits: FuncId,           // (op,x,y)->Long|bool (cljn_bits)
    pub(crate) long_of: FuncId,        // (x)->Long (cljn_long)
    pub(crate) unchecked_long: FuncId, // (x)->Long (cljn_unchecked_long)
    pub(crate) unchecked_int: FuncId,  // (x)->int (cljn_unchecked_int)
    // ABI: runtime/20_values_and_functions.c `cljn_long_from_halves` (ADR-0026).
    pub(crate) long_from_halves: FuncId, // (high,low)->Long (cljn_long_from_halves)
    // ABI: runtime/25_bigint.c `cljn_bigint_parse` (ADR-0027).
    pub(crate) bigint_parse: FuncId, // (text,radix,java?)->BigInt|nil (cljn_bigint_parse)
    // ABI: runtime/25_bigint.c `cljn_integer_to_string` (ADR-0027).
    pub(crate) integer_to_string: FuncId, // (n,radix)->string (cljn_integer_to_string)
    // ABI: runtime/27_bigint_conversion.c `cljn_promoting_arith` (ADR-0027, #911).
    pub(crate) promoting_arith: FuncId, // (op,a,b)->number (cljn_promoting_arith)
    // ABI: runtime/82_math.c `cljn_math` (#996).
    pub(crate) math: FuncId, // (op,x,y)->number (cljn_math)
    // ABI: runtime/86_hasheq.c `cljn_hasheq` (#1074).
    pub(crate) hasheq: FuncId, // (op,x,y)->int fixnum (cljn_hasheq)
    // ABI: runtime/170_process.c `cljn_process_control` (#606).
    pub(crate) process_control: FuncId, // (op,a,b)->nil (cljn_process_control)
    // ABI: runtime/110_multimethods.c `cljn_multi_method` (#1002).
    pub(crate) multi_method: FuncId, // (mid,dv)->fn|nil (cljn_multi_method)
    // ABI: runtime/27_bigint_conversion.c `cljn_double_to_integer` (ADR-0027, #911).
    pub(crate) double_to_integer: FuncId, // (d,java?)->BigInt|nil (cljn_double_to_integer)
    // ABI: runtime/28_ratio.c `cljn_ratio_part` (ADR-0027, #912).
    pub(crate) ratio_part: FuncId, // (ratio,part)->BigInteger|nil (cljn_ratio_part)
    // ABI: runtime/50_sorted_collections.c `cljn_sorted_empty_by` (#1103).
    pub(crate) sorted_empty_by: FuncId, // (kind|sorted,comparator)->sorted coll
    // ABI: runtime/50_sorted_collections.c `cljn_sorted_comparator` (#1132).
    pub(crate) sorted_comparator: FuncId, // (coll)->comparator fn|nil
    // ABI: runtime/29_bigdec.c `cljn_to_bigdec` (ADR-0027, #914).
    pub(crate) to_bigdec: FuncId, // (x)->BigDecimal|nil (cljn_to_bigdec)
    // ABI: runtime/29_bigdec.c `cljn_bigdec_integer` (ADR-0027, #914).
    pub(crate) bigdec_integer: FuncId, // (d)->BigInteger|nil (cljn_bigdec_integer)
    // ABI: runtime/100_exceptions.c `cljn_set_not_fn_hook` (#963).
    pub(crate) set_not_fn_hook: FuncId, // (f)->nil (cljn_set_not_fn_hook)
    // ABI: runtime/60_records_and_dispatch.c `cljn_set_no_method_hook` (#1057).
    pub(crate) set_no_method_hook: FuncId, // (f)->nil
    // ABI: runtime/100_exceptions.c `cljn_set_cast_hook` (#1062).
    pub(crate) set_cast_hook: FuncId, // (f)->nil
    // ABI: runtime/100_exceptions.c `cljn_set_arity_hook` (#1064).
    pub(crate) set_arity_hook: FuncId, // (f)->nil
    // ABI: runtime/102_stack_guard.c `cljn_set_stack_overflow_hook` (#1100).
    pub(crate) set_stack_overflow_hook: FuncId, // (f)->nil
    // ABI: runtime/102_stack_guard.c `cljn_throw_stack_overflow`; never returns.
    pub(crate) throw_stack_overflow: FuncId, // ()->void
    // ABI: runtime/102_stack_guard.c `uintptr_t cljn_stack_limit`.
    pub(crate) stack_limit_data: DataId,
    pub(crate) gensym_next: FuncId, // ()->fixnum (cljn_gensym_next)
    // ABI: runtime/98_host_objects.c `cljn_random_uuid` (#747).
    pub(crate) random_uuid: FuncId, // ()->string (cljn_random_uuid)
    // ABI: string builders match runtime/97_string_builder.c (#324).
    pub(crate) sb_new: FuncId,       // (capacity)->builder (cljn_sb_new)
    pub(crate) sb_append: FuncId,    // (builder,string)->builder (cljn_sb_append)
    pub(crate) sb_to_string: FuncId, // (builder)->string (cljn_sb_to_string)
    pub(crate) sb_length: FuncId,    // (builder)->fixnum (cljn_sb_length)
    pub(crate) sb_delete: FuncId,    // (builder, fixnum)->builder (cljn_sb_delete)
    pub(crate) sb_resize: FuncId,    // (builder, fixnum)->nil (cljn_sb_resize)
    pub(crate) sb_capacity: FuncId,  // (builder)->fixnum (cljn_sb_capacity)
    pub(crate) sbp: FuncId,          // (x)->bool (cljn_sbp)
    // ABI: host objects match runtime/98_host_objects.c (#325).
    pub(crate) host_object_new: FuncId, // (class,fields)->object (cljn_host_object_new)
    pub(crate) host_object_class: FuncId, // (x)->symbol|nil (cljn_host_object_class)
    pub(crate) host_object_slot: FuncId, // (object,index)->value (cljn_host_object_slot)
    pub(crate) host_object_set: FuncId, // (object,index,value)->value (cljn_host_object_set)
    // ABI: generic JVM bridge entry, runtime/98_host_objects.c `cljn_jvm` (#459).
    pub(crate) jvm: FuncId, // (opcode,subject,payload)->value (cljn_jvm)
    // ABI: regex engine matches runtime/99_regex_program.c and 99_regex_match.c (#371).
    pub(crate) regex_compile: FuncId, // (source)->bytes|message (cljn_regex_compile)
    pub(crate) regex_find: FuncId,    // (program,string,start)->nil|vector (cljn_regex_find)
    pub(crate) regex_matches: FuncId, // (program,string)->nil|vector (cljn_regex_matches)
    pub(crate) regex_slice: FuncId,   // (string,from,to|nil)->string (cljn_regex_slice, #372)
    pub(crate) regex_next: FuncId,    // (string,cursor)->cursor|nil (cljn_regex_next, #372)
    // ABI: print-method hook matches runtime/90_print.c (#391).
    pub(crate) print_set_hook: FuncId, // (fn)->nil (cljn_print_set_hook)
    pub(crate) print_native: FuncId,   // (writer,value)->nil (cljn_print_native)
    // ABI: mutable references match runtime/80_core_operations.c (issue #280).
    pub(crate) ref_new: FuncId,   // (kind,value)->ref (cljn_ref_new)
    pub(crate) ref_get: FuncId,   // (ref)->value (cljn_ref_get)
    pub(crate) ref_put: FuncId,   // (ref,kind,value)->value (cljn_ref_put)
    pub(crate) ref_kind: FuncId,  // (x)->fixnum (cljn_ref_kind)
    pub(crate) symbol: FuncId,    // (x)->symbol (cljn_symbol)
    pub(crate) symbol2: FuncId,   // (ns,name)->symbol (cljn_symbol2)
    pub(crate) name: FuncId,      // (x)->string (cljn_name)
    pub(crate) namespace: FuncId, // (x)->string|nil (cljn_namespace)
    pub(crate) vec_empty: FuncId, // ()->vec
    /// `cljn_vec_of(items, n)`: a vector of `n <= 32` rooted items (#654).
    pub(crate) vec_of: FuncId, // (ptr,i64)->vec
    pub(crate) set_alloc: FuncId, // (n)->set
    pub(crate) set_push: FuncId,  // (set,x)->void, no membership check
    pub(crate) map_alloc: FuncId, // (n)->map
    pub(crate) map_set: FuncId,   // (map,i,k,v)->void
    // ABI: runtime/41_hash_sets.c `cljn_set_unique`, 42_hash_maps.c `cljn_map_unique`
    // (#1082, #1112): (coll, raw UNIQUE_* flags)->coll, which may be a new hash
    // collection; throws on a literal repeat.
    pub(crate) set_unique: FuncId,
    pub(crate) map_unique: FuncId,
    pub(crate) p_get: FuncId,                   // (coll,key)->v
    pub(crate) p_get_or: FuncId,                // (coll,key,nf)->v (get aridade 3)
    pub(crate) p_nth: FuncId,                   // (coll,i)->v   (nth aridade 2)
    pub(crate) p_nth_or: FuncId,                // (coll,i,nf)->v (nth aridade 3)
    pub(crate) p_assoc: FuncId,                 // (coll,k,v)->coll
    pub(crate) p_dissoc: FuncId,                // (map,k)->map
    pub(crate) p_contains: FuncId,              // (coll,key)->bool
    pub(crate) p_keys: FuncId,                  // (map)->list
    pub(crate) p_vals: FuncId,                  // (map)->list
    pub(crate) p_conj: FuncId,                  // (coll,x)->coll
    pub(crate) sorted_map_empty: FuncId,        // ()->sorted-map
    pub(crate) sorted_set_empty: FuncId,        // ()->sorted-set
    pub(crate) sorted_assoc: FuncId,            // (smap,k,v)->smap
    pub(crate) compare: FuncId,                 // (a,b)->fixnum(-1/0/1)
    pub(crate) try_: FuncId,                    // (body_fn,catch_fn|nil,finally_fn|nil)->v
    pub(crate) throw_: FuncId,                  // (v)->! (longjmp)
    pub(crate) multi_register: FuncId,          // (mid,dispatch_fn)->void
    pub(crate) multi_call: FuncId,              // (mid,argc,argv)->v
    pub(crate) slurp: FuncId,                   // (path)->string
    pub(crate) spit: FuncId,                    // (path,content)->nil
    pub(crate) file_exists: FuncId,             // (path)->bool
    pub(crate) getenv: FuncId,                  // (name)->string|nil
    pub(crate) with_out_str: FuncId,            // (thunk)->string
    pub(crate) var_get: FuncId,                 // (id) -> dynamic Var value.
    pub(crate) with_binding: FuncId,            // (id, value, thunk) -> body result.
    pub(crate) read_line: FuncId,               // () -> string|nil from *in*.
    pub(crate) string_reader: FuncId,           // (string) -> reader.
    pub(crate) string_writer: FuncId,           // () -> writer.
    pub(crate) writer_to_string: FuncId,        // (writer) -> string.
    pub(crate) stream_closed: FuncId,           // (x) -> nil|bool.
    pub(crate) reader_p: FuncId,                // (x) -> bool.
    pub(crate) writer_p: FuncId,                // (x) -> bool.
    pub(crate) read_char_from: FuncId,          // (reader) -> char|nil.
    pub(crate) read_line_from: FuncId,          // (reader) -> string|nil.
    pub(crate) unread_char_to: FuncId,          // (reader,char) -> nil.
    pub(crate) write_to: FuncId,                // (writer,string) -> nil.
    pub(crate) flush_writer: FuncId,            // (writer) -> nil.
    pub(crate) closeable_p: FuncId,             // (x) -> bool.
    pub(crate) char_of: FuncId,                 // (int|char)->char
    pub(crate) int_of: FuncId,                  // (x)->int fixnum (cljn_int, 81_long_bits.c)
    pub(crate) charp: FuncId,                   // (x)->bool
    pub(crate) read_char: FuncId,               // ()->char|nil
    pub(crate) path_join: FuncId,               // (a,b)->string
    pub(crate) file_name: FuncId,               // (p)->string
    pub(crate) parent: FuncId,                  // (p)->string|nil
    pub(crate) bytes: FuncId,                   // (string)->bytes
    pub(crate) bytes_to_string: FuncId,         // (bytes)->string
    pub(crate) bget: FuncId,                    // (bytes,i)->fixnum
    pub(crate) bset: FuncId,                    // (bytes,i,octet)->nil; ABI: cljn_bset (#452)
    pub(crate) bytes_of_vec: FuncId,            // (vec)->bytes
    pub(crate) bytes_to_vec: FuncId,            // (bytes)->vec
    pub(crate) valid_utf8: FuncId,              // (bytes)->bool
    pub(crate) byte_input_stream: FuncId,       // (bytes)->reader
    pub(crate) byte_output_stream: FuncId,      // ()->writer
    pub(crate) read_bytes: FuncId,              // (reader,n)->bytes
    pub(crate) write_bytes: FuncId,             // (writer,bytes)->nil
    pub(crate) output_bytes: FuncId,            // (writer)->bytes
    pub(crate) read_block: FuncId,              // (reader,n)->string|bytes
    pub(crate) byte_input_p: FuncId,            // (x)->bool
    pub(crate) byte_output_p: FuncId,           // (x)->bool
    pub(crate) seek_file: FuncId,               // (reader,n)->nil
    pub(crate) truncate_file: FuncId,           // (writer,n)->nil
    pub(crate) position_file: FuncId,           // (reader)->fixnum
    pub(crate) file_reader_p: FuncId,           // (x)->bool
    pub(crate) file_writer_p: FuncId,           // (x)->bool
    pub(crate) create_symlink: FuncId,          // (target,link)->nil
    pub(crate) read_link: FuncId,               // (path)->string
    pub(crate) native_symlink_p: FuncId,        // (x)->bool
    pub(crate) path_absolute: FuncId,           // (path)->bool
    pub(crate) path_normalize: FuncId,          // (path)->string
    pub(crate) real_path: FuncId,               // (path)->string
    pub(crate) process_cwd: FuncId,             // ()->string
    pub(crate) process_environment: FuncId,     // ()->map
    pub(crate) process_stop_handler: FuncId,    // ()->nil
    pub(crate) process_stop_requested: FuncId,  // ()->bool
    pub(crate) process_run: FuncId, // (argv, [in dir env]) -> [exit out err] or error text (#993)
    pub(crate) process_info: FuncId, // () -> [pid os-name os-arch] (#993)
    pub(crate) slurp_bytes: FuncId, // (path)->bytes
    pub(crate) spit_bytes: FuncId,  // (path,bytes)->nil
    pub(crate) read_string: FuncId, // (string) -> parsed EDN value
    pub(crate) read_from: FuncId,   // (reader) -> parsed form
    pub(crate) read_string_tagged: FuncId, // (string, tag fn) -> parsed EDN value (#752)
    pub(crate) read_from_tagged: FuncId, // (reader, tag fn) -> parsed form (#752)
    pub(crate) reader_eof: FuncId,  // (reader) -> bool
    pub(crate) set_args: FuncId,    // (raw argc, raw argv) -> void
    pub(crate) writer_open: FuncId, // (path) -> file writer.
    pub(crate) reader_open: FuncId, // (path) -> file reader.
    pub(crate) close: FuncId,       // (closeable) -> nil.
    pub(crate) flush: FuncId,       // () -> nil; flushes *out*.
    pub(crate) mkdir: FuncId,       // (path)->nil
    pub(crate) mkdirs: FuncId,      // (path) -> nil, recursively.
    pub(crate) list_dir: FuncId,    // (path) -> vector of names.
    pub(crate) delete_file: FuncId, // (path)->nil
    pub(crate) rename: FuncId,      // (from,to)->nil
    pub(crate) directoryp: FuncId,  // (path)->bool
    pub(crate) filep: FuncId,       // (path)->bool
    pub(crate) file_size: FuncId,   // (path)->fixnum
    pub(crate) file_modified: FuncId, // (path)->fixnum
    pub(crate) global_get: FuncId,  // (idx)->valor do def global (ADR-0013)
    pub(crate) global_set: FuncId,  // (idx,v)->v (inicializa def global)
    pub(crate) div: FuncId,         // (a,b)->fixnum|float
    pub(crate) floatp: FuncId,      // (x)->bool
    pub(crate) double_of: FuncId,   // (x)->float
    pub(crate) unchecked_byte: FuncId, // (x)->Byte imediato (#461)
    pub(crate) stringp: FuncId,     // (x)->bool
    pub(crate) intp: FuncId,        // (x)->bool
    pub(crate) keywordp: FuncId,    // (x)->bool
    pub(crate) vec_meta: FuncId,    // (vector)->metadata (cljn_vec_meta)
    pub(crate) vec_with_meta: FuncId, // (vector,metadata)->vector (cljn_vec_with_meta)
    pub(crate) vectorp: FuncId,     // (x)->bool
    pub(crate) bytesp: FuncId,      // (x)->bool
    pub(crate) str_split: FuncId,   // (string,char)->vetor de strings
    pub(crate) parse_http_request: FuncId, // (string)->mapa de requisição (ADR-0013 Gate 4)
    pub(crate) serialize_http_response: FuncId, // (mapa)->string de resposta HTTP
    pub(crate) http_server_open: FuncId, // (port)->servidor
    pub(crate) http_server_open_host: FuncId, // (port,host)->servidor (#645)
    pub(crate) http_server_port: FuncId, // (server)->fixnum
    pub(crate) http_server_accept: FuncId, // (server)->requisição
    pub(crate) http_server_respond: FuncId, // (server,resp)->nil
    pub(crate) http_server_close: FuncId, // (server)->nil
    pub(crate) http_server_stop: FuncId, // (server)->nil (para o loop)
    pub(crate) float_from_bits: FuncId, // (raw_i64)->float (literais)
    pub(crate) transient: FuncId,   // (coll)->transient
    pub(crate) persistent_bang: FuncId, // (t)->coll
    pub(crate) conj_bang: FuncId,   // (t,x)->t
    pub(crate) assoc_bang: FuncId,  // (t,k,v)->t
    pub(crate) dissoc_bang: FuncId, // (t,k)->t
    pub(crate) make_record: FuncId, // (type_name,map)->record
    // Protocol and capability dispatch.
    pub(crate) type_key: FuncId,   // (v)->key
    pub(crate) class_code: FuncId, // (v)->key|concrete class code (#417)
    /// Numeric zero predicate (cljn_zerop, runtime/29_bigdec.c).
    pub(crate) zerop: FuncId,
    /// Sequence conversion (cljn_seq, runtime/80_core_operations.c).
    pub(crate) seq: FuncId,
    /// Lazy sequence constructor (cljn_lazy_seq, runtime/98_host_objects.c).
    pub(crate) lazy_seq: FuncId,
    /// Lazy filter cursor (cljn_lazy_filter, runtime/99_lazy_filter.c).
    pub(crate) lazy_filter: FuncId,
    pub(crate) class_isa: FuncId, // (child,ancestor)->bool (#417)
    pub(crate) map_entry: FuncId, // ABI: 50_sorted_collections.c `cljn_map_entry` (#1116)
    // ABI: runtime/85_writers.c `cljn_reader_class` (#1085).
    pub(crate) reader_class: FuncId, // (reader,class symbol)->reader
    pub(crate) register_method: FuncId, // (mid,key,impl)->void
    pub(crate) lookup_protocol: FuncId, // (mid,key)->impl|NIL with Map/Object fallback (#462)
    // ABI: runtime/60_records_and_dispatch.c `cljn_no_method` (#1057).
    pub(crate) no_method: FuncId, // (missing, receiver)->noreturn
    // ABI: reference metadata matches runtime/80_core_operations.c (#903).
    pub(crate) ref_meta: FuncId,        // (ref)->meta (cljn_ref_meta)
    pub(crate) ref_set_meta: FuncId,    // (ref,meta)->meta (cljn_ref_set_meta)
    pub(crate) ref_watches: FuncId,     // (ref)->watches (cljn_ref_watches, #1129)
    pub(crate) ref_set_watches: FuncId, // (ref,watches)->watches (cljn_ref_set_watches)
    // ABI: runtime/98_host_objects.c `cljn_uuid_parse` (#896).
    pub(crate) uuid_parse: FuncId, // (text)->canonical|[class-code message]
}

/// Declares every imported runtime function and data symbol in `m` and returns
/// their ids.
///
/// Each declaration fixes the Cranelift signature of a `cljn_*` C function, and
/// the `gc_stack`/`gc_sp`/constant-cache data symbols that generated code reads
/// directly.
///
/// ABI: every signature must match the C definition in `runtime/`; a mismatch is
/// not detected at link time and corrupts arguments at run time.
///
/// # Panics
///
/// Panics if the module rejects a declaration, which only happens for a
/// duplicate name with a different signature.
pub(crate) fn declare_runtime(m: &mut ObjectModule, ptr: types::Type) -> Runtime {
    let bin = |m: &mut ObjectModule, name: &str| {
        let mut s = m.make_signature();
        s.params.push(AbiParam::new(types::I64));
        s.params.push(AbiParam::new(types::I64));
        s.returns.push(AbiParam::new(types::I64));
        m.declare_function(name, Linkage::Import, &s).unwrap()
    };
    // A `(ptr, len) -> Value` constructor over static UTF-8 bytes.
    let bytes_constructor = |m: &mut ObjectModule, name: &str| {
        let mut s = m.make_signature();
        s.params.push(AbiParam::new(ptr));
        s.params.push(AbiParam::new(types::I64));
        s.returns.push(AbiParam::new(types::I64));
        m.declare_function(name, Linkage::Import, &s).unwrap()
    };
    let nullary = |m: &mut ObjectModule, name: &str| {
        let mut s = m.make_signature();
        s.returns.push(AbiParam::new(types::I64));
        m.declare_function(name, Linkage::Import, &s).unwrap()
    };
    let una = |m: &mut ObjectModule, name: &str| {
        let mut s = m.make_signature();
        s.params.push(AbiParam::new(types::I64));
        s.returns.push(AbiParam::new(types::I64));
        m.declare_function(name, Linkage::Import, &s).unwrap()
    };
    let voidfn = |m: &mut ObjectModule, name: &str, has_arg: bool| {
        let mut s = m.make_signature();
        if has_arg {
            s.params.push(AbiParam::new(types::I64));
        }
        m.declare_function(name, Linkage::Import, &s).unwrap()
    };
    let bin_void = |m: &mut ObjectModule, name: &str| {
        let mut s = m.make_signature();
        s.params.push(AbiParam::new(types::I64));
        s.params.push(AbiParam::new(types::I64));
        m.declare_function(name, Linkage::Import, &s).unwrap()
    };
    let ternary = |m: &mut ObjectModule, name: &str| {
        let mut s = m.make_signature();
        for _ in 0..3 {
            s.params.push(AbiParam::new(types::I64));
        }
        s.returns.push(AbiParam::new(types::I64));
        m.declare_function(name, Linkage::Import, &s).unwrap()
    };
    let ternary_void = |m: &mut ObjectModule, name: &str| {
        let mut s = m.make_signature();
        for _ in 0..3 {
            s.params.push(AbiParam::new(types::I64));
        }
        m.declare_function(name, Linkage::Import, &s).unwrap()
    };
    let quaternary_void = |m: &mut ObjectModule, name: &str| {
        let mut s = m.make_signature();
        for _ in 0..4 {
            s.params.push(AbiParam::new(types::I64));
        }
        m.declare_function(name, Linkage::Import, &s).unwrap()
    };

    let mut str_from_sig = m.make_signature();
    str_from_sig.params.push(AbiParam::new(ptr));
    str_from_sig.params.push(AbiParam::new(types::I64));
    str_from_sig.returns.push(AbiParam::new(types::I64));
    let str_from = m
        .declare_function("cljn_str_from", Linkage::Import, &str_from_sig)
        .unwrap();

    // ABI: `Value cljn_vec_of(const Value *items, int64_t n)` in runtime/30_vector.c.
    let vec_of = m
        .declare_function("cljn_vec_of", Linkage::Import, &str_from_sig)
        .unwrap();

    let mut empty_sig = m.make_signature();
    empty_sig.returns.push(AbiParam::new(types::I64));
    let empty = m
        .declare_function("cljn_empty", Linkage::Import, &empty_sig)
        .unwrap();

    let mut truthy_sig = m.make_signature();
    truthy_sig.params.push(AbiParam::new(types::I64));
    truthy_sig.returns.push(AbiParam::new(types::I32));
    let truthy = m
        .declare_function("cljn_truthy", Linkage::Import, &truthy_sig)
        .unwrap();

    Runtime {
        add: bin(m, "cljn_add"),
        sub: bin(m, "cljn_sub"),
        mul: bin(m, "cljn_mul"),
        quot: bin(m, "cljn_quot"),
        mod_: bin(m, "cljn_mod"),
        lt: bin(m, "cljn_lt"),
        le: bin(m, "cljn_le"),
        gt: bin(m, "cljn_gt"),
        ge: bin(m, "cljn_ge"),
        max2: bin(m, "cljn_max2"),
        min2: bin(m, "cljn_min2"),
        eq: bin(m, "cljn_eq"),
        cons: bin(m, "cljn_cons"),
        str_concat: bin(m, "cljn_str_concat"),
        str_concat3: ternary(m, "cljn_str_concat3"),
        inc: una(m, "cljn_inc"),
        unchecked_inc: una(m, "cljn_unchecked_inc"),
        dec: una(m, "cljn_dec"),
        not_: una(m, "cljn_not"),
        nilp: una(m, "cljn_nilp"),
        emptyp: una(m, "cljn_emptyp"),
        first: una(m, "cljn_first"),
        rest: una(m, "cljn_rest"),
        count: una(m, "cljn_count"),
        to_str: una(m, "cljn_to_str"),
        empty,
        str_from,
        truthy,
        print: voidfn(m, "cljn_print", true),
        pr: voidfn(m, "cljn_pr", true),
        print_space: voidfn(m, "cljn_print_space", false),
        print_newline: voidfn(m, "cljn_print_newline", false),
        out_check: voidfn(m, "cljn_out_check", false),
        out_newline: voidfn(m, "cljn_out_newline", false),
        gc_enter: una(m, "cljn_gc_enter"),
        gc_stack_data: m
            .declare_data("gc_stack", Linkage::Import, true, false)
            .unwrap(),
        const_cache_data: m
            .declare_data("cljn_const_cache", Linkage::Import, true, false)
            .unwrap(),
        const_register: bin_void(m, "cljn_const_register"),
        gc_sp_data: m
            .declare_data("gc_sp", Linkage::Import, true, false)
            .unwrap(),
        make_fn: ternary(m, "cljn_make_fn"),
        set_free: ternary_void(m, "cljn_fn_set_free"),
        fn_free: bin(m, "cljn_fn_free"),
        fn_code: una(m, "cljn_fn_code"),
        as_fn: una(m, "cljn_as_fn"),
        throw_arity: ternary_void(m, "cljn_throw_arity"),
        collect_rest: ternary(m, "cljn_collect_rest"),
        spread_args: bin(m, "cljn_spread_args"),
        kw: bytes_constructor(m, "cljn_kw"),
        sym: bytes_constructor(m, "cljn_sym"),
        symbolp: una(m, "cljn_symbolp"),
        seqp: una(m, "cljn_seqp"),
        str_index_of: ternary(m, "cljn_str_index_of"),
        str_starts_with: bin(m, "cljn_str_starts_with"),
        str_ends_with: bin(m, "cljn_str_ends_with"),
        str_replace: ternary(m, "cljn_str_replace"),
        str_upper: una(m, "cljn_str_upper"),
        str_lower: una(m, "cljn_str_lower"),
        str_trim: bin(m, "cljn_str_trim"),
        str_sub: ternary(m, "cljn_str_sub"),
        str_capitalize: una(m, "cljn_str_capitalize"),
        str_float_text: ternary(m, "cljn_str_format_float"),
        keyword: una(m, "cljn_keyword"),
        keyword2: bin(m, "cljn_keyword2"),
        fnp: una(m, "cljn_fnp"),
        sortedp: una(m, "cljn_sortedp"),
        setp: una(m, "cljn_setp"),
        satisfies: bin(m, "cljn_satisfies"),
        identical: bin(m, "cljn_identical"),
        bit_and: bin(m, "cljn_bit_and"),
        bits: ternary(m, "cljn_bits"),
        long_of: una(m, "cljn_long"),
        unchecked_long: una(m, "cljn_unchecked_long"),
        unchecked_int: una(m, "cljn_unchecked_int"),
        long_from_halves: bin(m, "cljn_long_from_halves"),
        bigint_parse: ternary(m, "cljn_bigint_parse"),
        integer_to_string: bin(m, "cljn_integer_to_string"),
        promoting_arith: ternary(m, "cljn_promoting_arith"),
        double_to_integer: bin(m, "cljn_double_to_integer"),
        math: ternary(m, "cljn_math"),
        hasheq: ternary(m, "cljn_hasheq"),
        process_control: ternary(m, "cljn_process_control"),
        multi_method: bin(m, "cljn_multi_method"),
        ratio_part: bin(m, "cljn_ratio_part"),
        sorted_empty_by: bin(m, "cljn_sorted_empty_by"),
        sorted_comparator: una(m, "cljn_sorted_comparator"),
        to_bigdec: una(m, "cljn_to_bigdec"),
        bigdec_integer: una(m, "cljn_bigdec_integer"),
        set_not_fn_hook: una(m, "cljn_set_not_fn_hook"),
        set_no_method_hook: una(m, "cljn_set_no_method_hook"),
        set_cast_hook: una(m, "cljn_set_cast_hook"),
        set_arity_hook: una(m, "cljn_set_arity_hook"),
        set_stack_overflow_hook: una(m, "cljn_set_stack_overflow_hook"),
        throw_stack_overflow: voidfn(m, "cljn_throw_stack_overflow", false),
        stack_limit_data: m
            .declare_data("cljn_stack_limit", Linkage::Import, true, false)
            .unwrap(),
        ref_new: bin(m, "cljn_ref_new"),
        ref_get: una(m, "cljn_ref_get"),
        ref_put: ternary(m, "cljn_ref_put"),
        ref_kind: una(m, "cljn_ref_kind"),
        ref_meta: una(m, "cljn_ref_meta"),
        ref_set_meta: bin(m, "cljn_ref_set_meta"),
        ref_watches: una(m, "cljn_ref_watches"),
        ref_set_watches: bin(m, "cljn_ref_set_watches"),
        uuid_parse: una(m, "cljn_uuid_parse"),
        sb_new: una(m, "cljn_sb_new"),
        sb_append: bin(m, "cljn_sb_append"),
        sb_to_string: una(m, "cljn_sb_to_string"),
        sb_length: una(m, "cljn_sb_length"),
        sb_delete: bin(m, "cljn_sb_delete"),
        sb_resize: bin(m, "cljn_sb_resize"),
        sb_capacity: una(m, "cljn_sb_capacity"),
        sbp: una(m, "cljn_sbp"),
        host_object_new: bin(m, "cljn_host_object_new"),
        host_object_class: una(m, "cljn_host_object_class"),
        host_object_slot: bin(m, "cljn_host_object_slot"),
        host_object_set: ternary(m, "cljn_host_object_set"),
        jvm: ternary(m, "cljn_jvm"),
        regex_compile: una(m, "cljn_regex_compile"),
        regex_find: ternary(m, "cljn_regex_find"),
        regex_matches: bin(m, "cljn_regex_matches"),
        regex_slice: ternary(m, "cljn_regex_slice"),
        regex_next: bin(m, "cljn_regex_next"),
        print_set_hook: una(m, "cljn_print_set_hook"),
        print_native: bin(m, "cljn_print_native"),
        gensym_next: {
            let mut s = m.make_signature();
            s.returns.push(AbiParam::new(types::I64));
            m.declare_function("cljn_gensym_next", Linkage::Import, &s)
                .unwrap()
        },
        random_uuid: {
            let mut s = m.make_signature();
            s.returns.push(AbiParam::new(types::I64));
            m.declare_function("cljn_random_uuid", Linkage::Import, &s)
                .unwrap()
        },
        symbol: una(m, "cljn_symbol"),
        symbol2: bin(m, "cljn_symbol2"),
        name: una(m, "cljn_name"),
        namespace: una(m, "cljn_namespace"),
        vec_empty: {
            let mut s = m.make_signature();
            s.returns.push(AbiParam::new(types::I64));
            m.declare_function("cljn_vec_empty", Linkage::Import, &s)
                .unwrap()
        },
        vec_of,
        set_alloc: una(m, "cljn_set_alloc"),
        set_push: bin_void(m, "cljn_set_push"),
        set_unique: bin(m, "cljn_set_unique"),
        map_unique: bin(m, "cljn_map_unique"),
        map_alloc: una(m, "cljn_map_alloc"),
        map_set: quaternary_void(m, "cljn_map_set"),
        p_get: bin(m, "cljn_get"),
        p_get_or: ternary(m, "cljn_get_or"),
        p_get_keyword: bin(m, "cljn_get_keyword"),
        p_get_keyword_or: ternary(m, "cljn_get_keyword_or"),
        p_nth: bin(m, "cljn_nth"),
        p_nth_or: ternary(m, "cljn_nth_or"),
        p_assoc: ternary(m, "cljn_assoc"),
        p_dissoc: bin(m, "cljn_map_dissoc"),
        p_contains: bin(m, "cljn_contains"),
        p_keys: una(m, "cljn_map_keys"),
        p_vals: una(m, "cljn_map_vals"),
        p_conj: bin(m, "cljn_conj"),
        sorted_map_empty: {
            let mut s = m.make_signature();
            s.returns.push(AbiParam::new(types::I64));
            m.declare_function("cljn_sorted_map_empty", Linkage::Import, &s)
                .unwrap()
        },
        sorted_set_empty: {
            let mut s = m.make_signature();
            s.returns.push(AbiParam::new(types::I64));
            m.declare_function("cljn_sorted_set_empty", Linkage::Import, &s)
                .unwrap()
        },
        sorted_assoc: ternary(m, "cljn_sorted_assoc"),
        compare: bin(m, "cljn_compare"),
        try_: ternary(m, "cljn_try"),
        throw_: una(m, "cljn_throw"),
        multi_register: bin_void(m, "cljn_multi_register"),
        multi_call: ternary(m, "cljn_multi_call"),
        slurp: una(m, "cljn_slurp"),
        spit: bin(m, "cljn_spit"),
        file_exists: una(m, "cljn_file_exists"),
        getenv: una(m, "cljn_getenv"),
        with_out_str: una(m, "cljn_with_out_str"),
        var_get: una(m, "cljn_var_get"),
        with_binding: ternary(m, "cljn_with_binding"),
        read_line: {
            let mut s = m.make_signature();
            s.returns.push(AbiParam::new(types::I64));
            m.declare_function("cljn_read_line", Linkage::Import, &s)
                .unwrap()
        },
        string_reader: una(m, "cljn_string_reader"),
        string_writer: {
            let mut s = m.make_signature();
            s.returns.push(AbiParam::new(types::I64));
            m.declare_function("cljn_string_writer", Linkage::Import, &s)
                .unwrap()
        },
        writer_to_string: una(m, "cljn_writer_to_string"),
        stream_closed: una(m, "cljn_stream_closed"),
        reader_p: una(m, "cljn_reader_p"),
        writer_p: una(m, "cljn_writer_p"),
        read_char_from: una(m, "cljn_read_char_from"),
        read_line_from: una(m, "cljn_read_line_from"),
        unread_char_to: bin(m, "cljn_unread_char_to"),
        write_to: bin(m, "cljn_write_to"),
        flush_writer: una(m, "cljn_flush_writer"),
        closeable_p: una(m, "cljn_closeable_p"),
        char_of: una(m, "cljn_char"),
        int_of: una(m, "cljn_int"),
        charp: una(m, "cljn_charp"),
        path_join: bin(m, "cljn_path_join"),
        file_name: una(m, "cljn_file_name"),
        parent: una(m, "cljn_parent"),
        bytes: una(m, "cljn_bytes"),
        bytes_to_string: una(m, "cljn_bytes_to_string"),
        bget: bin(m, "cljn_bget"),
        bset: ternary(m, "cljn_bset"),
        bytes_of_vec: una(m, "cljn_bytes_of_vec"),
        bytes_to_vec: una(m, "cljn_bytes_to_vec"),
        valid_utf8: una(m, "cljn_valid_utf8"),
        byte_input_stream: una(m, "cljn_byte_input_stream"),
        byte_output_stream: {
            let mut s = m.make_signature();
            s.returns.push(AbiParam::new(types::I64));
            m.declare_function("cljn_byte_output_stream", Linkage::Import, &s)
                .unwrap()
        },
        read_bytes: bin(m, "cljn_read_bytes"),
        write_bytes: bin(m, "cljn_write_bytes"),
        output_bytes: una(m, "cljn_output_bytes"),
        read_block: bin(m, "cljn_read_block"),
        byte_input_p: una(m, "cljn_byte_input_p"),
        byte_output_p: una(m, "cljn_byte_output_p"),
        seek_file: bin(m, "cljn_seek_file"),
        truncate_file: bin(m, "cljn_truncate_file"),
        position_file: una(m, "cljn_position_file"),
        file_reader_p: una(m, "cljn_file_reader_p"),
        file_writer_p: una(m, "cljn_file_writer_p"),
        create_symlink: bin(m, "cljn_create_symlink"),
        read_link: una(m, "cljn_read_link"),
        native_symlink_p: una(m, "cljn_native_symlink_p"),
        path_absolute: una(m, "cljn_path_absolute"),
        path_normalize: una(m, "cljn_path_normalize"),
        real_path: una(m, "cljn_real_path"),
        process_cwd: nullary(m, "cljn_process_cwd"),
        process_environment: nullary(m, "cljn_process_environment"),
        process_stop_handler: nullary(m, "cljn_process_stop_handler"),
        process_stop_requested: nullary(m, "cljn_process_stop_requested"),
        process_run: bin(m, "cljn_process_run"),
        process_info: nullary(m, "cljn_process_info"),
        slurp_bytes: una(m, "cljn_slurp_bytes"),
        spit_bytes: bin(m, "cljn_spit_bytes"),
        read_string: una(m, "cljn_read_string"),
        read_from: una(m, "cljn_read_from"),
        read_string_tagged: bin(m, "cljn_read_string_tagged"),
        read_from_tagged: bin(m, "cljn_read_from_tagged"),
        reader_eof: una(m, "cljn_reader_eof"),
        set_args: bin_void(m, "cljn_set_args"),
        writer_open: una(m, "cljn_writer"),
        reader_open: una(m, "cljn_reader"),
        close: una(m, "cljn_close"),
        mkdir: una(m, "cljn_mkdir"),
        mkdirs: una(m, "cljn_mkdirs"),
        list_dir: una(m, "cljn_list_dir"),
        delete_file: una(m, "cljn_delete_file"),
        rename: bin(m, "cljn_rename"),
        directoryp: una(m, "cljn_directoryp"),
        filep: una(m, "cljn_filep"),
        file_size: una(m, "cljn_file_size"),
        file_modified: una(m, "cljn_file_modified"),
        global_get: una(m, "cljn_global_get"),
        global_set: bin(m, "cljn_global_set"),
        div: bin(m, "cljn_div"),
        floatp: una(m, "cljn_floatp"),
        double_of: una(m, "cljn_double"),
        unchecked_byte: una(m, "cljn_unchecked_byte"),
        stringp: una(m, "cljn_stringp"),
        intp: una(m, "cljn_intp"),
        keywordp: una(m, "cljn_keywordp"),
        vec_meta: una(m, "cljn_vec_meta"),
        vec_with_meta: bin(m, "cljn_vec_with_meta"),
        vectorp: una(m, "cljn_vectorp"),
        bytesp: una(m, "cljn_bytesp"),
        str_split: bin(m, "cljn_str_split"),
        parse_http_request: una(m, "cljn_parse_http_request"),
        serialize_http_response: una(m, "cljn_serialize_http_response"),
        http_server_open: una(m, "cljn_http_server_open"),
        http_server_open_host: bin(m, "cljn_http_server_open_host"),
        http_server_port: una(m, "cljn_http_server_port"),
        http_server_accept: una(m, "cljn_http_server_accept"),
        http_server_respond: bin(m, "cljn_http_server_respond"),
        http_server_close: una(m, "cljn_http_server_close"),
        http_server_stop: una(m, "cljn_http_server_stop"),
        float_from_bits: una(m, "cljn_float_from_bits"),
        flush: {
            let mut s = m.make_signature();
            s.returns.push(AbiParam::new(types::I64));
            m.declare_function("cljn_flush", Linkage::Import, &s)
                .unwrap()
        },
        read_char: {
            let mut s = m.make_signature();
            s.returns.push(AbiParam::new(types::I64));
            m.declare_function("cljn_read_char", Linkage::Import, &s)
                .unwrap()
        },
        transient: una(m, "cljn_transient"),
        persistent_bang: una(m, "cljn_persistent_bang"),
        conj_bang: bin(m, "cljn_conj_bang"),
        assoc_bang: ternary(m, "cljn_assoc_bang"),
        dissoc_bang: bin(m, "cljn_dissoc_bang"),
        make_record: bin(m, "cljn_make_record"),
        type_key: una(m, "cljn_type_key"),
        class_code: una(m, "cljn_class_code"),
        zerop: una(m, "cljn_zerop"),
        seq: una(m, "cljn_seq"),
        lazy_seq: una(m, "cljn_lazy_seq"),
        lazy_filter: bin(m, "cljn_lazy_filter"),
        class_isa: bin(m, "cljn_class_isa"),
        map_entry: bin(m, "cljn_map_entry"),
        reader_class: bin(m, "cljn_reader_class"),
        register_method: ternary_void(m, "cljn_register_method"),
        lookup_protocol: bin(m, "cljn_lookup_protocol"),
        no_method: bin_void(m, "cljn_no_method"),
    }
}
