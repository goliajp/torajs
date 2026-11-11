#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

typedef void (*ImmFn)(int64_t arg);

typedef struct {
    ImmFn fn;
    int64_t arg;
} Immediate;

/* the fifo immediate queue, a power-of-two ring */
static Immediate *queue;
static size_t queue_cap, queue_head, queue_len;

static void set_immediate(ImmFn fn, int64_t arg) {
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
    queue[(queue_head + queue_len) & (queue_cap - 1)] = (Immediate){fn, arg};
    queue_len++;
}

/* each turn runs the immediates queued before it began */
static void run_immediates(void) {
    while (queue_len > 0) {
        for (size_t turn = queue_len; turn > 0; turn--) {
            Immediate im = queue[queue_head];
            queue_head = (queue_head + 1) & (queue_cap - 1);
            queue_len--;
            im.fn(im.arg);
        }
    }
}

static int64_t n, total;

static void step(int64_t i) {
    total = total + i;
    if (i + 1 < n) {
        set_immediate(step, i + 1);
    } else {
        printf("%" PRId64 "\n", total);
    }
}

int main(int argc, char **argv) {
    (void)argc;
    n = strtoll(argv[1], NULL, 10);
    set_immediate(step, 0);
    run_immediates();
    free(queue);
    return 0;
}
