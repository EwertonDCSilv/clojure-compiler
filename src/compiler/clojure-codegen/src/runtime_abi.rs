//! Cranelift import declarations for the C runtime ABI: one [`Runtime`]
//! field per `cljn_*` entry point, declared once per compiled object by
//! [`declare_runtime`]. The signatures come from `runtime/abi.tsv`
//! ([`table`], #1209), the table that also generates the C prototypes of
//! `runtime/01_abi.c`, so the two sides cannot disagree.

mod ir_table;
mod table;

use cranelift_codegen::ir::types;
use cranelift_module::{DataId, FuncId};
use cranelift_object::ObjectModule;
pub(crate) use ir_table::AbiRuntimeTable;
use table::Imports;
pub(crate) use table::{gc_effect, GcEffect};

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
    pub(crate) gc_stack_data: DataId, // Value gc_stack[]
    pub(crate) gc_sp_data: DataId,    // int64_t gc_sp
    /// ABI: `cljn_alloc_state` (runtime/00_types.c), read and written by the
    /// inline allocation of `crate::inline_alloc` (#1172).
    pub(crate) alloc_state_data: DataId,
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
    // ABI: runtime/110_multimethods.c `cljn_multi_dispatch_fn` (#1347).
    pub(crate) multi_dispatch_fn: FuncId, // (mid)->fn|nil
    // ABI: runtime/110_multimethods.c `cljn_multi_record` (#1347).
    pub(crate) multi_record: FuncId, // (mid,f)->nil
    // ABI: runtime/110_multimethods.c `cljn_multi_id` (#1347).
    pub(crate) multi_id: FuncId, // (f)->mid|nil
    // ABI: runtime/110_multimethods.c `cljn_set_multi_isa_hook` (#1272).
    pub(crate) set_multi_isa_hook: FuncId, // (f)->nil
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
    /// `cljn_subvec(v, start, end)`: a copy of a checked range of a persistent vector (#1478).
    pub(crate) subvec: FuncId, // (vec,fixnum,fixnum)->vec
    pub(crate) set_alloc: FuncId, // (n)->set
    pub(crate) set_push: FuncId,  // (set,x)->void, no membership check
    pub(crate) map_alloc: FuncId, // (n)->map
    pub(crate) map_init: FuncId,  // (map,i,k,v)->void, the map young
    // ABI: runtime/41_hash_sets.c `cljn_set_unique`, 42_hash_maps.c `cljn_map_unique`
    // (#1082, #1112): (coll, raw UNIQUE_* flags)->coll, which may be a new hash
    // collection; throws on a literal repeat.
    pub(crate) set_unique: FuncId,
    pub(crate) map_unique: FuncId,
    pub(crate) p_get: FuncId,                  // (coll,key)->v
    pub(crate) p_get_or: FuncId,               // (coll,key,nf)->v (get aridade 3)
    pub(crate) p_nth: FuncId,                  // (coll,i)->v   (nth aridade 2)
    pub(crate) p_nth_or: FuncId,               // (coll,i,nf)->v (nth aridade 3)
    pub(crate) p_assoc: FuncId,                // (coll,k,v)->coll
    pub(crate) p_dissoc: FuncId,               // (map,k)->map
    pub(crate) p_contains: FuncId,             // (coll,key)->bool
    pub(crate) p_keys: FuncId,                 // (map)->list
    pub(crate) p_vals: FuncId,                 // (map)->list
    pub(crate) p_conj: FuncId,                 // (coll,x)->coll
    pub(crate) sorted_map_empty: FuncId,       // ()->sorted-map
    pub(crate) sorted_set_empty: FuncId,       // ()->sorted-set
    pub(crate) sorted_assoc: FuncId,           // (smap,k,v)->smap
    pub(crate) compare: FuncId,                // (a,b)->fixnum(-1/0/1)
    pub(crate) try_: FuncId,                   // (body_fn,catch_fn|nil,finally_fn|nil)->v
    pub(crate) throw_: FuncId,                 // (v)->! (longjmp)
    pub(crate) multi_register: FuncId,         // (mid,dispatch_fn)->void
    pub(crate) multi_call: FuncId,             // (mid,argc,argv)->v
    pub(crate) slurp: FuncId,                  // (path)->string
    pub(crate) spit: FuncId,                   // (path,content)->nil
    pub(crate) file_exists: FuncId,            // (path)->bool
    pub(crate) getenv: FuncId,                 // (name)->string|nil
    pub(crate) with_out_str: FuncId,           // (thunk)->string
    pub(crate) var_get: FuncId,                // (id) -> dynamic Var value.
    pub(crate) with_binding: FuncId,           // (id, value, thunk) -> body result.
    pub(crate) read_line: FuncId,              // () -> string|nil from *in*.
    pub(crate) string_reader: FuncId,          // (string) -> reader.
    pub(crate) string_writer: FuncId,          // () -> writer.
    pub(crate) writer_to_string: FuncId,       // (writer) -> string.
    pub(crate) stream_closed: FuncId,          // (x) -> nil|bool.
    pub(crate) reader_p: FuncId,               // (x) -> bool.
    pub(crate) writer_p: FuncId,               // (x) -> bool.
    pub(crate) read_char_from: FuncId,         // (reader) -> char|nil.
    pub(crate) read_line_from: FuncId,         // (reader) -> string|nil.
    pub(crate) unread_char_to: FuncId,         // (reader,char) -> nil.
    pub(crate) write_to: FuncId,               // (writer,string) -> nil.
    pub(crate) flush_writer: FuncId,           // (writer) -> nil.
    pub(crate) closeable_p: FuncId,            // (x) -> bool.
    pub(crate) char_of: FuncId,                // (int|char)->char
    pub(crate) int_of: FuncId,                 // (x)->int fixnum (cljn_int, 81_long_bits.c)
    pub(crate) charp: FuncId,                  // (x)->bool
    pub(crate) read_char: FuncId,              // ()->char|nil
    pub(crate) path_join: FuncId,              // (a,b)->string
    pub(crate) file_name: FuncId,              // (p)->string
    pub(crate) parent: FuncId,                 // (p)->string|nil
    pub(crate) bytes: FuncId,                  // (string)->bytes
    pub(crate) bytes_to_string: FuncId,        // (bytes)->string
    pub(crate) bget: FuncId,                   // (bytes,i)->fixnum
    pub(crate) bset: FuncId,                   // (bytes,i,octet)->nil; ABI: cljn_bset (#452)
    pub(crate) bytes_of_vec: FuncId,           // (vec)->bytes
    pub(crate) bytes_to_vec: FuncId,           // (bytes)->vec
    pub(crate) valid_utf8: FuncId,             // (bytes)->bool
    pub(crate) byte_input_stream: FuncId,      // (bytes)->reader
    pub(crate) byte_output_stream: FuncId,     // ()->writer
    pub(crate) read_bytes: FuncId,             // (reader,n)->bytes
    pub(crate) write_bytes: FuncId,            // (writer,bytes)->nil
    pub(crate) output_bytes: FuncId,           // (writer)->bytes
    pub(crate) read_block: FuncId,             // (reader,n)->string|bytes
    pub(crate) byte_input_p: FuncId,           // (x)->bool
    pub(crate) byte_output_p: FuncId,          // (x)->bool
    pub(crate) seek_file: FuncId,              // (reader,n)->nil
    pub(crate) truncate_file: FuncId,          // (writer,n)->nil
    pub(crate) position_file: FuncId,          // (reader)->fixnum
    pub(crate) file_reader_p: FuncId,          // (x)->bool
    pub(crate) file_writer_p: FuncId,          // (x)->bool
    pub(crate) create_symlink: FuncId,         // (target,link)->nil
    pub(crate) read_link: FuncId,              // (path)->string
    pub(crate) native_symlink_p: FuncId,       // (x)->bool
    pub(crate) path_absolute: FuncId,          // (path)->bool
    pub(crate) path_normalize: FuncId,         // (path)->string
    pub(crate) real_path: FuncId,              // (path)->string
    pub(crate) process_cwd: FuncId,            // ()->string
    pub(crate) process_environment: FuncId,    // ()->map
    pub(crate) process_stop_handler: FuncId,   // ()->nil
    pub(crate) process_stop_requested: FuncId, // ()->bool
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
    /// `cljn_div_double`: `/` with a statically double operand, IEEE 754 for
    /// a zero divisor (#1473).
    pub(crate) div_double: FuncId, // (a,b)->float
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
    /// `cljn_number_double_bits`: the double bits of a number, the slow
    /// path of an unboxed double operand (#1488).
    pub(crate) number_double_bits: FuncId, // (v,op code)->raw bits
    pub(crate) transient: FuncId,   // (coll)->transient
    pub(crate) persistent_bang: FuncId, // (t)->coll
    pub(crate) conj_bang: FuncId,   // (t,x)->t
    pub(crate) assoc_bang: FuncId,  // (t,k,v)->t
    pub(crate) dissoc_bang: FuncId, // (t,k)->t
    /// `cljn_record_alloc`: a record with nil fields (ADR-0036).
    pub(crate) record_alloc: FuncId, // (type_name,keys)->record
    /// `cljn_record_set_field`: fill a field of a fresh record.
    pub(crate) record_set_field: FuncId, // (record,raw i,v)->void
    // Protocol and capability dispatch.
    pub(crate) type_key: FuncId, // (v)->key
    /// `cljn_protocol_key`: the type key, or the `java.lang.Class` key of a
    /// class value symbol, for protocol dispatch (#1349).
    pub(crate) protocol_key: FuncId,
    pub(crate) class_code: FuncId, // (v)->key|concrete class code (#417)
    /// Numeric zero predicate (cljn_zerop, runtime/29_bigdec.c).
    pub(crate) zerop: FuncId,
    /// Sequence conversion (cljn_seq, runtime/80_core_operations.c).
    pub(crate) seq: FuncId,
    /// Lazy sequence constructor (cljn_lazy_seq, runtime/98_host_objects.c).
    pub(crate) lazy_seq: FuncId,
    /// Lazy filter cursor (cljn_lazy_filter, runtime/99_lazy_filter.c).
    pub(crate) lazy_filter: FuncId,
    /// Pending fixnum range (cljn_lazy_range, runtime/99_lazy_filter.c, #1515).
    pub(crate) lazy_range: FuncId, // (start,end,step)->lazy seq or nil
    pub(crate) class_isa: FuncId, // (child,ancestor)->bool (#417)
    pub(crate) map_entry: FuncId, // ABI: 50_sorted_collections.c `cljn_map_entry` (#1116)
    // ABI: runtime/85_writers.c `cljn_reader_class` (#1085).
    pub(crate) reader_class: FuncId, // (reader,class symbol)->reader
    // ABI: runtime/60_records_and_dispatch.c `cljn_capability` (#1366).
    pub(crate) capability: FuncId, // (value,capability id)->impl|NIL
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
/// Every entry of `runtime/abi.tsv` is declared, in table order, with the
/// signature its C types give: the `cljn_*` functions and the
/// `gc_stack`/`gc_sp`/constant-cache/stack-limit data symbols that generated
/// code reads directly.
///
/// ABI: the C compiler checks each runtime definition against the prototype
/// generated from the same table (`runtime/01_abi.c`).
///
/// # Panics
///
/// When a field names a symbol the table does not list.
pub(crate) fn declare_runtime(m: &mut ObjectModule, ptr: types::Type) -> Runtime {
    let abi = Imports::declare(m, ptr);
    let f = |symbol: &str| abi.function(symbol);
    Runtime {
        add: f("cljn_add"),
        sub: f("cljn_sub"),
        mul: f("cljn_mul"),
        quot: f("cljn_quot"),
        mod_: f("cljn_mod"),
        lt: f("cljn_lt"),
        le: f("cljn_le"),
        gt: f("cljn_gt"),
        ge: f("cljn_ge"),
        max2: f("cljn_max2"),
        min2: f("cljn_min2"),
        eq: f("cljn_eq"),
        cons: f("cljn_cons"),
        str_concat: f("cljn_str_concat"),
        str_concat3: f("cljn_str_concat3"),
        inc: f("cljn_inc"),
        unchecked_inc: f("cljn_unchecked_inc"),
        dec: f("cljn_dec"),
        not_: f("cljn_not"),
        nilp: f("cljn_nilp"),
        emptyp: f("cljn_emptyp"),
        first: f("cljn_first"),
        rest: f("cljn_rest"),
        count: f("cljn_count"),
        to_str: f("cljn_to_str"),
        empty: f("cljn_empty"),
        str_from: f("cljn_str_from"),
        truthy: f("cljn_truthy"),
        print: f("cljn_print"),
        pr: f("cljn_pr"),
        print_space: f("cljn_print_space"),
        print_newline: f("cljn_print_newline"),
        out_check: f("cljn_out_check"),
        out_newline: f("cljn_out_newline"),
        gc_enter: f("cljn_gc_enter"),
        gc_stack_data: abi.data("gc_stack"),
        const_cache_data: abi.data("cljn_const_cache"),
        const_register: f("cljn_const_register"),
        gc_sp_data: abi.data("gc_sp"),
        alloc_state_data: abi.data("cljn_alloc_state"),
        make_fn: f("cljn_make_fn"),
        set_free: f("cljn_fn_set_free"),
        fn_free: f("cljn_fn_free"),
        fn_code: f("cljn_fn_code"),
        as_fn: f("cljn_as_fn"),
        throw_arity: f("cljn_throw_arity"),
        collect_rest: f("cljn_collect_rest"),
        spread_args: f("cljn_spread_args"),
        kw: f("cljn_kw"),
        sym: f("cljn_sym"),
        symbolp: f("cljn_symbolp"),
        seqp: f("cljn_seqp"),
        str_index_of: f("cljn_str_index_of"),
        str_starts_with: f("cljn_str_starts_with"),
        str_ends_with: f("cljn_str_ends_with"),
        str_replace: f("cljn_str_replace"),
        str_upper: f("cljn_str_upper"),
        str_lower: f("cljn_str_lower"),
        str_trim: f("cljn_str_trim"),
        str_sub: f("cljn_str_sub"),
        str_capitalize: f("cljn_str_capitalize"),
        str_float_text: f("cljn_str_format_float"),
        keyword: f("cljn_keyword"),
        keyword2: f("cljn_keyword2"),
        fnp: f("cljn_fnp"),
        sortedp: f("cljn_sortedp"),
        setp: f("cljn_setp"),
        satisfies: f("cljn_satisfies"),
        identical: f("cljn_identical"),
        bit_and: f("cljn_bit_and"),
        bits: f("cljn_bits"),
        long_of: f("cljn_long"),
        unchecked_long: f("cljn_unchecked_long"),
        unchecked_int: f("cljn_unchecked_int"),
        long_from_halves: f("cljn_long_from_halves"),
        bigint_parse: f("cljn_bigint_parse"),
        integer_to_string: f("cljn_integer_to_string"),
        promoting_arith: f("cljn_promoting_arith"),
        double_to_integer: f("cljn_double_to_integer"),
        math: f("cljn_math"),
        hasheq: f("cljn_hasheq"),
        process_control: f("cljn_process_control"),
        multi_method: f("cljn_multi_method"),
        multi_dispatch_fn: f("cljn_multi_dispatch_fn"),
        multi_record: f("cljn_multi_record"),
        multi_id: f("cljn_multi_id"),
        set_multi_isa_hook: f("cljn_set_multi_isa_hook"),
        ratio_part: f("cljn_ratio_part"),
        sorted_empty_by: f("cljn_sorted_empty_by"),
        sorted_comparator: f("cljn_sorted_comparator"),
        to_bigdec: f("cljn_to_bigdec"),
        bigdec_integer: f("cljn_bigdec_integer"),
        set_not_fn_hook: f("cljn_set_not_fn_hook"),
        set_no_method_hook: f("cljn_set_no_method_hook"),
        set_cast_hook: f("cljn_set_cast_hook"),
        set_arity_hook: f("cljn_set_arity_hook"),
        set_stack_overflow_hook: f("cljn_set_stack_overflow_hook"),
        throw_stack_overflow: f("cljn_throw_stack_overflow"),
        stack_limit_data: abi.data("cljn_stack_limit"),
        ref_new: f("cljn_ref_new"),
        ref_get: f("cljn_ref_get"),
        ref_put: f("cljn_ref_put"),
        ref_kind: f("cljn_ref_kind"),
        ref_meta: f("cljn_ref_meta"),
        ref_set_meta: f("cljn_ref_set_meta"),
        ref_watches: f("cljn_ref_watches"),
        ref_set_watches: f("cljn_ref_set_watches"),
        uuid_parse: f("cljn_uuid_parse"),
        sb_new: f("cljn_sb_new"),
        sb_append: f("cljn_sb_append"),
        sb_to_string: f("cljn_sb_to_string"),
        sb_length: f("cljn_sb_length"),
        sb_delete: f("cljn_sb_delete"),
        sb_resize: f("cljn_sb_resize"),
        sb_capacity: f("cljn_sb_capacity"),
        sbp: f("cljn_sbp"),
        host_object_new: f("cljn_host_object_new"),
        host_object_class: f("cljn_host_object_class"),
        host_object_slot: f("cljn_host_object_slot"),
        host_object_set: f("cljn_host_object_set"),
        jvm: f("cljn_jvm"),
        regex_compile: f("cljn_regex_compile"),
        regex_find: f("cljn_regex_find"),
        regex_matches: f("cljn_regex_matches"),
        regex_slice: f("cljn_regex_slice"),
        regex_next: f("cljn_regex_next"),
        print_set_hook: f("cljn_print_set_hook"),
        print_native: f("cljn_print_native"),
        gensym_next: f("cljn_gensym_next"),
        random_uuid: f("cljn_random_uuid"),
        symbol: f("cljn_symbol"),
        symbol2: f("cljn_symbol2"),
        name: f("cljn_name"),
        namespace: f("cljn_namespace"),
        vec_empty: f("cljn_vec_empty"),
        vec_of: f("cljn_vec_of"),
        set_alloc: f("cljn_set_alloc"),
        set_push: f("cljn_set_push"),
        set_unique: f("cljn_set_unique"),
        map_unique: f("cljn_map_unique"),
        map_alloc: f("cljn_map_alloc"),
        map_init: f("cljn_map_init"),
        p_get: f("cljn_get"),
        p_get_or: f("cljn_get_or"),
        p_get_keyword: f("cljn_get_keyword"),
        p_get_keyword_or: f("cljn_get_keyword_or"),
        p_nth: f("cljn_nth"),
        p_nth_or: f("cljn_nth_or"),
        p_assoc: f("cljn_assoc"),
        p_dissoc: f("cljn_map_dissoc"),
        p_contains: f("cljn_contains"),
        p_keys: f("cljn_map_keys"),
        p_vals: f("cljn_map_vals"),
        p_conj: f("cljn_conj"),
        sorted_map_empty: f("cljn_sorted_map_empty"),
        sorted_set_empty: f("cljn_sorted_set_empty"),
        sorted_assoc: f("cljn_sorted_assoc"),
        compare: f("cljn_compare"),
        try_: f("cljn_try"),
        throw_: f("cljn_throw"),
        multi_register: f("cljn_multi_register"),
        multi_call: f("cljn_multi_call"),
        slurp: f("cljn_slurp"),
        spit: f("cljn_spit"),
        file_exists: f("cljn_file_exists"),
        getenv: f("cljn_getenv"),
        with_out_str: f("cljn_with_out_str"),
        var_get: f("cljn_var_get"),
        with_binding: f("cljn_with_binding"),
        read_line: f("cljn_read_line"),
        string_reader: f("cljn_string_reader"),
        string_writer: f("cljn_string_writer"),
        writer_to_string: f("cljn_writer_to_string"),
        stream_closed: f("cljn_stream_closed"),
        reader_p: f("cljn_reader_p"),
        writer_p: f("cljn_writer_p"),
        read_char_from: f("cljn_read_char_from"),
        read_line_from: f("cljn_read_line_from"),
        unread_char_to: f("cljn_unread_char_to"),
        write_to: f("cljn_write_to"),
        flush_writer: f("cljn_flush_writer"),
        closeable_p: f("cljn_closeable_p"),
        char_of: f("cljn_char"),
        int_of: f("cljn_int"),
        charp: f("cljn_charp"),
        path_join: f("cljn_path_join"),
        file_name: f("cljn_file_name"),
        parent: f("cljn_parent"),
        bytes: f("cljn_bytes"),
        bytes_to_string: f("cljn_bytes_to_string"),
        bget: f("cljn_bget"),
        bset: f("cljn_bset"),
        bytes_of_vec: f("cljn_bytes_of_vec"),
        bytes_to_vec: f("cljn_bytes_to_vec"),
        valid_utf8: f("cljn_valid_utf8"),
        byte_input_stream: f("cljn_byte_input_stream"),
        byte_output_stream: f("cljn_byte_output_stream"),
        read_bytes: f("cljn_read_bytes"),
        write_bytes: f("cljn_write_bytes"),
        output_bytes: f("cljn_output_bytes"),
        read_block: f("cljn_read_block"),
        byte_input_p: f("cljn_byte_input_p"),
        byte_output_p: f("cljn_byte_output_p"),
        seek_file: f("cljn_seek_file"),
        truncate_file: f("cljn_truncate_file"),
        position_file: f("cljn_position_file"),
        file_reader_p: f("cljn_file_reader_p"),
        file_writer_p: f("cljn_file_writer_p"),
        create_symlink: f("cljn_create_symlink"),
        read_link: f("cljn_read_link"),
        native_symlink_p: f("cljn_native_symlink_p"),
        path_absolute: f("cljn_path_absolute"),
        path_normalize: f("cljn_path_normalize"),
        real_path: f("cljn_real_path"),
        process_cwd: f("cljn_process_cwd"),
        process_environment: f("cljn_process_environment"),
        process_stop_handler: f("cljn_process_stop_handler"),
        process_stop_requested: f("cljn_process_stop_requested"),
        process_run: f("cljn_process_run"),
        process_info: f("cljn_process_info"),
        slurp_bytes: f("cljn_slurp_bytes"),
        spit_bytes: f("cljn_spit_bytes"),
        read_string: f("cljn_read_string"),
        read_from: f("cljn_read_from"),
        read_string_tagged: f("cljn_read_string_tagged"),
        read_from_tagged: f("cljn_read_from_tagged"),
        reader_eof: f("cljn_reader_eof"),
        set_args: f("cljn_set_args"),
        writer_open: f("cljn_writer"),
        reader_open: f("cljn_reader"),
        close: f("cljn_close"),
        mkdir: f("cljn_mkdir"),
        mkdirs: f("cljn_mkdirs"),
        list_dir: f("cljn_list_dir"),
        delete_file: f("cljn_delete_file"),
        rename: f("cljn_rename"),
        directoryp: f("cljn_directoryp"),
        filep: f("cljn_filep"),
        file_size: f("cljn_file_size"),
        file_modified: f("cljn_file_modified"),
        global_get: f("cljn_global_get"),
        global_set: f("cljn_global_set"),
        div: f("cljn_div"),
        div_double: f("cljn_div_double"),
        floatp: f("cljn_floatp"),
        double_of: f("cljn_double"),
        unchecked_byte: f("cljn_unchecked_byte"),
        stringp: f("cljn_stringp"),
        intp: f("cljn_intp"),
        keywordp: f("cljn_keywordp"),
        vec_meta: f("cljn_vec_meta"),
        vec_with_meta: f("cljn_vec_with_meta"),
        vectorp: f("cljn_vectorp"),
        subvec: f("cljn_subvec"),
        bytesp: f("cljn_bytesp"),
        str_split: f("cljn_str_split"),
        parse_http_request: f("cljn_parse_http_request"),
        serialize_http_response: f("cljn_serialize_http_response"),
        http_server_open: f("cljn_http_server_open"),
        http_server_open_host: f("cljn_http_server_open_host"),
        http_server_port: f("cljn_http_server_port"),
        http_server_accept: f("cljn_http_server_accept"),
        http_server_respond: f("cljn_http_server_respond"),
        http_server_close: f("cljn_http_server_close"),
        http_server_stop: f("cljn_http_server_stop"),
        float_from_bits: f("cljn_float_from_bits"),
        number_double_bits: f("cljn_number_double_bits"),
        flush: f("cljn_flush"),
        read_char: f("cljn_read_char"),
        transient: f("cljn_transient"),
        persistent_bang: f("cljn_persistent_bang"),
        conj_bang: f("cljn_conj_bang"),
        assoc_bang: f("cljn_assoc_bang"),
        dissoc_bang: f("cljn_dissoc_bang"),
        record_alloc: f("cljn_record_alloc"),
        record_set_field: f("cljn_record_set_field"),
        type_key: f("cljn_type_key"),
        protocol_key: f("cljn_protocol_key"),
        class_code: f("cljn_class_code"),
        zerop: f("cljn_zerop"),
        seq: f("cljn_seq"),
        lazy_seq: f("cljn_lazy_seq"),
        lazy_filter: f("cljn_lazy_filter"),
        lazy_range: f("cljn_lazy_range"),
        class_isa: f("cljn_class_isa"),
        map_entry: f("cljn_map_entry"),
        reader_class: f("cljn_reader_class"),
        capability: f("cljn_capability"),
        register_method: f("cljn_register_method"),
        lookup_protocol: f("cljn_lookup_protocol"),
        no_method: f("cljn_no_method"),
    }
}

impl Runtime {
    /// Whether runtime function `id` never calls generated code that could
    /// call its caller again (#1117).
    ///
    /// The arithmetic and comparison operations compute on numbers in C; on
    /// a non-number, like the arity and stack-overflow throws, they call a
    /// compiled-core hook only to build the exception they throw. The frame
    /// entry `cljn_gc_enter` only clears slots or exits, and
    /// `cljn_float_from_bits`, the slow path of a boxed double (#1181), only
    /// allocates.
    pub(crate) fn cannot_recurse(&self, id: FuncId) -> bool {
        [
            self.add,
            self.sub,
            self.mul,
            self.div,
            self.float_from_bits,
            self.quot,
            self.mod_,
            self.inc,
            self.dec,
            self.lt,
            self.le,
            self.gt,
            self.ge,
            self.promoting_arith,
            self.throw_arity,
            self.throw_stack_overflow,
            self.gc_enter,
        ]
        .contains(&id)
    }
}

#[cfg(test)]
#[path = "../tests/unit/runtime_abi/mod.rs"]
mod tests;
