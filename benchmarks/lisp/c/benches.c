/* C (-O2) versions of the lisp-bench programs (#1158): the same algorithms
 * and floating-point operation order as the Clojure and Common Lisp
 * versions, so every program prints the same text. `deriv`, `hof`, `hmap`
 * and `record` have no C version. Usage: c-bench NAME. */
#include <math.h>
#include <setjmp.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static long fib(long n) { return n < 2 ? n : fib(n - 1) + fib(n - 2); }
static long tak(long x, long y, long z) {
    return !(y < x) ? z : tak(tak(x - 1, y, z), tak(y - 1, z, x), tak(z - 1, x, y));
}
static long mandel(double cr, double ci) {
    double zr = 0, zi = 0;
    long k = 0;
    for (;;) {
        if (k >= 200 || zr * zr + zi * zi > 4.0) return k;
        double t = zr * zr - zi * zi + cr;
        zi = 2.0 * zr * zi + ci;
        zr = t;
        k++;
    }
}
typedef struct C { long v; struct C *n; } C;

/* TAKL: lists are linked cells, shared and never freed. */
static C *listn(long n) {
    if (n == 0) return NULL;
    C *c = malloc(sizeof *c);
    c->v = n;
    c->n = listn(n - 1);
    return c;
}
static int shorterp(C *x, C *y) {
    while (y) {
        if (!x) return 1;
        x = x->n;
        y = y->n;
    }
    return 0;
}
static C *mas(C *x, C *y, C *z) {
    if (!shorterp(y, x)) return z;
    return mas(mas(x->n, y, z), mas(y->n, z, x), mas(z->n, x, y));
}
static long length(C *l) { long n = 0; for (; l; l = l->n) n++; return n; }

/* CTAK: every result returns through longjmp to the innermost catch. */
static jmp_buf *catcher;
static long thrown;
static long ctak_aux(long x, long y, long z);
static long ctak_catch(long x, long y, long z) {
    jmp_buf here, *outer = catcher;
    catcher = &here;
    if (setjmp(here)) { catcher = outer; return thrown; }
    long v = ctak_aux(x, y, z);
    catcher = outer;
    return v;
}
static long ctak_aux(long x, long y, long z) {
    if (!(y < x)) { thrown = z; longjmp(*catcher, 1); }
    return ctak_aux(ctak_catch(x - 1, y, z), ctak_catch(y - 1, z, x), ctak_catch(z - 1, x, y));
}

static double fibfp(double n) { return n < 2.0 ? n : fibfp(n - 1.0) + fibfp(n - 2.0); }

static long lcg(long s) { return (s * 1103515245 + 12345) % 2147483648L; }

typedef struct { double x, y, z, vx, vy, vz, m; } Body;
#define SOLAR_MASS (4.0 * M_PI * M_PI)
#define DAYS_PER_YEAR 365.24
static Body mk(double x, double y, double z, double vx, double vy, double vz, double m) {
    Body b = {x, y, z, vx * DAYS_PER_YEAR, vy * DAYS_PER_YEAR, vz * DAYS_PER_YEAR, m * SOLAR_MASS};
    return b;
}
static double energy(Body *bs, int n) {
    double e = 0.0;
    for (int i = 0; i < n; i++) {
        Body *b = &bs[i];
        e = e + 0.5 * b->m * (b->vx * b->vx + b->vy * b->vy + b->vz * b->vz);
        for (int j = i + 1; j < n; j++) {
            Body *c = &bs[j];
            double dx = b->x - c->x, dy = b->y - c->y, dz = b->z - c->z;
            e = e - b->m * c->m / sqrt(dx * dx + dy * dy + dz * dz);
        }
    }
    return e;
}
static void advance(Body *bs, int n, double dt) {
    for (int i = 0; i < n; i++)
        for (int j = i + 1; j < n; j++) {
            Body *b = &bs[i], *c = &bs[j];
            double dx = b->x - c->x, dy = b->y - c->y, dz = b->z - c->z;
            double d2 = dx * dx + dy * dy + dz * dz;
            double mag = dt / (d2 * sqrt(d2));
            b->vx = b->vx - dx * c->m * mag; b->vy = b->vy - dy * c->m * mag; b->vz = b->vz - dz * c->m * mag;
            c->vx = c->vx + dx * b->m * mag; c->vy = c->vy + dy * b->m * mag; c->vz = c->vz + dz * b->m * mag;
        }
    for (int i = 0; i < n; i++) {
        bs[i].x = bs[i].x + dt * bs[i].vx; bs[i].y = bs[i].y + dt * bs[i].vy; bs[i].z = bs[i].z + dt * bs[i].vz;
    }
}
static void nbody(void) {
    Body bs[5] = {
        mk(0, 0, 0, 0, 0, 0, 1.0),
        mk(4.84143144246472090e+00, -1.16032004402742839e+00, -1.03622044471123109e-01,
           1.66007664274403694e-03, 7.69901118419740425e-03, -6.90460016972063023e-05, 9.54791938424326609e-04),
        mk(8.34336671824457987e+00, 4.12479856412430479e+00, -4.03523417114321381e-01,
           -2.76742510726862411e-03, 4.99852801234917238e-03, 2.30417297573763929e-05, 2.85885980666130812e-04),
        mk(1.28943695621391310e+01, -1.51111514016986312e+01, -2.23307578892655734e-01,
           2.96460137564761618e-03, 2.37847173959480950e-03, -2.96589568540237556e-05, 4.36624404335156298e-05),
        mk(1.53796971148509165e+01, -2.59193146099879641e+01, 1.79258772950371181e-01,
           2.68067772490389322e-03, 1.62824170038242295e-03, -9.51592254519715870e-05, 5.15138902046611451e-05)};
    double px = bs[0].vx * bs[0].m, py = bs[0].vy * bs[0].m, pz = bs[0].vz * bs[0].m;
    for (int i = 1; i < 5; i++) { px += bs[i].vx * bs[i].m; py += bs[i].vy * bs[i].m; pz += bs[i].vz * bs[i].m; }
    bs[0].vx = -px / SOLAR_MASS; bs[0].vy = -py / SOLAR_MASS; bs[0].vz = -pz / SOLAR_MASS;
    printf("%.9f\n", energy(bs, 5));
    for (int i = 0; i < 100000; i++) advance(bs, 5, 0.01);
    printf("%.9f\n", energy(bs, 5));
}

static double sn_a(long i, long j) { return 1.0 / (double)((i + j) * (i + j + 1) / 2 + i + 1); }
static void mul_av(const double *v, double *r, int n, int transpose) {
    for (int i = 0; i < n; i++) {
        double s = (transpose ? sn_a(0, i) : sn_a(i, 0)) * v[0];
        for (int j = 1; j < n; j++) s = s + (transpose ? sn_a(j, i) : sn_a(i, j)) * v[j];
        r[i] = s;
    }
}
static void spectral_norm(void) {
    enum { N = 250 };
    double u[N], v[N], t[N];
    for (int i = 0; i < N; i++) u[i] = 1.0;
    for (int k = 0; k < 10; k++) {
        mul_av(u, t, N, 0); mul_av(t, v, N, 1);
        mul_av(v, t, N, 0); mul_av(t, u, N, 1);
    }
    double vbv = u[0] * v[0], vv = v[0] * v[0];
    for (int i = 1; i < N; i++) { vbv += u[i] * v[i]; vv += v[i] * v[i]; }
    printf("%.9f\n", sqrt(vbv / vv));
}

typedef struct T { struct T *l, *r; } T;
static T *make_tree(int d) {
    T *t = malloc(sizeof *t);
    t->l = d ? make_tree(d - 1) : NULL;
    t->r = d ? make_tree(d - 1) : NULL;
    return t;
}
static long check_tree(T *t) { return t->l ? 1 + check_tree(t->l) + check_tree(t->r) : 1; }
static void free_tree(T *t) { if (t->l) { free_tree(t->l); free_tree(t->r); } free(t); }
static void binary_trees(void) {
    int max_depth = 16, min_depth = 4;
    T *s = make_tree(max_depth + 1);
    printf("%ld\n", check_tree(s));
    free_tree(s);
    T *long_lived = make_tree(max_depth);
    for (int d = min_depth; d <= max_depth; d += 2) {
        long iters = 1L << (max_depth - d + min_depth), acc = 0;
        for (long i = 0; i < iters; i++) { T *t = make_tree(d); acc += check_tree(t); free_tree(t); }
        printf("%ld %ld\n", iters, acc);
    }
    printf("%ld\n", check_tree(long_lived));
}

static void fannkuch(void) {
    enum { N = 9 };
    int perm[N], count[N], p[N], sign = 1;
    long checksum = 0, maxf = 0;
    for (int i = 0; i < N; i++) { perm[i] = i; count[i] = i + 1; }
    for (;;) {
        memcpy(p, perm, sizeof p);
        long f = 0;
        for (int k = p[0]; k != 0; k = p[0]) {
            for (int i = 0, j = k; i < j; i++, j--) { int t = p[i]; p[i] = p[j]; p[j] = t; }
            f++;
        }
        checksum += sign * f;
        if (f > maxf) maxf = f;
        int r = 1;
        for (;;) {
            if (r == N) { printf("%ld\n%ld\n", checksum, maxf); return; }
            int p0 = perm[0];
            for (int i = 0; i < r; i++) perm[i] = perm[i + 1];
            perm[r] = p0;
            int c = count[r] - 1;
            if (c > 0) { count[r] = c; break; }
            count[r] = r + 1;
            r++;
        }
        sign = -sign;
    }
}

static long string_build(void) {
    long acc = 0;
    char *buf = malloc(1 << 20);
    for (int r = 0; r < 20; r++) {
        long len = 0;
        for (int i = 0; i < 50000; i++) len += sprintf(buf + len, i ? ",%d" : "%d", i);
        acc += len;
    }
    free(buf);
    return acc;
}

int main(int argc, char **argv) {
    const char *b = argc > 1 ? argv[1] : "";
    long acc = 0;
    if (!strcmp(b, "fib")) acc = fib(32);
    else if (!strcmp(b, "tak")) for (int i = 0; i < 40; i++) acc += tak(18, 12, 6);
    else if (!strcmp(b, "loop")) for (long i = 0; i < 200000000; i++) acc += i & 7;
    else if (!strcmp(b, "float"))
        for (int y = 0; y < 300; y++)
            for (int x = 0; x < 300; x++) acc += mandel(3.0 * x / 300.0 - 2.0, 2.0 * y / 300.0 - 1.0);
    else if (!strcmp(b, "cons"))
        for (int r = 0; r < 100; r++) {
            C *l = 0;
            for (long i = 0; i < 100000; i++) { C *c = malloc(sizeof *c); c->v = i; c->n = l; l = c; }
            while (l) { acc += l->v; C *n = l->n; free(l); l = n; }
        }
    else if (!strcmp(b, "vec"))
        for (int r = 0; r < 50; r++) {
            long cap = 16, n = 0, *v = malloc(cap * 8);
            for (long i = 0; i < 100000; i++) { if (n == cap) v = realloc(v, (cap *= 2) * 8); v[n++] = i; }
            for (long i = 0; i < n; i++) acc += v[i];
            free(v);
        }
    else if (!strcmp(b, "takl")) {
        C *a = listn(18), *y = listn(12), *z = listn(6);
        for (int i = 0; i < 20; i++) acc += length(mas(a, y, z));
    } else if (!strcmp(b, "ctak")) for (int i = 0; i < 40; i++) acc += ctak_catch(18, 12, 6);
    else if (!strcmp(b, "fibfp")) acc = (long)fibfp(32.0);
    else if (!strcmp(b, "destructive")) {
        long v[1000];
        for (int i = 0; i < 1000; i++) v[i] = i;
        for (int r = 0; r < 5000; r++)
            for (int i = 0; i < 1000; i++) v[i] = (v[i] + v[(i * 7) % 1000]) % 1000003;
        for (int i = 0; i < 1000; i++) acc += v[i];
    } else if (!strcmp(b, "browse")) {
        static long props[1000][8];
        long s = 42;
        for (int i = 0; i < 1000; i++) {
            for (int k = 0; k < 8; k++) { s = lcg(s); props[i][k] = (s / 65536) % 16; }
            s = lcg(s);
        }
        for (int r = 0; r < 200; r++)
            for (int i = 0; i < 1000; i++)
                for (int st = 0; st <= 6; st++)
                    if (props[i][st] == r % 16 && props[i][st + 1] == (r * 3) % 16) { acc++; break; }
    } else if (!strcmp(b, "nbody")) { nbody(); return 0; }
    else if (!strcmp(b, "spectral-norm")) { spectral_norm(); return 0; }
    else if (!strcmp(b, "binary-trees")) { binary_trees(); return 0; }
    else if (!strcmp(b, "fannkuch")) { fannkuch(); return 0; }
    else if (!strcmp(b, "string-build")) acc = string_build();
    else { fprintf(stderr, "c-bench: programa desconhecido: %s\n", b); return 2; }
    printf("%ld\n", acc);
    return 0;
}
