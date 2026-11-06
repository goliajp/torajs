#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

struct fail {
    char *message;
};

/* the error travels back as a return value: one heap object and one heap
   message per trial, both freed by the catcher */
static struct fail *raise_fail(int64_t i) {
    char buf[32];
    int len = snprintf(buf, sizeof buf, "err%" PRId64, i);
    struct fail *f = malloc(sizeof *f);
    f->message = malloc((size_t)len + 1);
    memcpy(f->message, buf, (size_t)len + 1);
    return f;
}

static int64_t trial(int64_t i) {
    struct fail *f = raise_fail(i);
    int64_t len = (int64_t)strlen(f->message);
    free(f->message);
    free(f);
    return len;
}

int main(int argc, char **argv) {
    (void)argc;
    int64_t n = strtoll(argv[1], NULL, 10);
    int64_t total = 0;
    for (int64_t i = 0; i < n; i++) {
        total = total + trial(i);
    }
    printf("%" PRId64 "\n", total);
    return 0;
}
