#include <stdint.h>
#include <stdio.h>
#ifdef __GLIBC__
#include <malloc.h>
#endif

/*
 * Unidade de tradução única: permite testar invariantes internos estáticos sem
 * expô-los na ABI de produção.
 */
#include "../../runtime.c"

#define CHECK(condition)                                                        \
    do {                                                                        \
        if (!(condition)) {                                                     \
            fprintf(stderr, "CHECK falhou em %s:%d: %s\n", __FILE__, __LINE__, \
                    #condition);                                                \
            return 1;                                                           \
        }                                                                       \
    } while (0)

static int test_tagged_values_and_truthiness(void) {
    Value minimum = MK_FIX(FIXNUM_MIN);
    Value maximum = MK_FIX(FIXNUM_MAX);

    CHECK(IS_FIX(minimum));
    CHECK(IS_FIX(maximum));
    CHECK(FIX(minimum) == FIXNUM_MIN);
    CHECK(FIX(maximum) == FIXNUM_MAX);
    CHECK(FIX(MK_FIX(-42)) == -42);
    CHECK(cljn_truthy(NIL) == 0);
    CHECK(cljn_truthy(FALSEV) == 0);
    CHECK(cljn_truthy(TRUEV) == 1);
    CHECK(cljn_truthy(MK_FIX(0)) == 1);
    CHECK(cljn_not(NIL) == TRUEV);
    CHECK(cljn_nilp(NIL) == TRUEV);
    CHECK(cljn_nilp(FALSEV) == FALSEV);
    return 0;
}

static int test_shadow_stack_frames(void) {
    int64_t before = gc_sp;
    Value base = cljn_gc_enter(3);

    CHECK((int64_t)base == before);
    CHECK(gc_sp == before + 3);
    CHECK(gc_stack[base] == NIL);
    CHECK(gc_stack[base + 1] == NIL);
    CHECK(gc_stack[base + 2] == NIL);

    cljn_gc_set(base + 1, MK_FIX(42));
    CHECK(gc_stack[base + 1] == MK_FIX(42));
    cljn_gc_push(TRUEV);
    CHECK(gc_sp == before + 4);
    CHECK(gc_stack[gc_sp - 1] == TRUEV);
    cljn_gc_popn(1);
    CHECK(gc_sp == before + 3);
    cljn_gc_leave(base);
    CHECK(gc_sp == before);
    return 0;
}

static int test_allocator_reuses_swept_small_objects(void) {
    cljn_gc_force();
    long baseline = cljn_gc_live_objects();

    Value base = cljn_gc_enter(1);
    Value first = cljn_str_from("first", 5);
    cljn_gc_set(base, first);
    CHECK(cljn_gc_live_objects() == baseline + 1);
    cljn_gc_leave(base);
    cljn_gc_force();
    CHECK(cljn_gc_live_objects() == baseline);

    base = cljn_gc_enter(1);
    Value second = cljn_str_from("other", 5);
    cljn_gc_set(base, second);
    CHECK((void *)first == (void *)second);
    cljn_gc_leave(base);
    cljn_gc_force();
    CHECK(cljn_gc_live_objects() == baseline);
    return 0;
}

/* Build a rooted {:status s :headers h :body b} response in frame slot `slot`. */
static Value http_test_response(Value frame, int64_t slot, int64_t status, Value headers, Value body) {
    gc_disabled++; /* `headers`, `body` and the keys are unrooted until stored. */
    Value m = cljn_map_alloc(3);
    cljn_gc_set(frame + (Value)slot, m);
    cljn_map_set(m, 0, cljn_kw("status", 6), MK_FIX(status));
    cljn_map_set(m, 1, cljn_kw("headers", 7), headers);
    cljn_map_set(m, 2, cljn_kw("body", 4), body);
    gc_disabled--;
    return m;
}

/* Render `resp` and compare it with `expected`; the size is exact (#476). */
static int http_test_render(Value resp, const char *expected, size_t expected_len) {
    HttpResp r;
    http_resp_read(resp, &r);
    size_t size = http_resp_size(&r);
    SB b;
    sb_init(&b);
    http_resp_write(&r, &b);
    CHECK(size == expected_len);
    CHECK(b.len == expected_len);
    CHECK(memcmp(b.p, expected, expected_len) == 0);
    free(b.p);
    return 0;
}

static int test_http_response_render_has_exact_size(void) {
    Value frame = cljn_gc_enter(4);
    gc_disabled++; /* Unrooted values below live in a no-GC region. */
    Value headers = cljn_map_alloc(2);
    cljn_gc_set(frame, headers);
    cljn_map_set(headers, 0, cljn_kw("x-b", 3), cljn_str_from("2", 1));
    cljn_map_set(headers, 1, cljn_kw("x-a", 3), cljn_str_from("1", 1));
    Value ok = http_test_response(frame, 1, 200, headers, cljn_str_from("xyz", 3));
    Value bytes = bytes_alloc(2);
    static const char ok_text[] = "HTTP/1.1 200 OK\r\nx-a: 1\r\nx-b: 2\r\n"
                                  "content-length: 3\r\nconnection: close\r\n\r\nxyz";
    CHECK(http_test_render(ok, ok_text, sizeof ok_text - 1) == 0);
    Value unknown = http_test_response(frame, 2, 599, NIL, NIL);
    static const char unknown_text[] = "HTTP/1.1 599 \r\ncontent-length: 0\r\nconnection: close\r\n\r\n";
    CHECK(http_test_render(unknown, unknown_text, sizeof unknown_text - 1) == 0);
    ((Bytes *)bytes)->data[0] = 'h';
    ((Bytes *)bytes)->data[1] = 'i';
    Value raw = http_test_response(frame, 3, 404, NIL, bytes);
    static const char raw_text[] = "HTTP/1.1 404 Not Found\r\ncontent-length: 2\r\n"
                                   "connection: close\r\n\r\nhi";
    CHECK(http_test_render(raw, raw_text, sizeof raw_text - 1) == 0);
    gc_disabled--;
    cljn_gc_leave(frame);
    return 0;
}

/* Serializing allocates only the result string, no lookup keywords (#476). */
static int test_http_serialize_allocates_only_its_result(void) {
    Value frame = cljn_gc_enter(1);
    Value resp = http_test_response(frame, 0, 204, NIL, NIL);
    cljn_gc_force();
    long baseline = cljn_gc_live_objects();
    Value text = cljn_serialize_http_response(resp);
    CHECK(obj_type(text) == T_STR);
    CHECK(cljn_gc_live_objects() == baseline + 1);
    cljn_gc_leave(frame);
    return 0;
}

/* SB appends whole blocks and reserves capacity once (#475). */
static int test_string_buffer_appends_blocks(void) {
    static char block[3000];
    memset(block, 'b', sizeof block);
    SB b;
    sb_init(&b);
    sb_reserve(&b, 1000);
    CHECK(b.cap >= 1000);
    CHECK(b.len == 0);
    sb_write(&b, block, 0);
    CHECK(b.len == 0);
    sb_str(&b, "head:");
    sb_write(&b, block, sizeof block);
    sb_putc(&b, '!');
    CHECK(b.len == 5 + sizeof block + 1);
    CHECK(b.cap >= b.len);
    CHECK(memcmp(b.p, "head:", 5) == 0);
    CHECK(b.p[5] == 'b' && b.p[5 + sizeof block - 1] == 'b');
    CHECK(b.p[b.len - 1] == '!');
    free(b.p);
    return 0;
}

/* Either budget alone triggers a collection; neither does below its limit (#474). */
static int test_gc_budget_is_spent_by_objects_or_bytes(void) {
    CHECK(!gc_budget_spent(GC_OBJECT_BUDGET - 1, GC_BYTE_BUDGET - 1));
    CHECK(gc_budget_spent(GC_OBJECT_BUDGET, 0));
    CHECK(gc_budget_spent(0, GC_BYTE_BUDGET));
    return 0;
}

/* Few large unrooted strings exhaust the byte budget long before the object
 * budget, so the collector must run and reclaim some of them (#474). */
static int test_large_garbage_triggers_collection_by_bytes(void) {
    static char text[64 * 1024];
    memset(text, 'x', sizeof text);
    cljn_gc_force();
    long baseline = cljn_gc_live_objects();
    for (int i = 0; i < 200; i++) {
        (void)cljn_str_from(text, (long)sizeof text);
    }
    CHECK(cljn_gc_live_objects() < baseline + 200);
    cljn_gc_force();
    CHECK(cljn_gc_live_objects() == baseline);
    return 0;
}

static int test_gc_marks_cycles_and_reclaims_them(void) {
    cljn_gc_force();
    long baseline = cljn_gc_live_objects();
    Value base = cljn_gc_enter(1);

    Value first = cljn_cons(MK_FIX(1), EMPTY);
    cljn_gc_set(base, first);
    Value second = cljn_cons(MK_FIX(2), first);
    ((Cons *)first)->tail = second;

    cljn_gc_force();
    CHECK(cljn_gc_live_objects() == baseline + 2);
    CHECK(((Cons *)((Cons *)first)->tail)->tail == first);

    cljn_gc_leave(base);
    cljn_gc_force();
    CHECK(cljn_gc_live_objects() == baseline);
    return 0;
}

static int test_vector_trie_boundaries_and_persistence(void) {
    Value base = cljn_gc_enter(4);
    Value vector = cljn_vec_empty();
    cljn_gc_set(base, vector);
    Value at_32 = NIL;
    Value at_33 = NIL;

    for (int64_t i = 0; i < 1057; i++) {
        vector = cljn_vec_conj(vector, MK_FIX(i));
        cljn_gc_set(base, vector);
        if (i == 31) {
            at_32 = vector;
            cljn_gc_set(base + 1, at_32);
        } else if (i == 32) {
            at_33 = vector;
            cljn_gc_set(base + 2, at_33);
        }
    }

    CHECK(obj_type(vector) == T_VEC);
    CHECK(((PVec *)vector)->count == 1057);
    CHECK(((PVec *)vector)->shift == 10);
    CHECK(((PVec *)at_32)->tail_len == 32);
    CHECK(((PVec *)at_33)->tail_len == 1);
    CHECK(FIX(pv_nth((PVec *)vector, 0)) == 0);
    CHECK(FIX(pv_nth((PVec *)vector, 31)) == 31);
    CHECK(FIX(pv_nth((PVec *)vector, 32)) == 32);
    CHECK(FIX(pv_nth((PVec *)vector, 1023)) == 1023);
    CHECK(FIX(pv_nth((PVec *)vector, 1024)) == 1024);
    CHECK(FIX(pv_nth((PVec *)vector, 1056)) == 1056);

    Value changed = cljn_vec_assoc(vector, MK_FIX(32), MK_FIX(9001));
    cljn_gc_set(base + 3, changed);
    CHECK(FIX(pv_nth((PVec *)vector, 32)) == 32);
    CHECK(FIX(pv_nth((PVec *)changed, 32)) == 9001);
    CHECK(((PVec *)vector)->root != ((PVec *)changed)->root);
    CHECK(((PVec *)vector)->tail == ((PVec *)changed)->tail);

    cljn_gc_force();
    CHECK(FIX(pv_nth((PVec *)vector, 1056)) == 1056);
    CHECK(FIX(pv_nth((PVec *)changed, 32)) == 9001);
    cljn_gc_leave(base);
    cljn_gc_force();
    return 0;
}

static int test_hamt_promotion_update_and_demotion(void) {
    Value base = cljn_gc_enter(4);
    Value map = cljn_map_alloc(0);
    cljn_gc_set(base, map);
    Value map_at_eight = NIL;

    for (int64_t i = 0; i < 9; i++) {
        map = cljn_map_assoc(map, MK_FIX(i), MK_FIX(i * 10));
        cljn_gc_set(base, map);
        if (i == 7) {
            map_at_eight = map;
            cljn_gc_set(base + 1, map_at_eight);
        }
    }

    CHECK(obj_type(map_at_eight) == T_MAP);
    CHECK(((Map *)map_at_eight)->n == 8);
    CHECK(obj_type(map) == T_HMAP);
    CHECK(((HMap *)map)->count == 9);
    CHECK(FIX(cljn_map_get(map, MK_FIX(8))) == 80);

    Value changed = cljn_map_assoc(map_at_eight, MK_FIX(0), MK_FIX(999));
    cljn_gc_set(base + 2, changed);
    CHECK(FIX(cljn_map_get(map_at_eight, MK_FIX(0))) == 0);
    CHECK(FIX(cljn_map_get(changed, MK_FIX(0))) == 999);

    Value demoted = cljn_map_dissoc(map, MK_FIX(4));
    cljn_gc_set(base + 3, demoted);
    CHECK(obj_type(demoted) == T_MAP);
    CHECK(((Map *)demoted)->n == 8);
    CHECK(cljn_map_contains(demoted, MK_FIX(4)) == FALSEV);

    cljn_gc_force();
    CHECK(FIX(cljn_map_get(map, MK_FIX(8))) == 80);
    CHECK(FIX(cljn_map_get(changed, MK_FIX(0))) == 999);
    cljn_gc_leave(base);
    cljn_gc_force();
    return 0;
}

static int llrb_black_height(Value node, Value *previous, int *seen) {
    if (node == NIL) return 1;
    TNode *current = (TNode *)node;

    if (tn_red(current->right)) return -1;
    if (current->red && (tn_red(current->left) || tn_red(current->right))) return -1;

    int left = llrb_black_height(current->left, previous, seen);
    if (left < 0) return -1;
    if (*seen && compare_raw(*previous, current->key) >= 0) return -1;
    *previous = current->key;
    *seen = 1;
    int right = llrb_black_height(current->right, previous, seen);
    if (right < 0 || left != right) return -1;
    return left + (current->red ? 0 : 1);
}

static int test_sorted_map_llrb_invariants(void) {
    Value base = cljn_gc_enter(1);
    Value map = cljn_sorted_map_empty();
    cljn_gc_set(base, map);

    for (int64_t i = 0; i < 128; i++) {
        int64_t key = (i * 37) % 128;
        map = cljn_sorted_assoc(map, MK_FIX(key), MK_FIX(key * 2));
        cljn_gc_set(base, map);
    }
    CHECK(((Sorted *)map)->count == 128);
    CHECK(!tn_red(((Sorted *)map)->root));
    Value previous = NIL;
    int seen = 0;
    CHECK(llrb_black_height(((Sorted *)map)->root, &previous, &seen) > 0);

    for (int64_t key = 0; key < 128; key += 3) {
        map = cljn_sorted_dissoc(map, MK_FIX(key));
        cljn_gc_set(base, map);
    }
    CHECK(((Sorted *)map)->count == 85);
    CHECK(!tn_red(((Sorted *)map)->root));
    previous = NIL;
    seen = 0;
    CHECK(llrb_black_height(((Sorted *)map)->root, &previous, &seen) > 0);

    cljn_gc_force();
    CHECK(FIX(cljn_sorted_get(map, MK_FIX(127))) == 254);
    CHECK(cljn_sorted_contains(map, MK_FIX(126)) == FALSEV);
    cljn_gc_leave(base);
    cljn_gc_force();
    return 0;
}

static int finally_calls = 0;

static Value throwing_body(Value self, int64_t argc, Value *argv) {
    (void)self;
    (void)argc;
    (void)argv;
    return cljn_throw(MK_FIX(41));
}

static Value catching_handler(Value self, int64_t argc, Value *argv) {
    (void)self;
    CHECK(argc == 1);
    return cljn_inc(argv[0]);
}

static Value finally_handler(Value self, int64_t argc, Value *argv) {
    (void)self;
    (void)argc;
    (void)argv;
    finally_calls++;
    return NIL;
}

static int test_exception_unwind_restores_runtime_state(void) {
    Value base = cljn_gc_enter(3);
    Value body = cljn_make_fn((Value)(intptr_t)&throwing_body, 0, 0);
    cljn_gc_set(base, body);
    Value catcher = cljn_make_fn((Value)(intptr_t)&catching_handler, 1, 0);
    cljn_gc_set(base + 1, catcher);
    Value finalizer = cljn_make_fn((Value)(intptr_t)&finally_handler, 0, 0);
    cljn_gc_set(base + 2, finalizer);

    int64_t expected_sp = gc_sp;
    int expected_disabled = gc_disabled;
    finally_calls = 0;
    Value result = cljn_try(body, catcher, finalizer);

    CHECK(result == MK_FIX(42));
    CHECK(finally_calls == 1);
    CHECK(gc_sp == expected_sp);
    CHECK(gc_disabled == expected_disabled);
    cljn_gc_leave(base);
    cljn_gc_force();
    return 0;
}

/* UTF-16 unit indexing over WTF-8 strings (#216, #322): "aλé" is 1 + 2 + 2 bytes and
 * "a😀b" is 1 + 4 + 1 bytes, the emoji counting two units (D83D DE00). */
static int test_string_utf16_units(void) {
    Value base = cljn_gc_enter(3);
    Value text = cljn_str_from("a\xce\xbb\xc3\xa9", 5);
    cljn_gc_set(base, text);
    const Str *s = (const Str *)text;
    int low;
    CHECK(str_units_before(s, s->len) == 3);
    CHECK(str_units_before(s, 3) == 2);
    CHECK(str_unit_offset(s, 2, &low) == 3 && !low);
    CHECK(str_unit_offset(s, 3, &low) == s->len);
    CHECK(str_unit_offset(s, 4, &low) == s->len + 1);
    CHECK(str_unit_at(s, 1) == MK_CHAR(0x3BB));
    CHECK(str_unit_at(s, 3) == MNOTFOUND);
    CHECK(str_unit_at(s, -1) == MNOTFOUND);
    Value stray = cljn_str_from("\xa9z", 2);
    cljn_gc_set(base + 1, stray);
    CHECK(str_units_before((const Str *)stray, 2) == 1);

    Value astral = cljn_str_from("a\xf0\x9f\x98\x80" "b", 6);
    cljn_gc_set(base + 1, astral);
    const Str *e = (const Str *)astral;
    CHECK(str_units_before(e, e->len) == 4);
    CHECK(str_unit_offset(e, 2, &low) == 1 && low);
    CHECK(str_unit_offset(e, 3, &low) == 5 && !low);
    CHECK(str_unit_at(e, 1) == MK_CHAR(0xD83D));
    CHECK(str_unit_at(e, 2) == MK_CHAR(0xDE00));
    Value seq = str_unit_seq(astral, 2);
    cljn_gc_set(base + 2, seq);
    cljn_gc_force();
    CHECK(((Cons *)seq)->head == MK_CHAR(0xDE00));
    CHECK(((Cons *)((Cons *)seq)->tail)->head == MK_CHAR('b'));
    CHECK(str_unit_seq(astral, 4) == EMPTY);

    char joined[] = "x\xed\xa0\xbd\xed\xb8\x80y\xed\xa0\xbd";
    CHECK(str_join_surrogates(joined, 11) == 9);
    CHECK(memcmp(joined, "x\xf0\x9f\x98\x80y\xed\xa0\xbd", 9) == 0);
    char reversed[] = "\xed\xb8\x80\xed\xa0\xbd";
    CHECK(str_join_surrogates(reversed, 6) == 6);
    Value pair = cljn_str_from("\xed\xa0\xbd\xed\xb8\x80", 6);
    cljn_gc_set(base + 2, pair);
    Value emoji = cljn_str_from("\xf0\x9f\x98\x80", 4);
    CHECK(((Str *)pair)->len == 4 && cljn_equal_raw(pair, emoji));
    cljn_gc_leave(base);
    return 0;
}

/* Count connections accepted from `fd` (non-blocking) until `want` or ~300 ms. */
static int drain_accept_queue(int fd, int want) {
    int accepted = 0;
    for (int tries = 0; tries < 30 && accepted < want; tries++) {
        int c;
        while ((c = accept(fd, NULL, NULL)) >= 0) { close(c); accepted++; }
        poll(NULL, 0, 10);
    }
    return accepted;
}

/* #344: handshakes that arrive while the single-threaded server is busy must wait
 * in the accept queue. With `listen(fd, 16)` Linux dropped the final ACK of the
 * 18th and later clients, which then stalled for a TCP retransmission. */
static int test_listener_queues_more_than_sixteen_handshakes(void) {
    enum { CLIENTS = 64 };
    int64_t base = (int64_t)cljn_gc_enter(MK_FIX(1));
    Value server = cljn_http_server_open(MK_FIX(0));
    cljn_gc_set(base, server);
    HttpServer *s = (HttpServer *)server;
    struct sockaddr_in addr;
    memset(&addr, 0, sizeof addr);
    addr.sin_family = AF_INET;
    addr.sin_port = htons((uint16_t)FIX(cljn_http_server_port(server)));
    addr.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    int clients[CLIENTS];
    for (int i = 0; i < CLIENTS; i++) {
        clients[i] = socket(AF_INET, SOCK_STREAM | SOCK_NONBLOCK, 0);
        CHECK(clients[i] >= 0);
        connect(clients[i], (struct sockaddr *)&addr, sizeof addr);
    }
    fcntl(s->listen_fd, F_SETFL, fcntl(s->listen_fd, F_GETFL) | O_NONBLOCK);
    int accepted = drain_accept_queue(s->listen_fd, CLIENTS);
    for (int i = 0; i < CLIENTS; i++) close(clients[i]);
    cljn_http_server_close(server);
    cljn_gc_leave(base);
    CHECK(accepted == CLIENTS);
    return 0;
}

/* Connect a blocking client to `server` and send one complete GET request. */
static int http_test_client(Value server) {
    struct sockaddr_in addr;
    memset(&addr, 0, sizeof addr);
    addr.sin_family = AF_INET;
    addr.sin_port = htons((uint16_t)FIX(cljn_http_server_port(server)));
    addr.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    int fd = socket(AF_INET, SOCK_STREAM, 0);
    if (fd < 0 || connect(fd, (struct sockaddr *)&addr, sizeof addr) != 0) return -1;
    static const char req[] = "GET /a HTTP/1.1\r\nHost: x\r\n\r\n";
    if (send(fd, req, sizeof req - 1, 0) != (ssize_t)(sizeof req - 1)) return -1;
    return fd;
}

/* Receive timeout in whole seconds configured on `fd`. */
static long http_test_rcvtimeo(int fd) {
    struct timeval tv = {0, 0};
    socklen_t len = sizeof tv;
    getsockopt(fd, SOL_SOCKET, SO_RCVTIMEO, &tv, &len);
    return (long)tv.tv_sec;
}

/* #477: the listener is non-blocking and carries the read timeout, which accepted
 * sockets inherit; one request buffer serves every connection. */
static int test_server_reuses_request_buffer(void) {
    int64_t base = (int64_t)cljn_gc_enter(MK_FIX(1));
    Value server = cljn_http_server_open(MK_FIX(0));
    cljn_gc_set(base, server);
    HttpServer *s = (HttpServer *)server;
    CHECK((fcntl(s->listen_fd, F_GETFL) & O_NONBLOCK) != 0);
    CHECK(http_test_rcvtimeo(s->listen_fd) == HTTP_READ_TIMEOUT_SEC);
    char *first = NULL;
    for (int round = 0; round < 2; round++) {
        int client = http_test_client(server);
        CHECK(client >= 0);
        CHECK(obj_type(cljn_http_server_accept(server)) == T_MAP);
        CHECK(s->req_buf != NULL);
        CHECK(round == 0 || s->req_buf == first);
        first = s->req_buf;
        CHECK(http_test_rcvtimeo(s->conn_fd) == HTTP_READ_TIMEOUT_SEC);
        CHECK((fcntl(s->conn_fd, F_GETFL) & O_NONBLOCK) == 0);
        close(s->conn_fd);
        s->conn_fd = -1;
        close(client);
    }
    cljn_http_server_close(server);
    CHECK(s->req_buf == NULL);
    cljn_gc_leave(base);
    return 0;
}

/* #577: opening the server collects the garbage left by program startup, so it
 * does not share the first collection cycle with the first requests; rooted
 * values survive. GC stress is paused so the budget counters are observable. */
static int test_server_open_collects_startup_garbage(void) {
    int saved_stress = gc_stress;
    gc_stress = 0;
    int64_t base = (int64_t)cljn_gc_enter(MK_FIX(2));
    cljn_gc_set(base, cljn_str_from("kept", 4));
    for (int i = 0; i < 64; i++) {
        (void)cljn_str_from("startup garbage", 15);
    }
    CHECK(alloc_since_gc >= 64);
    Value server = cljn_http_server_open(MK_FIX(0));
    cljn_gc_set(base + 1, server);
    CHECK(alloc_since_gc == 1); /* only the server handle since the collection */
    CHECK(alloc_bytes_since_gc < 4096);
    Str *kept = (Str *)gc_stack[base];
    CHECK(kept->len == 4 && memcmp(kept->data, "kept", 4) == 0);
    CHECK(obj_type(server) == T_HTTP_SERVER);
    cljn_http_server_close(server);
    cljn_gc_leave(base);
    gc_stress = saved_stress;
    return 0;
}

/* #480: compile-time slot ids are sparse, so most slots below the highest
 * registered one stay empty. A collection skips the empty slots and keeps every
 * registered value, including one registered again. */
static int test_const_cache_keeps_sparse_registered_constants(void) {
    int saved_stress = gc_stress;
    gc_stress = 0;
    int64_t far = CONST_MAX - 1, near = CONST_MAX - 3;
    cljn_const_register((Value)far, cljn_str_from("far", 3));
    cljn_const_register((Value)near, cljn_str_from("near", 4));
    cljn_const_register((Value)far, cljn_const_cache[far]);
    CHECK(cljn_const_cache[CONST_MAX - 2] == 0);
    gc_collect();
    Str *kept_far = (Str *)cljn_const_cache[far];
    Str *kept_near = (Str *)cljn_const_cache[near];
    CHECK(kept_far->len == 3 && memcmp(kept_far->data, "far", 3) == 0);
    CHECK(kept_near->len == 4 && memcmp(kept_near->data, "near", 4) == 0);
    gc_stress = saved_stress;
    return 0;
}

/* Connect a client to `server` that sends only a request line and then closes its
 * write side, so the server reads a truncated request. */
static int http_test_truncated_client(Value server) {
    struct sockaddr_in addr;
    memset(&addr, 0, sizeof addr);
    addr.sin_family = AF_INET;
    addr.sin_port = htons((uint16_t)FIX(cljn_http_server_port(server)));
    addr.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    int fd = socket(AF_INET, SOCK_STREAM, 0);
    if (fd < 0 || connect(fd, (struct sockaddr *)&addr, sizeof addr) != 0) return -1;
    static const char part[] = "GET /a HTTP/1.1\r\n";
    if (send(fd, part, sizeof part - 1, 0) != (ssize_t)(sizeof part - 1)) return -1;
    shutdown(fd, SHUT_WR);
    return fd;
}

/* Run http-server-accept under a test handler; returns the thrown value, or NIL
 * when accept returned normally. */
static Value http_test_accept_error(Value server) {
    Handler h;
    h.prev = handler_top;
    h.saved_sp = gc_sp;
    h.saved_gc_disabled = gc_disabled;
    if (setjmp(h.env) != 0) {
        try_restore(&h);
        return exception_value;
    }
    handler_top = &h;
    (void)cljn_http_server_accept(server);
    handler_top = h.prev;
    return NIL;
}

/* #477: a read error keeps the reusable buffer, restores the GC state, and the next
 * request still uses the same buffer. */
static int test_server_read_error_keeps_request_buffer(void) {
    Value base = cljn_gc_enter(2);
    Value server = cljn_http_server_open(MK_FIX(0));
    cljn_gc_set(base, server);
    HttpServer *s = (HttpServer *)server;
    int disabled = gc_disabled;
    int truncated = http_test_truncated_client(server);
    CHECK(truncated >= 0);
    cljn_gc_set(base + 1, http_test_accept_error(server));
    close(truncated);
    CHECK(obj_type(gc_stack[base + 1]) == T_MAP);
    CHECK(cljn_map_get(gc_stack[base + 1], cljn_kw("status", 6)) == MK_FIX(400));
    CHECK(gc_disabled == disabled);
    char *buf = s->req_buf;
    CHECK(buf != NULL);
    close(s->conn_fd);
    int client = http_test_client(server);
    CHECK(client >= 0);
    CHECK(obj_type(cljn_http_server_accept(server)) == T_MAP);
    CHECK(s->req_buf == buf);
    close(client);
    cljn_http_server_close(server);
    cljn_gc_leave(base);
    return 0;
}

/* Bound IPv4 address of `server`, in host byte order. */
static uint32_t http_test_bound_address(Value server) {
    struct sockaddr_in addr;
    socklen_t len = sizeof addr;
    memset(&addr, 0, sizeof addr);
    getsockname(((HttpServer *)server)->listen_fd, (struct sockaddr *)&addr, &len);
    return ntohl(addr.sin_addr.s_addr);
}

/* Run http-server-open with `host` under a test handler; returns the thrown value,
 * or NIL after closing the server when the open succeeded. */
static Value http_test_open_host_error(Value host) {
    Handler h;
    h.prev = handler_top;
    h.saved_sp = gc_sp;
    h.saved_gc_disabled = gc_disabled;
    if (setjmp(h.env) != 0) {
        try_restore(&h);
        return exception_value;
    }
    handler_top = &h;
    Value server = cljn_http_server_open_host(MK_FIX(0), host);
    handler_top = h.prev;
    cljn_http_server_close(server);
    return NIL;
}

/* Kind keyword text of the categorized error `err`, or "" when it has none. */
static const char *http_test_error_kind(Value err) {
    if (obj_type(err) != T_MAP) return "";
    Value kind = cljn_map_get(err, cljn_kw("kind", 4));
    return obj_type(kind) == T_KW ? ((Str *)kind)->data : "";
}

/* #645: http-server-open with a host binds that IPv4 address; an invalid or
 * non-string host throws :invalid-host before any socket is created. */
static int test_server_open_host_binds_the_requested_address(void) {
    Value base = cljn_gc_enter(3);
    cljn_gc_set(base, cljn_str_from("0.0.0.0", 7));
    Value any = cljn_http_server_open_host(MK_FIX(0), gc_stack[base]);
    cljn_gc_set(base + 1, any);
    CHECK(http_test_bound_address(any) == INADDR_ANY);
    int client = http_test_client(any);
    CHECK(client >= 0);
    CHECK(obj_type(cljn_http_server_accept(any)) == T_MAP);
    close(client);
    cljn_http_server_close(any);
    cljn_gc_set(base, cljn_str_from("127.0.0.1", 9));
    Value loop = cljn_http_server_open_host(MK_FIX(0), gc_stack[base]);
    CHECK(http_test_bound_address(loop) == INADDR_LOOPBACK);
    cljn_http_server_close(loop);
    static const char *invalid[] = {"", "localhost", "256.0.0.1", "0.0.0.0 ", "::1"};
    for (size_t i = 0; i < sizeof invalid / sizeof invalid[0]; i++) {
        cljn_gc_set(base, cljn_str_from(invalid[i], (long)strlen(invalid[i])));
        cljn_gc_set(base + 2, http_test_open_host_error(gc_stack[base]));
        CHECK(strncmp(http_test_error_kind(gc_stack[base + 2]), "invalid-host", 12) == 0);
    }
    cljn_gc_set(base + 2, http_test_open_host_error(MK_FIX(1)));
    CHECK(strncmp(http_test_error_kind(gc_stack[base + 2]), "invalid-host", 12) == 0);
    cljn_gc_leave(base);
    return 0;
}

/* Run serialize-http-response on `resp` under a test handler; returns the thrown
 * value, or NIL when serializing succeeded. */
static Value http_test_serialize_error(Value resp) {
    Handler h;
    h.prev = handler_top;
    h.saved_sp = gc_sp;
    h.saved_gc_disabled = gc_disabled;
    if (setjmp(h.env) != 0) {
        try_restore(&h);
        return exception_value;
    }
    handler_top = &h;
    (void)cljn_serialize_http_response(resp);
    handler_top = h.prev;
    return NIL;
}

/* True when serializing {:status 200 :headers {name value}} throws `kind`.
 * Runs inside the caller's no-GC region. */
static int http_test_header_throws(Value frame, const char *name, Value value, const char *kind) {
    Value headers = cljn_map_alloc(1);
    cljn_map_set(headers, 0, cljn_kw(name, (long)strlen(name)), value);
    Value resp = http_test_response(frame, 2, 200, headers, NIL);
    Value err = http_test_serialize_error(resp);
    if (obj_type(err) != T_MAP) return 0;
    Value got = cljn_map_get(err, cljn_kw("kind", 4));
    size_t n = strlen(kind);
    return obj_type(got) == T_KW && ((Str *)got)->len == n && memcmp(((Str *)got)->data, kind, n) == 0;
}

/* Vector of `n` strings "c<i>", built inside the caller's no-GC region. */
static Value http_test_cookie_vector(int n) {
    Value v = cljn_vec_empty();
    for (int i = 0; i < n; i++) {
        char text[16];
        int len = snprintf(text, sizeof text, "c%d", i);
        v = cljn_vec_conj(v, cljn_str_from(text, len));
    }
    return v;
}

/* #646: a vector header value emits one `name: value` line per element, in
 * vector order and at the name's lexical position; the size stays exact. */
static int test_http_response_multi_value_headers(void) {
    Value frame = cljn_gc_enter(3);
    gc_disabled++; /* Unrooted values below live in a no-GC region. */
    Value headers = cljn_map_alloc(2);
    cljn_gc_set(frame, headers);
    cljn_map_set(headers, 0, cljn_kw("x-a", 3), cljn_str_from("1", 1));
    Value pair = cljn_vec_conj(cljn_vec_conj(cljn_vec_empty(), cljn_str_from("b=2", 3)), cljn_str_from("a=1", 3));
    cljn_map_set(headers, 1, cljn_kw("set-cookie", 10), pair);
    Value ok = http_test_response(frame, 1, 200, headers, cljn_str_from("x", 1));
    static const char ok_text[] = "HTTP/1.1 200 OK\r\nset-cookie: b=2\r\nset-cookie: a=1\r\nx-a: 1\r\n"
                                  "content-length: 1\r\nconnection: close\r\n\r\nx";
    CHECK(http_test_render(ok, ok_text, sizeof ok_text - 1) == 0);
    /* 40 elements reach past the vector tail into its trie. */
    Value many = cljn_map_alloc(1);
    cljn_map_set(many, 0, cljn_kw("set-cookie", 10), http_test_cookie_vector(40));
    Value resp = http_test_response(frame, 1, 200, many, NIL);
    SB want;
    sb_init(&want);
    sb_str(&want, "HTTP/1.1 200 OK\r\n");
    for (int i = 0; i < 40; i++) {
        char line[32];
        sb_write(&want, line, (size_t)snprintf(line, sizeof line, "set-cookie: c%d\r\n", i));
    }
    sb_str(&want, "content-length: 0\r\nconnection: close\r\n\r\n");
    CHECK(http_test_render(resp, want.p, want.len) == 0);
    free(want.p);
    gc_disabled--;
    cljn_gc_leave(frame);
    return 0;
}

/* #646: an empty vector, a non-string element or an element with CR, LF or NUL
 * throws :invalid-header; a reserved name stays reserved with a vector value. */
static int test_http_response_rejects_invalid_multi_value_headers(void) {
    Value frame = cljn_gc_enter(3);
    gc_disabled++; /* Unrooted values below live in a no-GC region. */
    Value one = cljn_vec_conj(cljn_vec_empty(), cljn_str_from("a=1", 3));
    CHECK(http_test_header_throws(frame, "set-cookie", cljn_vec_empty(), "invalid-header"));
    CHECK(http_test_header_throws(frame, "set-cookie", cljn_vec_conj(one, MK_FIX(1)), "invalid-header"));
    CHECK(http_test_header_throws(frame, "set-cookie", cljn_vec_conj(one, NIL), "invalid-header"));
    static const char *bad[] = {"a\r\nb", "a\nb", "a\rb"};
    for (size_t i = 0; i < sizeof bad / sizeof bad[0]; i++) {
        Value v = cljn_vec_conj(one, cljn_str_from(bad[i], (long)strlen(bad[i])));
        CHECK(http_test_header_throws(frame, "set-cookie", v, "invalid-header"));
    }
    CHECK(http_test_header_throws(frame, "set-cookie", cljn_vec_conj(one, cljn_str_from("a\0b", 3)),
                                  "invalid-header"));
    CHECK(http_test_header_throws(frame, "content-length", one, "reserved-header"));
    CHECK(http_test_header_throws(frame, "transfer-encoding", one, "reserved-header"));
    CHECK(http_test_header_throws(frame, "x-a", cljn_kw("a", 1), "invalid-header"));
    gc_disabled--;
    cljn_gc_leave(frame);
    return 0;
}

/* Clear a stop request left by a test so later server tests can accept: reset
 * the flag and drain the non-blocking self-pipe. */
static void process_test_clear_stop(void) {
    g_http_stop = 0;
    char drain[16];
    while (g_http_stop_pipe[0] >= 0 && read(g_http_stop_pipe[0], drain, sizeof drain) > 0) {
    }
}

/* #647: after process-stop-handler!, SIGTERM and SIGINT set the stop request
 * instead of terminating the process; installing twice is harmless. */
static int test_process_stop_handler_records_signals(void) {
    CHECK(cljn_process_stop_requested() == FALSEV);
    CHECK(cljn_process_stop_handler() == NIL);
    CHECK(cljn_process_stop_handler() == NIL);
    CHECK(cljn_process_stop_requested() == FALSEV);
    CHECK(raise(SIGTERM) == 0);
    CHECK(cljn_process_stop_requested() == TRUEV);
    process_test_clear_stop();
    CHECK(raise(SIGINT) == 0);
    CHECK(cljn_process_stop_requested() == TRUEV);
    process_test_clear_stop();
    CHECK(cljn_process_stop_requested() == FALSEV);
    return 0;
}

/* Collected keywords release their text buffer, like strings and symbols (#223).
 * Measured through glibc's allocator statistics; other libcs skip the check. */
static int test_collected_keywords_release_their_text(void) {
#ifdef __GLIBC__
    cljn_gc_force();
    size_t before = mallinfo2().uordblks;
    for (int i = 0; i < 20000; i++) {
        (void)cljn_kw("keyword-text-that-must-be-released", 34);
    }
    cljn_gc_force();
    size_t after = mallinfo2().uordblks;
    /* 20000 leaked buffers would hold at least 680000 bytes. */
    CHECK(after < before + 65536);
#endif
    return 0;
}

/* java.lang.StringBuilder (#324): UTF-16 length, the JVM capacity rule, a surrogate
 * pair joined across appends, str/toString copies, and buffers freed by the sweep. */
static int test_string_builder_appends_and_grows(void) {
    CHECK(sbuilder_next_capacity(16, 16) == 16);
    CHECK(sbuilder_next_capacity(16, 17) == 34);
    CHECK(sbuilder_next_capacity(16, 100) == 100);
    CHECK(sbuilder_next_capacity(INT64_MAX - 1, INT64_MAX) == INT64_MAX);
    Value base = cljn_gc_enter(3);
    Value sb = cljn_sb_new(MK_FIX(16));
    cljn_gc_set(base, sb);
    Value text = cljn_str_from("0123456789abcdefg", 17);
    cljn_gc_set(base + 1, text);
    CHECK(cljn_sb_append(sb, text) == sb);
    CHECK(cljn_sb_length(sb) == MK_FIX(17) && cljn_sb_capacity(sb) == MK_FIX(34));
    Value high = cljn_str_from("\xed\xa0\xbd", 3);
    cljn_gc_set(base + 1, high);
    cljn_sb_append(sb, high);
    Value low = cljn_str_from("\xed\xb8\x80", 3);
    cljn_gc_set(base + 1, low);
    cljn_sb_append(sb, low);
    CHECK(cljn_sb_length(sb) == MK_FIX(19) && ((StrBuilder *)sb)->len == 21);
    Value copy = cljn_sb_to_string(sb);
    cljn_gc_set(base + 2, copy);
    cljn_gc_force();
    CHECK(memcmp(((Str *)copy)->data, "0123456789abcdefg\xf0\x9f\x98\x80", 21) == 0);
    Value shown = cljn_to_str(sb);
    cljn_gc_set(base + 1, shown);
    CHECK(cljn_equal_raw(shown, copy));
    SB printed;
    sb_init(&printed);
    write_val(&printed, sb, 0);
    CHECK(printed.len == 56 && memcmp(printed.p, "#object[java.lang.StringBuilder \"0123", 37) == 0);
    free(printed.p);
    CHECK(cljn_sbp(sb) == TRUEV && cljn_sbp(copy) == FALSEV);
    /* GC: `copy` stays rooted in base + 2 while the loop below allocates. */
#ifdef __GLIBC__
    cljn_gc_force();
    size_t before = mallinfo2().uordblks;
    for (int i = 0; i < 2000; i++) {
        (void)cljn_sb_append(cljn_sb_new(MK_FIX(0)), copy);
    }
    cljn_gc_force();
    /* 2000 leaked 32-byte buffers would hold at least 64000 bytes. */
    CHECK(mallinfo2().uordblks < before + 16384);
#endif
    cljn_gc_leave(base);
    return 0;
}

static Value rethrowing_handler(Value self, int64_t argc, Value *argv) {
    (void)self;
    CHECK(argc == 1);
    return cljn_throw(cljn_inc(argv[0]));
}

static Value returning_handler(Value self, int64_t argc, Value *argv) {
    (void)self;
    CHECK(argc == 1);
    return argv[0];
}

/* A throwing catch still runs finally before the new exception leaves (#325). */
static int test_throwing_catch_runs_finally(void) {
    Value base = cljn_gc_enter(4);
    cljn_gc_set(base, cljn_make_fn((Value)(intptr_t)&throwing_body, 0, 0));
    cljn_gc_set(base + 1, cljn_make_fn((Value)(intptr_t)&rethrowing_handler, 1, 0));
    cljn_gc_set(base + 2, cljn_make_fn((Value)(intptr_t)&finally_handler, 0, 0));
    cljn_gc_set(base + 3, cljn_make_fn((Value)(intptr_t)&returning_handler, 1, 0));
    Handler outer;
    outer.prev = handler_top;
    outer.saved_sp = gc_sp;
    outer.saved_gc_disabled = gc_disabled;
    finally_calls = 0;
    Value caught = NIL;
    if (setjmp(outer.env) == 0) {
        handler_top = &outer;
        (void)cljn_try(gc_stack[base], gc_stack[base + 1], gc_stack[base + 2]);
        CHECK(0);
    } else {
        try_restore(&outer);
        caught = exception_value;
    }
    CHECK(caught == MK_FIX(42));
    CHECK(finally_calls == 1);
    CHECK(cljn_try(gc_stack[base], gc_stack[base + 3], gc_stack[base + 2]) == MK_FIX(41));
    CHECK(finally_calls == 2);
    CHECK((size_t)gc_sp == outer.saved_sp);
    cljn_gc_leave(base);
    return 0;
}

/* A host object built from symbol class `name` and the strings `fields`. */
static Value host_object_from(Value base, const char *name, const char **fields, int n) {
    cljn_gc_set(base, cljn_sym(name, (long)strlen(name)));
    cljn_gc_set(base + 1, cljn_vec_empty());
    for (int i = 0; i < n; i++) {
        Value field = fields[i] ? cljn_str_from(fields[i], (long)strlen(fields[i])) : NIL;
        cljn_gc_set(base + 2, field);
        cljn_gc_set(base + 1, cljn_conj(gc_stack[base + 1], field));
    }
    return cljn_host_object_new(gc_stack[base], gc_stack[base + 1]);
}

/* The text of `v` in print mode `mode` (enum print_mode), compared with
 * `expected`. */
static int printed_as(Value v, int mode, const char *expected) {
    SB b;
    sb_init(&b);
    write_val(&b, v, mode);
    int same = b.len == strlen(expected) && memcmp(b.p, expected, b.len) == 0;
    if (!same) {
        fprintf(stderr, "printed: %.*s\n", (int)b.len, b.p);
    }
    free(b.p);
    return same;
}

/* Host objects (#325): slots survive collection; class, type key and the
 * Throwable and StackTraceElement print forms. */
static int test_host_objects_keep_slots_and_print(void) {
    Value base = cljn_gc_enter(6);
    const char *inner_fields[] = {"inner"};
    Value inner = host_object_from(base, "java.lang.IllegalStateException", inner_fields, 1);
    cljn_gc_set(base + 3, inner);
    const char *outer_fields[] = {"outer"};
    Value outer = host_object_from(base, "java.lang.RuntimeException", outer_fields, 1);
    ((HostObject *)outer)->slots[1] = inner;
    cljn_gc_set(base + 4, outer);
    const char *frame_fields[] = {"io.Foo", "run", NULL};
    Value frame = host_object_from(base, "java.lang.StackTraceElement", frame_fields, 3);
    cljn_gc_set(base + 5, frame);
    cljn_gc_force();
    Value message = cljn_host_object_slot(inner, MK_FIX(0));
    CHECK(obj_type(message) == T_STR && memcmp(((Str *)message)->data, "inner", 5) == 0);
    CHECK(cljn_host_object_slot(inner, MK_FIX(3)) == NIL);
    CHECK(cljn_host_object_slot(outer, MK_FIX(1)) == inner);
    CHECK(cljn_host_object_class(MK_FIX(1)) == NIL && cljn_host_object_class(message) == NIL);
    CHECK(cljn_type_key(outer) == ((HostObject *)outer)->cls);
    CHECK(printed_as(outer, 1, "java.lang.RuntimeException: outer"));
    CHECK(printed_as(outer, 0,
                     "#error {:cause inner, :via [{:type java.lang.RuntimeException, :message outer} "
                     "{:type java.lang.IllegalStateException, :message inner}], :trace []}"));
    CHECK(printed_as(frame, 1, "io.Foo.run(Unknown Source)"));
    CHECK(printed_as(frame, 0, "[io.Foo run nil nil]"));
    cljn_gc_leave(base);
    cljn_gc_force();
    return 0;
}

/* Readable printing (#350): strings quoted with JVM escapes and characters by
 * name under PRINT_READABLE; raw under PRINT_RAW; under PRINT_STR raw at the top
 * level and readable for collection elements, nil included. */
static int test_print_modes_quote_strings_and_name_chars(void) {
    Value base = cljn_gc_enter(2);
    cljn_gc_set(base, cljn_str_from("a\"b\\\n\t\r\f\b\xc3\xbc", 11));
    CHECK(printed_as(gc_stack[base], PRINT_READABLE, "\"a\\\"b\\\\\\n\\t\\r\\f\\b\xc3\xbc\""));
    CHECK(printed_as(gc_stack[base], PRINT_RAW, "a\"b\\\n\t\r\f\b\xc3\xbc"));
    CHECK(printed_as(MK_CHAR('\n'), PRINT_READABLE, "\\newline"));
    CHECK(printed_as(MK_CHAR(' '), PRINT_READABLE, "\\space"));
    CHECK(printed_as(MK_CHAR(0xFC), PRINT_READABLE, "\\\xc3\xbc"));
    CHECK(printed_as(MK_CHAR('x'), PRINT_STR, "x") && printed_as(NIL, PRINT_STR, ""));
    cljn_gc_set(base + 1, cljn_vec_empty());
    cljn_gc_set(base + 1, cljn_conj(gc_stack[base + 1], gc_stack[base]));
    cljn_gc_set(base + 1, cljn_conj(gc_stack[base + 1], NIL));
    cljn_gc_set(base + 1, cljn_conj(gc_stack[base + 1], MK_CHAR('c')));
    CHECK(printed_as(gc_stack[base + 1], PRINT_STR,
                     "[\"a\\\"b\\\\\\n\\t\\r\\f\\b\xc3\xbc\" nil \\c]"));
    CHECK(printed_as(gc_stack[base + 1], PRINT_RAW, "[a\"b\\\n\t\r\f\b\xc3\xbc nil c]"));
    cljn_gc_leave(base);
    return 0;
}

/* Infinite repeat (#415): first is the value, rest is the sequence itself and it
 * is a seq; other host objects are not repeats. */
static int test_infinite_repeat_is_its_own_rest(void) {
    Value base = cljn_gc_enter(4);
    const char *fields[] = {"x"};
    Value r = host_object_from(base, "clojure.lang.Repeat", fields, 1);
    cljn_gc_set(base + 3, r);
    cljn_gc_force();
    CHECK(host_repeat_p(r) && !host_repeat_p(MK_FIX(1)));
    CHECK(cljn_first(r) == ((HostObject *)r)->slots[0]);
    CHECK(cljn_rest(r) == r && cljn_rest(cljn_rest(r)) == r);
    CHECK(cljn_seqp(r) == TRUEV && cljn_emptyp(r) == FALSEV);
    Value other = host_object_from(base, "clojure.lang.Repeatx", fields, 1);
    CHECK(!host_repeat_p(other) && cljn_seqp(other) == FALSEV);
    cljn_gc_leave(base);
    return 0;
}

/* Class hierarchy (#417): isa? over class names follows the generated parent
 * table transitively, every name descends from java.lang.Object, and the class
 * code separates array, hash and sorted maps and names the byte streams. */
static int test_class_hierarchy_isa_and_codes(void) {
    const char *array_map = "clojure.lang.PersistentArrayMap";
    CHECK(class_isa_text(array_map, strlen(array_map), "clojure.lang.APersistentMap", 27));
    CHECK(class_isa_text(array_map, strlen(array_map), "clojure.lang.Counted", 20));
    CHECK(class_isa_text(array_map, strlen(array_map), "java.util.Map", 13));
    CHECK(!class_isa_text(array_map, strlen(array_map), "clojure.lang.IPersistentVector", 30));
    CHECK(class_isa_text("clojure.lang.ISeq", 17, "java.lang.Object", 16));
    CHECK(!class_isa_text("clojure.lang.ISeq", 17, "clojure.lang.ISe", 16));
    CHECK(class_isa_text("java.lang.Long", 14, "java.lang.Number", 16));
    Value base = cljn_gc_enter(3);
    Value map = cljn_map_alloc(0);
    cljn_gc_set(base, map);
    CHECK(cljn_class_code(map) == MK_FIX(1006));
    for (int64_t i = 0; i < 9; i++) {
        map = cljn_map_assoc(map, MK_FIX(i), MK_FIX(i));
        cljn_gc_set(base, map);
    }
    CHECK(cljn_class_code(map) == MK_FIX(CLASS_CODE_HASH_MAP));
    CHECK(cljn_class_code(cljn_sorted_map_empty()) == MK_FIX(CLASS_CODE_TREE_MAP));
    CHECK(cljn_class_code(MK_FIX(1)) == MK_FIX(1000) && cljn_class_code(NIL) == MK_FIX(1010));
    Value child = cljn_sym("clojure.lang.PersistentVector", 29);
    cljn_gc_set(base + 1, child);
    Value ancestor = cljn_sym("java.util.List", 14);
    cljn_gc_set(base + 2, ancestor);
    CHECK(cljn_class_isa(child, ancestor) == TRUEV && cljn_class_isa(ancestor, child) == FALSEV);
    CHECK(cljn_class_isa(MK_FIX(1), ancestor) == FALSEV);
    /* java.io views (#413): byte streams report their classes. */
    const char *pushback = "java.io.PushbackInputStream";
    CHECK(class_isa_text(pushback, strlen(pushback), "java.io.InputStream", 19));
    CHECK(class_isa_text(pushback, strlen(pushback), "java.lang.AutoCloseable", 23));
    Value in = cljn_byte_input_stream(bytes_alloc(0));
    cljn_gc_set(base + 1, in);
    CHECK(cljn_class_code(in) == MK_FIX(CLASS_CODE_BYTES_INPUT));
    CHECK(cljn_class_code(cljn_byte_output_stream()) == MK_FIX(CLASS_CODE_BYTES_OUTPUT));
    CHECK(cljn_class_code(cljn_string_writer()) == cljn_type_key(cljn_string_writer()));
    cljn_gc_leave(base);
    return 0;
}

/* Embedded resources (#409): only a java.net.URL host object is a resource, and
 * `slurp` returns its content slot, the same string, without I/O. */
static int test_embedded_resource_slurps_its_content(void) {
    Value base = cljn_gc_enter(4);
    const char *fields[] = {"config.edn", "{:k 1}"};
    Value url = host_object_from(base, "java.net.URL", fields, 2);
    cljn_gc_set(base + 3, url);
    Value other = host_object_from(base, "java.net.URI", fields, 2);
    CHECK(host_url_p(url) && !host_url_p(other));
    CHECK(!host_url_p(MK_FIX(1)) && !host_url_p(cljn_host_object_slot(url, MK_FIX(1))));
    CHECK(host_class_p(other, "java.net.URI") && !host_class_p(other, "java.net.UR"));
    cljn_gc_force();
    CHECK(cljn_slurp(url) == cljn_host_object_slot(url, MK_FIX(1)));
    cljn_gc_leave(base);
    return 0;
}

/* AtomicLong (#326): a slot write replaces the value, which survives collection
 * and prints as str or #object. */
static int test_atomic_long_slot_writes(void) {
    Value base = cljn_gc_enter(4);
    Value counter = host_object_from(base, "java.util.concurrent.atomic.AtomicLong", NULL, 0);
    cljn_gc_set(base + 3, counter);
    CHECK(cljn_host_object_slot(counter, MK_FIX(0)) == NIL);
    CHECK(cljn_host_object_set(counter, MK_FIX(0), MK_FIX(41)) == MK_FIX(41));
    Value text = cljn_str_from("boxed", 5);
    cljn_gc_set(base + 2, text);
    CHECK(cljn_host_object_set(counter, MK_FIX(1), text) == text);
    cljn_gc_set(base + 2, NIL);
    cljn_gc_force();
    CHECK(cljn_host_object_slot(counter, MK_FIX(0)) == MK_FIX(41));
    CHECK(memcmp(((Str *)cljn_host_object_slot(counter, MK_FIX(1)))->data, "boxed", 5) == 0);
    CHECK(printed_as(counter, 1, "41"));
    CHECK(printed_as(counter, 0, "#object[java.util.concurrent.atomic.AtomicLong \"41\"]"));
    cljn_gc_leave(base);
    return 0;
}

/* identical? (#349): immediates and equal keywords are identical; distinct
 * objects with equal contents are not. */
static int test_identity_of_values(void) {
    Value base = cljn_gc_enter(4);
    CHECK(cljn_identical(MK_FIX(7), MK_FIX(7)) == TRUEV);
    CHECK(cljn_identical(NIL, FALSEV) == FALSEV);
    CHECK(cljn_identical(MK_CHAR('a'), MK_CHAR('a')) == TRUEV);
    /* GC: each object is rooted before the next allocation; the collector does
     * not move objects, so the C locals stay valid. */
    Value k1 = cljn_kw("k", 1);
    cljn_gc_set(base + 0, k1);
    Value k2 = cljn_kw("k", 1);
    cljn_gc_set(base + 1, k2);
    Value s1 = cljn_str_from("s", 1);
    cljn_gc_set(base + 2, s1);
    Value s2 = cljn_str_from("s", 1);
    cljn_gc_set(base + 3, s2);
    CHECK(cljn_identical(k1, k2) == TRUEV);
    CHECK(cljn_identical(s1, s2) == FALSEV);
    CHECK(cljn_identical(s1, s1) == TRUEV);
    CHECK(cljn_identical(k1, s1) == FALSEV);
    cljn_gc_leave(base);
    return 0;
}

/* Thread (#358): str gives its toString text, print the #object form. */
static int test_thread_prints_as_object(void) {
    Value base = cljn_gc_enter(4);
    const char *slots[] = {"Thread[#1,main,5,main]", "main"};
    Value thread = host_object_from(base, "java.lang.Thread", slots, 2);
    cljn_gc_set(base + 3, thread);
    CHECK(printed_as(thread, 1, "Thread[#1,main,5,main]"));
    CHECK(printed_as(thread, 0, "#object[java.lang.Thread \"Thread[#1,main,5,main]\"]"));
    cljn_gc_leave(base);
    return 0;
}

/* PersistentQueue (#363): conj appends without changing the original queue; the
 * sequence primitives read the item vector, which survives collection. */
static int test_persistent_queue_conj_and_seq(void) {
    Value base = cljn_gc_enter(6);
    Value empty = host_object_from(base, "clojure.lang.PersistentQueue", NULL, 0);
    cljn_gc_set(base + 3, empty);
    ((HostObject *)empty)->slots[0] = cljn_vec_empty();
    CHECK(cljn_emptyp(empty) == TRUEV && cljn_count(empty) == MK_FIX(0));
    CHECK(cljn_first(empty) == NIL);
    Value one = cljn_conj(empty, MK_FIX(1));
    cljn_gc_set(base + 4, one);
    Value two = cljn_conj(one, MK_FIX(2));
    cljn_gc_set(base + 5, two);
    cljn_gc_force();
    CHECK(cljn_count(empty) == MK_FIX(0) && cljn_count(one) == MK_FIX(1));
    CHECK(cljn_count(two) == MK_FIX(2) && cljn_emptyp(two) == FALSEV);
    CHECK(cljn_first(two) == MK_FIX(1) && cljn_first(cljn_rest(two)) == MK_FIX(2));
    CHECK(cljn_host_object_class(two) == cljn_host_object_class(empty));
    CHECK(printed_as(two, 1, "clojure.lang.PersistentQueue"));
    CHECK(printed_as(two, 0,
                     "#object[clojure.lang.PersistentQueue \"clojure.lang.PersistentQueue\"]"));
    cljn_gc_leave(base);
    return 0;
}

/* Var (#366): str and print both give #'ns/name from the name symbol slot. */
static int test_var_prints_its_qualified_name(void) {
    Value base = cljn_gc_enter(4);
    Value var = host_object_from(base, "clojure.lang.Var", NULL, 0);
    cljn_gc_set(base + 3, var);
    ((HostObject *)var)->slots[0] = cljn_sym("a.b/x", 5);
    CHECK(printed_as(var, 1, "#'a.b/x"));
    CHECK(printed_as(var, 0, "#'a.b/x"));
    cljn_gc_leave(base);
    return 0;
}

/* NaN and the infinities print as the JVM printer does (#471). */
static int test_special_doubles_print_like_the_jvm(void) {
    double inf = 1e308 * 10.0;
    const double cases[] = {inf - inf, inf, -inf, 2.5};
    const char *expected[] = {"##NaN", "##Inf", "##-Inf", NULL};
    for (size_t i = 0; i < 4; i++) {
        SB b;
        sb_init(&b);
        int special = write_special_double(&b, cases[i]);
        CHECK(special == (expected[i] != NULL));
        if (expected[i] != NULL) {
            CHECK(b.len == strlen(expected[i]) && memcmp(b.p, expected[i], b.len) == 0);
        }
        free(b.p);
    }
    return 0;
}

int main(void) {
    CHECK(test_tagged_values_and_truthiness() == 0);
    CHECK(test_shadow_stack_frames() == 0);
    CHECK(test_allocator_reuses_swept_small_objects() == 0);
    CHECK(test_string_buffer_appends_blocks() == 0);
    CHECK(test_http_serialize_allocates_only_its_result() == 0);
    CHECK(test_http_response_render_has_exact_size() == 0);
    CHECK(test_gc_budget_is_spent_by_objects_or_bytes() == 0);
    CHECK(test_large_garbage_triggers_collection_by_bytes() == 0);
    CHECK(test_gc_marks_cycles_and_reclaims_them() == 0);
    CHECK(test_vector_trie_boundaries_and_persistence() == 0);
    CHECK(test_hamt_promotion_update_and_demotion() == 0);
    CHECK(test_sorted_map_llrb_invariants() == 0);
    CHECK(test_exception_unwind_restores_runtime_state() == 0);
    CHECK(test_string_utf16_units() == 0);
    CHECK(test_listener_queues_more_than_sixteen_handshakes() == 0);
    CHECK(test_server_reuses_request_buffer() == 0);
    CHECK(test_server_open_collects_startup_garbage() == 0);
    CHECK(test_const_cache_keeps_sparse_registered_constants() == 0);
    CHECK(test_server_read_error_keeps_request_buffer() == 0);
    CHECK(test_server_open_host_binds_the_requested_address() == 0);
    CHECK(test_http_response_multi_value_headers() == 0);
    CHECK(test_http_response_rejects_invalid_multi_value_headers() == 0);
    CHECK(test_process_stop_handler_records_signals() == 0);
    CHECK(test_collected_keywords_release_their_text() == 0);
    CHECK(test_string_builder_appends_and_grows() == 0);
    CHECK(test_throwing_catch_runs_finally() == 0);
    CHECK(test_host_objects_keep_slots_and_print() == 0);
    CHECK(test_embedded_resource_slurps_its_content() == 0);
    CHECK(test_infinite_repeat_is_its_own_rest() == 0);
    CHECK(test_class_hierarchy_isa_and_codes() == 0);
    CHECK(test_print_modes_quote_strings_and_name_chars() == 0);
    CHECK(test_atomic_long_slot_writes() == 0);
    CHECK(test_identity_of_values() == 0);
    CHECK(test_thread_prints_as_object() == 0);
    CHECK(test_persistent_queue_conj_and_seq() == 0);
    CHECK(test_var_prints_its_qualified_name() == 0);
    CHECK(test_special_doubles_print_like_the_jvm() == 0);
    puts("runtime C unit tests: ok");
    return 0;
}
