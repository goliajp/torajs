// fixed_entropy.dylib — inserted (DYLD_INSERT_LIBRARIES) by `bench-harness run --instr-only`: in
// its single-build form into `tr build`, the built program and `tr run`; with `--side` into
// `tr run` only. The libc and CommonCrypto randomness calls answer one fixed byte stream, so std's
// HashMap keys in the compiler, and with them the order hash tables are walked in, are the same on
// every run. The torajs runtime takes its entropy by a raw getentropy syscall, which no
// interposing reaches: a program's own randomness (Math.random) is not fixed by this library.
// Prints one line on stderr at load so the caller can tell the library was actually inserted.
#include <stddef.h>
#include <stdint.h>
#include <unistd.h>
#include <CommonCrypto/CommonRandom.h>

extern int getentropy(void *, size_t);
extern void arc4random_buf(void *, size_t);
extern uint32_t arc4random(void);

#define INTERPOSE(rep, orig)                                                         \
  __attribute__((used)) static struct { const void *r, *o; } interpose_##orig        \
      __attribute__((section("__DATA,__interpose"))) = {(const void *)rep, (const void *)orig};

static void fill(void *p, size_t n) {
  uint8_t *q = p;
  for (size_t i = 0; i < n; i++) q[i] = (uint8_t)(i * 31 + 7);
}
static int fixed_getentropy(void *p, size_t n) { fill(p, n); return 0; }
static CCRNGStatus fixed_ccrandom(void *p, size_t n) { fill(p, n); return kCCSuccess; }
static void fixed_arc4random_buf(void *p, size_t n) { fill(p, n); }
static uint32_t fixed_arc4random(void) { return 0x9e3779b9u; }

INTERPOSE(fixed_getentropy, getentropy)
INTERPOSE(fixed_ccrandom, CCRandomGenerateBytes)
INTERPOSE(fixed_arc4random_buf, arc4random_buf)
INTERPOSE(fixed_arc4random, arc4random)

__attribute__((constructor)) static void announce(void) {
  static const char m[] = "fixed-entropy active\n";
  write(2, m, sizeof m - 1);
}
