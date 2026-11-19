#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

enum tag { TAG_HOLE, TAG_INT, TAG_NULL, TAG_UNDEFINED };

struct elem {
    int64_t v;
    enum tag tag;
};

int main(int argc, char **argv) {
    (void)argc;
    int64_t n = strtoll(argv[1], NULL, 10);
    int64_t pool = strtoll(argv[2], NULL, 10);
    struct elem *arr = calloc((size_t)pool, sizeof(struct elem));
    for (int64_t j = 0; j < pool; j++) {
        if (j % 13 == 0) {
            continue;
        }
        if (j % 5 == 0) {
            arr[j].tag = TAG_NULL;
        } else if (j % 11 == 0) {
            arr[j].tag = TAG_UNDEFINED;
        } else {
            arr[j].tag = TAG_INT;
            arr[j].v = j;
        }
    }
    int64_t total = 0;
    for (int64_t i = 0; i < n; i++) {
        struct elem x = arr[i % pool];
        switch (x.tag) {
        case TAG_INT:
            total = total + x.v;
            break;
        case TAG_NULL:
            total = total + 0;
            break;
        case TAG_UNDEFINED:
        case TAG_HOLE:
            break;
        }
    }
    printf("%" PRId64 "\n", total);
    free(arr);
    return 0;
}
