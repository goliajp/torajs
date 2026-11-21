#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

/* a callback is a function plus the environment it closes over */
typedef void (*ImmFn)(void *env, int64_t arg);

typedef struct {
    ImmFn fn;
    void *env;
    int64_t arg;
} Immediate;

/* the fifo immediate queue, a power-of-two ring */
static Immediate *queue;
static size_t queue_cap, queue_head, queue_len;

static void set_immediate(ImmFn fn, void *env, int64_t arg) {
    if (queue_len == queue_cap) {
        size_t cap = queue_cap == 0 ? 16 : queue_cap * 2;
        Immediate *next = malloc(cap * sizeof(Immediate));
        for (size_t k = 0; k < queue_len; k++) {
            next[k] = queue[(queue_head + k) & (queue_cap - 1)];
        }
        free(queue);
        queue = next;
        queue_cap = cap;
        queue_head = 0;
    }
    queue[(queue_head + queue_len) & (queue_cap - 1)] = (Immediate){fn, env, arg};
    queue_len++;
}

/* each turn runs the immediates queued before it began */
static void run_immediates(void) {
    while (queue_len > 0) {
        for (size_t turn = queue_len; turn > 0; turn--) {
            Immediate im = queue[queue_head];
            queue_head = (queue_head + 1) & (queue_cap - 1);
            queue_len--;
            im.fn(im.env, im.arg);
        }
    }
}

/* the scope of chain that step closes over */
typedef struct {
    int64_t n;
    int64_t total;
} ChainEnv;

static void step(void *env, int64_t i) {
    ChainEnv *e = env;
    e->total = e->total + i;
    if (i + 1 < e->n) {
        set_immediate(step, e, i + 1);
    } else {
        printf("%" PRId64 "\n", e->total);
    }
}

static ChainEnv *chain(int64_t n) {
    ChainEnv *e = malloc(sizeof(ChainEnv));
    e->n = n;
    e->total = 0;
    set_immediate(step, e, 0);
    return e;
}

int main(int argc, char **argv) {
    (void)argc;
    ChainEnv *e = chain(strtoll(argv[1], NULL, 10));
    run_immediates();
    free(e);
    free(queue);
    return 0;
}
