/*
 * libFuzzer entry point for the runtime EDN reader behind read-string (#89).
 *
 * Feeds arbitrary bytes, including invalid UTF-8, to cljn_read_string inside an
 * exception handler, so a {:kind :invalid-input} throw unwinds normally and the
 * handler restores the shadow stack and the no-GC depth. The runtime is included
 * as one translation unit for access to the internal handler stack. Build and run
 * with `scripts/fuzz-runtime-reader.sh` under ASan and UBSan; the deterministic
 * cases live in `tests/c/runtime_unit.c`.
 */
#include "../../runtime.c"

int LLVMFuzzerTestOneInput(const uint8_t *data, size_t size) {
    Handler h;
    h.prev = handler_top;
    h.saved_sp = gc_sp;
    h.saved_gc_disabled = gc_disabled;
    if (setjmp(h.env) == 0) {
        handler_top = &h;
        Value s = cljn_str_from((const char *)data, (long)size);
        volatile Value form = cljn_read_string(s);
        (void)form;
        handler_top = h.prev;
    } else {
        handler_top = h.prev;
        gc_sp = h.saved_sp;
        gc_disabled = h.saved_gc_disabled;
    }
    return 0;
}
