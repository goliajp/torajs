#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

int main(int argc, char **argv) {
    (void)argc;
    const char *prefix = "  Hello42 word  ";
    const char *tail = argv[2];
    size_t prefix_len = strlen(prefix);
    size_t tail_len = strlen(tail);
    int64_t total = 0;
    int64_t n = strtoll(argv[1], NULL, 10);
    for (int64_t i = 0; i < n; i++) {
        /* prefix + tail builds a fresh string of exactly the combined length */
        size_t len = prefix_len + tail_len;
        char *s = malloc(len);
        memcpy(s, prefix, prefix_len);
        memcpy(s + prefix_len, tail, tail_len);
        // mirrors main.rs: black_box keeps the allocation
        __asm__ volatile("" : "+r"(s) : : "memory");
        total = total + (int64_t)len;
        free(s);
    }
    printf("%" PRId64 "\n", total);
    return 0;
}
