#include <inttypes.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

typedef struct {
    int64_t v;
} Obj;

static bool is_neg(const Obj *e) {
    return e->v < 0;
}

/* clang is free to inline the predicate, as rustc does */
static bool some(Obj **xs, size_t len, bool (*f)(const Obj *)) {
    for (size_t i = 0; i < len; i++) {
        if (f(xs[i])) {
            return true;
        }
    }
    return false;
}

int main(int argc, char **argv) {
    (void)argc;
    int64_t n = strtoll(argv[1], NULL, 10);
    /* each element is its own heap object, as each { v } is in main.ts */
    Obj **xs = malloc((size_t)n * sizeof(Obj *));
    for (int64_t i = 0; i < n - 1; i++) {
        xs[i] = malloc(sizeof(Obj));
        xs[i]->v = i % 100;
    }
    xs[n - 1] = malloc(sizeof(Obj));
    xs[n - 1]->v = -1;
    bool found = some(xs, (size_t)n, is_neg);
    printf("%s %" PRId64 "\n", found ? "true" : "false", n);
    for (int64_t i = 0; i < n; i++) {
        free(xs[i]);
    }
    free(xs);
    return 0;
}
