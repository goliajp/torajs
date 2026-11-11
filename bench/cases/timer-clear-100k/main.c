#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>

typedef void (*TimerFn)(int64_t arg);

/* the timers live in one arena and a handle is an index into it; the heap
   holds handles, and each timer records its heap slot so a clear removes
   it from the middle */
typedef struct {
    uint64_t when;
    uint64_t seq;
    TimerFn fn;
    int64_t arg;
    size_t slot;
} Timer;

static Timer *timers;
static size_t timers_len, timers_cap;
static size_t *heap;
static size_t heap_len, heap_cap;

static uint64_t now_ms(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (uint64_t)ts.tv_sec * 1000 + (uint64_t)ts.tv_nsec / 1000000;
}

static int before(size_t a, size_t b) {
    const Timer *x = &timers[a], *y = &timers[b];
    return x->when < y->when || (x->when == y->when && x->seq < y->seq);
}

static void place(size_t i, size_t h) {
    heap[i] = h;
    timers[h].slot = i;
}

static void sift_up(size_t i, size_t h) {
    while (i > 0) {
        size_t parent = (i - 1) / 2;
        if (!before(h, heap[parent])) {
            break;
        }
        place(i, heap[parent]);
        i = parent;
    }
    place(i, h);
}

static void sift_down(size_t i, size_t h) {
    for (;;) {
        size_t c = 2 * i + 1;
        if (c >= heap_len) {
            break;
        }
        if (c + 1 < heap_len && before(heap[c + 1], heap[c])) {
            c++;
        }
        if (!before(heap[c], h)) {
            break;
        }
        place(i, heap[c]);
        i = c;
    }
    place(i, h);
}

static void heap_remove(size_t i) {
    size_t last = heap[--heap_len];
    if (i == heap_len) {
        return;
    }
    if (i > 0 && before(last, heap[(i - 1) / 2])) {
        sift_up(i, last);
    } else {
        sift_down(i, last);
    }
}

static size_t set_timeout(TimerFn fn, uint64_t delay, int64_t arg) {
    if (timers_len == timers_cap) {
        timers_cap = timers_cap == 0 ? 64 : timers_cap * 2;
        timers = realloc(timers, timers_cap * sizeof(Timer));
    }
    if (heap_len == heap_cap) {
        heap_cap = heap_cap == 0 ? 64 : heap_cap * 2;
        heap = realloc(heap, heap_cap * sizeof(size_t));
    }
    size_t h = timers_len++;
    timers[h] = (Timer){now_ms() + delay, h, fn, arg, 0};
    heap_len++;
    sift_up(heap_len - 1, h);
    return h;
}

static void clear_timeout(size_t h) {
    heap_remove(timers[h].slot);
}

/* the loop: run the earliest timer once due, sleeping until it is */
static void run_timers(void) {
    while (heap_len > 0) {
        size_t h = heap[0];
        uint64_t now = now_ms();
        if (timers[h].when > now) {
            uint64_t ms = timers[h].when - now;
            struct timespec ts = {(time_t)(ms / 1000), (long)(ms % 1000) * 1000000};
            nanosleep(&ts, NULL);
            continue;
        }
        heap_remove(0);
        timers[h].fn(timers[h].arg);
    }
}

static int64_t n, total, fired;

static void fire(int64_t i) {
    total = total + i;
    fired = fired + 1;
    if (fired == n / 2) {
        printf("%" PRId64 "\n", total);
    }
}

int main(int argc, char **argv) {
    (void)argc;
    n = strtoll(argv[1], NULL, 10);
    size_t *handles = malloc((size_t)n * sizeof(size_t));
    for (int64_t i = 0; i < n; i = i + 1) {
        handles[i] = set_timeout(fire, 1 + (uint64_t)(i % 4), i);
    }
    for (int64_t i = 0; i < n; i = i + 2) {
        clear_timeout(handles[i]);
    }
    run_timers();
    free(handles);
    free(heap);
    free(timers);
    return 0;
}
