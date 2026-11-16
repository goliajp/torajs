#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

/* the captured, written binding: a refcounted heap cell */
typedef struct {
    int64_t rc;
    int64_t value;
} Cell;

/* the closure: an env holding the cell, called through a pointer */
typedef struct Counter {
    int64_t (*call)(struct Counter *);
    Cell *c;
    int64_t step;
} Counter;

static int64_t counter_call(Counter *k) {
    k->c->value += k->step;
    return k->c->value;
}

__attribute__((noinline))
static Counter *make_counter(int64_t start, int64_t step) {
    Cell *c = malloc(sizeof(Cell));
    c->rc = 1;
    c->value = start;
    Counter *k = malloc(sizeof(Counter));
    k->call = counter_call;
    k->c = c;
    k->c->rc += 1;
    k->step = step;
    /* the declaring frame releases its reference on return */
    c->rc -= 1;
    return k;
}

static void counter_drop(Counter *k) {
    if (--k->c->rc == 0) free(k->c);
    free(k);
}

int main(int argc, char **argv) {
    (void)argc;
    int64_t n = strtoll(argv[1], NULL, 10);
    int64_t step = strtoll(argv[2], NULL, 10);
    int64_t total = 0;
    for (int64_t i = 0; i < n; i++) {
        Counter *volatile inc = make_counter(i, step);
        inc->call(inc);
        total += inc->call(inc);
        counter_drop(inc);
    }
    printf("%" PRId64 "\n", total);
    return 0;
}
