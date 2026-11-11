#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>

typedef void (*TimerFn)(int64_t arg);

/* nothing holds a timer after it is set, so the heap keeps them by value */
typedef struct {
    uint64_t when;
    uint64_t seq;
    TimerFn fn;
    int64_t arg;
} Timer;

static Timer *heap;
static size_t heap_len, heap_cap;
static uint64_t next_seq;

static uint64_t now_ms(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (uint64_t)ts.tv_sec * 1000 + (uint64_t)ts.tv_nsec / 1000000;
}

static int before(const Timer *a, const Timer *b) {
    return a->when < b->when || (a->when == b->when && a->seq < b->seq);
}

static void set_timeout(TimerFn fn, uint64_t delay, int64_t arg) {
    if (heap_len == heap_cap) {
        heap_cap = heap_cap == 0 ? 64 : heap_cap * 2;
        heap = realloc(heap, heap_cap * sizeof(Timer));
    }
    Timer t = {now_ms() + delay, next_seq++, fn, arg};
    size_t i = heap_len++;
    while (i > 0) {
        size_t parent = (i - 1) / 2;
        if (!before(&t, &heap[parent])) {
            break;
        }
        heap[i] = heap[parent];
        i = parent;
    }
    heap[i] = t;
}

static Timer pop_min(void) {
    Timer top = heap[0];
    Timer last = heap[--heap_len];
    size_t i = 0;
    for (;;) {
        size_t c = 2 * i + 1;
        if (c >= heap_len) {
            break;
        }
        if (c + 1 < heap_len && before(&heap[c + 1], &heap[c])) {
            c++;
        }
        if (!before(&heap[c], &last)) {
            break;
        }
        heap[i] = heap[c];
        i = c;
    }
    if (heap_len > 0) {
        heap[i] = last;
    }
    return top;
}

/* the loop: run the earliest timer once due, sleeping until it is */
static void run_timers(void) {
    while (heap_len > 0) {
        uint64_t now = now_ms();
        if (heap[0].when > now) {
            uint64_t ms = heap[0].when - now;
            struct timespec ts = {(time_t)(ms / 1000), (long)(ms % 1000) * 1000000};
            nanosleep(&ts, NULL);
            continue;
        }
        Timer t = pop_min();
        t.fn(t.arg);
    }
}

static int64_t n, total, fired;

static void fire(int64_t i) {
    total = total + i;
    fired = fired + 1;
    if (fired == n) {
        printf("%" PRId64 "\n", total);
    }
}

int main(int argc, char **argv) {
    (void)argc;
    n = strtoll(argv[1], NULL, 10);
    for (int64_t i = 0; i < n; i = i + 1) {
        set_timeout(fire, 1 + (uint64_t)((i * 7919) % 4), i);
    }
    run_timers();
    free(heap);
    return 0;
}
