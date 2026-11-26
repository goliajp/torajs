#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

typedef struct {
    int64_t v;
} Obj;

/* clang is free to inline the callback, as rustc does the closure */
static void for_each(Obj **xs, size_t len, void (*f)(void *, const Obj *), void *env) {
    for (size_t i = 0; i < len; i++) {
        f(env, xs[i]);
    }
}

static void add_v(void *env, const Obj *e) {
    int64_t *total = env;
    *total = *total + e->v;
}

int main(int argc, char **argv) {
    (void)argc;
    int64_t n = strtoll(argv[1], NULL, 10);
    /* each element is its own heap object, as each { v } is in main.ts */
    Obj **xs = malloc((size_t)n * sizeof(Obj *));
    for (int64_t i = 0; i < n; i++) {
        xs[i] = malloc(sizeof(Obj));
        xs[i]->v = i % 100;
    }
    int64_t total = 0;
    for_each(xs, (size_t)n, add_v, &total);
    printf("%" PRId64 " %" PRId64 "\n", total, n);
    for (int64_t i = 0; i < n; i++) {
        free(xs[i]);
    }
    free(xs);
    return 0;
}
