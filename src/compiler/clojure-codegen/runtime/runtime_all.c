/*
 * Ordered native runtime amalgamation.
 *
 * ABI: include order must match RUNTIME_MODULES in clojure-codegen/src/lib.rs.
 * Fragments depend on prior internal declarations and are not compiled as
 * independent translation units.
 */
#include "00_types.c"
#include "10_gc.c"
#include "20_values_and_functions.c"
#include "25_bigint.c"
#include "26_bigint_division.c"
#include "27_bigint_conversion.c"
#include "28_ratio.c"
#include "29_bigdec.c"
#include "30_vector.c"
#include "40_hash_collections.c"
#include "50_sorted_collections.c"
#include "60_records_and_dispatch.c"
#include "70_transients.c"
#include "80_core_operations.c"
#include "85_writers.c"
#include "90_print.c"
#include "95_strings.c"
#include "97_string_builder.c"
#include "98_host_objects.c"
#include "99_regex_syntax.c"
#include "99_regex_parse.c"
#include "99_regex_program.c"
#include "99_regex_match.c"
#include "100_exceptions.c"
#include "105_class_hierarchy.c"
#include "110_multimethods.c"
#include "120_test_introspection.c"
#include "130_io.c"
#include "140_reader.c"
#include "150_http.c"
#include "155_http_connections.c"
#include "160_server.c"
