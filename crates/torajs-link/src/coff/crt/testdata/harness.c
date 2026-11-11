// runs the synthesized PE code under x86_64 macOS (Rosetta) with fake kernel32 functions
#include <math.h>
#include <setjmp.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include "crt_text.h"

#define MS __attribute__((ms_abi))
#define NDEFS (sizeof DEFS / sizeof DEFS[0])
#define NRELS (sizeof RELS / sizeof RELS[0])

static unsigned char *region;
static uint64_t *slots;      // one slot + thunk per external name
static unsigned char *thunks;
static uint64_t *data;
static int fails;
static jmp_buf out;
static int exit_code;
static char log_buf[256];

static const uint16_t *cmdline;
static const uint16_t *envblock;
static int main_argc;
static char *main_argv[64];
static char *main_envp[64];

static int misaligned;
// each fake is called with rsp 16-byte aligned, so after the return
// address and the saved rbp its frame address is aligned again
#define ALIGNED() (misaligned += ((uintptr_t)__builtin_frame_address(0) & 15) != 0)
MS static void *GetProcessHeap(void) { ALIGNED(); return (void *)1; }
MS static const uint16_t *GetCommandLineW(void) { return cmdline; }
MS static const uint16_t *GetEnvironmentStringsW(void) { return envblock; }
MS static void *HeapAlloc(void *h, unsigned f, size_t n) { ALIGNED(); return malloc(n ? n : 1); }
MS static int WideCharToMultiByte(unsigned cp, unsigned fl, const uint16_t *w, int n, char *o, int cap,
                                  const char *d, int *u) {
  ALIGNED();
  if (cp != 65001 || fl || d || u) { printf("bad WCTMB args\n"); fails++; }
  int len = 0;
  for (int i = 0; i < n; i++) {
    uint32_t c = w[i];
    if (c >= 0xd800 && c < 0xdc00 && i + 1 < n) { c = 0x10000 + ((c - 0xd800) << 10) + (w[i + 1] - 0xdc00); i++; }
    unsigned char b[4]; int k;
    if (c < 0x80) { b[0] = c; k = 1; }
    else if (c < 0x800) { b[0] = 0xc0 | c >> 6; b[1] = 0x80 | (c & 63); k = 2; }
    else if (c < 0x10000) { b[0] = 0xe0 | c >> 12; b[1] = 0x80 | ((c >> 6) & 63); b[2] = 0x80 | (c & 63); k = 3; }
    else { b[0] = 0xf0 | c >> 18; b[1] = 0x80 | ((c >> 12) & 63); b[2] = 0x80 | ((c >> 6) & 63); b[3] = 0x80 | (c & 63); k = 4; }
    if (o) { if (len + k > cap) { printf("WCTMB overflow\n"); fails++; return 0; } memcpy(o + len, b, k); }
    len += k;
  }
  return len;
}
MS static void ExitProcess(unsigned c) { ALIGNED(); exit_code = c; longjmp(out, 1); }
MS static void *GetStdHandle(unsigned n) { return (void *)(uintptr_t)n; }
MS static int WriteFile(void *h, const char *b, unsigned n, unsigned *w, void *ov) {
  ALIGNED();
  snprintf(log_buf + strlen(log_buf), sizeof log_buf - strlen(log_buf), "[%u:%.*s]", (unsigned)(uintptr_t)h, n, b);
  *w = n;
  return 1;
}
static int order;
static int init_rc;
static int seen_init, seen_ctor, seen_main, seen_atexit;
MS static int my_init(void) { seen_init = ++order; return init_rc; }
MS static void my_ctor(void) { seen_ctor = ++order; }
MS static void my_atexit(void) { seen_atexit = ++order; }
static uint64_t sym(const char *n);
MS static int my_main(int argc, char **argv, char **envp) {
  ALIGNED();
  seen_main = ++order;
  main_argc = argc;
  for (int i = 0; i <= argc; i++) main_argv[i] = argv[i];
  int i = 0;
  do { main_envp[i] = envp[i]; } while (envp[i++]);
  MS int (*ax)(MS void (*)(void)) = (void *)sym("atexit");
  if (ax(my_atexit) != 0) { printf("atexit failed\n"); fails++; }
  return 7;
}

static const char *EXT[] = {"__imp_GetProcessHeap", "__imp_GetCommandLineW", "__imp_HeapAlloc",
  "__imp_WideCharToMultiByte", "__imp_GetEnvironmentStringsW", "__imp_ExitProcess",
  "__imp_GetStdHandle", "__imp_WriteFile", "main"};
static void *EXTF[] = {GetProcessHeap, GetCommandLineW, HeapAlloc, WideCharToMultiByte,
  GetEnvironmentStringsW, ExitProcess, GetStdHandle, WriteFile, my_main};
#define NEXT (sizeof EXT / sizeof EXT[0])
// data symbols: offsets in qwords into `data`
static const char *DATA[] = {"__xi_a", "__xi_z", "__xc_a", "__xc_z", "__torajs_atexit_count", "__torajs_atexit_fns"};
static const int DATAOFF[] = {0, 3, 4, 6, 8, 9};

static uint64_t sym(const char *n) {
  for (unsigned i = 0; i < NDEFS; i++) if (!strcmp(DEFS[i].n, n)) return (uint64_t)region + DEFS[i].off;
  for (unsigned i = 0; i < NEXT; i++) if (!strcmp(EXT[i], n))
    return !strncmp(n, "__imp_", 6) ? (uint64_t)&slots[i] : (uint64_t)(thunks + 8 * i);
  for (unsigned i = 0; i < 6; i++) if (!strcmp(DATA[i], n)) return (uint64_t)&data[DATAOFF[i]];
  printf("no symbol %s\n", n); exit(2);
}

static void setup(void) {
  region = mmap(0, 1 << 16, PROT_READ | PROT_WRITE | PROT_EXEC, MAP_PRIVATE | MAP_ANON, -1, 0);
  memcpy(region, TEXT, sizeof TEXT);
  slots = (uint64_t *)(region + 0x4000);
  thunks = region + 0x5000;
  data = (uint64_t *)(region + 0x6000);
  for (unsigned i = 0; i < NEXT; i++) {
    slots[i] = (uint64_t)EXTF[i];
    unsigned char *t = thunks + 8 * i;  // jmp [rip + slot]
    t[0] = 0xff; t[1] = 0x25;
    int32_t d = (int32_t)((uint64_t)&slots[i] - (uint64_t)(t + 6));
    memcpy(t + 2, &d, 4);
  }
  for (unsigned i = 0; i < NRELS; i++) {
    uint64_t site = (uint64_t)region + RELS[i].off;
    int32_t d = (int32_t)(sym(RELS[i].n) - (site + 4));
    memcpy((void *)site, &d, 4);
  }
}

static uint16_t *wide(const char *s) {  // UTF-8 to UTF-16, NUL-terminated
  uint16_t *w = calloc(strlen(s) + 2, 2); int k = 0;
  for (const unsigned char *p = (const unsigned char *)s; *p;) {
    uint32_t c;
    if (*p < 0x80) c = *p++;
    else if (*p < 0xe0) { c = (*p & 31) << 6 | (p[1] & 63); p += 2; }
    else if (*p < 0xf0) { c = (*p & 15) << 12 | (p[1] & 63) << 6 | (p[2] & 63); p += 3; }
    else { c = (*p & 7) << 18 | (p[1] & 63) << 12 | (p[2] & 63) << 6 | (p[3] & 63); p += 4; }
    if (c >= 0x10000) { c -= 0x10000; w[k++] = 0xd800 + (c >> 10); w[k++] = 0xdc00 + (c & 1023); }
    else w[k++] = c;
  }
  return w;
}

static void start(void) {
  order = seen_init = seen_ctor = seen_main = seen_atexit = 0;
  main_argc = -1;
  data[0] = 0; data[1] = (uint64_t)my_init; data[2] = 0;  // xi_a .. xi_z
  data[4] = (uint64_t)my_ctor; data[5] = 0;                // xc_a .. xc_z
  data[8] = 0;
  if (!setjmp(out)) ((MS void (*)(void))sym("mainCRTStartup"))();
}

static void argv_case(const char *line, int n, const char **want) {
  cmdline = wide(line);
  envblock = (const uint16_t *)"\0\0\0";
  start();
  int ok = main_argc == n && exit_code == 7 && !main_argv[n];
  for (int i = 0; ok && i < n; i++) ok = !strcmp(main_argv[i], want[i]);
  if (!ok) {
    fails++;
    printf("FAIL argv %s: argc %d exit %d:", line, main_argc, exit_code);
    for (int i = 0; i < main_argc && i < 64; i++) printf(" <%s>", main_argv[i]);
    printf("\n");
  }
}
#define ARGV(line, ...) do { const char *w[] = {__VA_ARGS__}; argv_case(line, sizeof w / sizeof w[0], w); } while (0)

int main(void) {
  setup();
  ARGV("prog a b", "prog", "a", "b");
  ARGV("prog", "prog");
  ARGV("", "");
  ARGV("\"C:\\Program Files\\x.exe\" \"a b\" c", "C:\\Program Files\\x.exe", "a b", "c");
  ARGV("p \"abc\" d e", "p", "abc", "d", "e");
  ARGV("p a\\\\\\b d\"e f\"g h", "p", "a\\\\\\b", "de fg", "h");
  ARGV("p a\\\\\\\"b c d", "p", "a\\\"b", "c", "d");
  ARGV("p a\\\\\\\\\"b c\" d e", "p", "a\\\\b c", "d", "e");
  ARGV("p a\"b\"\" c d", "p", "ab\" c d");
  ARGV("pro\"g ram\" x", "prog ram", "x");
  ARGV("p\\\"q r", "p\\q r");
  ARGV("p \"\" x", "p", "", "x");
  ARGV("p\ta  \t", "p", "a");
  ARGV("p \\\\", "p", "\\\\");
  ARGV("p \"a", "p", "a");
  ARGV("p \xc3\xa9 \xf0\x9f\x98\x80", "p", "\xc3\xa9", "\xf0\x9f\x98\x80");
  // environment, initializer order, atexit
  cmdline = wide("p");
  {
    static uint16_t block[64];
    const char *vars[] = {"=C:=C:\\", "A=1", "=D:=D:\\x", "B=xyz", "=::=::\\"};
    int k = 0;
    for (int i = 0; i < 5; i++) { uint16_t *w = wide(vars[i]); while (*w) block[k++] = *w++; block[k++] = 0; }
    block[k] = 0;
    envblock = block;
  }
  start();
  // the per-drive directories (`=C:=C:\dir`) are not variables
  if (!(main_envp[0] && !strcmp(main_envp[0], "A=1") && !strcmp(main_envp[1], "B=xyz") &&
        !main_envp[2])) { fails++; printf("FAIL envp\n"); }
  if (!(seen_init == 1 && seen_ctor == 2 && seen_main == 3 && seen_atexit == 4 && exit_code == 7)) {
    fails++; printf("FAIL order %d %d %d %d exit %d\n", seen_init, seen_ctor, seen_main, seen_atexit, exit_code);
  }
  init_rc = 1;
  start();
  if (!(exit_code == 255 && seen_main == 0 && seen_ctor == 0)) { fails++; printf("FAIL init rc\n"); }
  init_rc = 0;
  // write
  MS int64_t (*wr)(int, const void *, uint64_t) = (void *)sym("write");
  log_buf[0] = 0;
  int64_t r1 = wr(1, "hi", 2), r2 = wr(2, "e", 1), r3 = wr(5, "x", 1), r4 = wr(-1, "x", 1);
  if (r1 != 2 || r2 != 1 || r3 != -1 || r4 != -1 || strcmp(log_buf, "[4294967285:hi][4294967284:e]")) {
    fails++; printf("FAIL write %lld %lld %lld %lld %s\n", r1, r2, r3, r4, log_buf);
  }
  // math
  MS double (*fl)(double) = (void *)sym("floor"), (*ce)(double) = (void *)sym("ceil");
  MS double (*tr)(double) = (void *)sym("trunc"), (*ro)(double) = (void *)sym("round");
  double xs[] = {0.5, -0.5, 1.5, 2.5, -2.5, 0.49999999999999994, -0.49999999999999994, 4503599627370495.5,
                 4503599627370497.0, -0.0, 0.0, 1e300, -1e-300, INFINITY, -INFINITY, NAN, 3.7, -3.7, 2.0};
  for (unsigned i = 0; i < sizeof xs / sizeof xs[0]; i++) {
    double x = xs[i];
    double got[4] = {fl(x), ce(x), tr(x), ro(x)}, want[4] = {floor(x), ceil(x), trunc(x), round(x)};
    for (int k = 0; k < 4; k++)
      if (memcmp(&got[k], &want[k], 8) && !(isnan(got[k]) && isnan(want[k]))) {
        fails++; printf("FAIL math %d(%.17g): %.17g want %.17g\n", k, x, got[k], want[k]);
      }
  }
  // strings
  MS uint64_t (*sl)(const char *) = (void *)sym("strlen");
  MS int (*sn)(const char *, const char *, uint64_t) = (void *)sym("strncmp");
  const char *ss[] = {"", "a", "abc", "abd", "ab", "\xff", "\x01"};
  for (int i = 0; i < 7; i++) {
    if (sl(ss[i]) != strlen(ss[i])) { fails++; printf("FAIL strlen\n"); }
    for (int j = 0; j < 7; j++)
      for (uint64_t n = 0; n < 5; n++) {
        int a = sn(ss[i], ss[j], n), b = strncmp(ss[i], ss[j], n);
        if ((a > 0) != (b > 0) || (a < 0) != (b < 0)) { fails++; printf("FAIL strncmp %d %d %llu\n", i, j, n); }
      }
  }
  // __chkstk: rax in, only r10 / r11 / flags change
  uint64_t chk = sym("__chkstk"), rax = 5 * 4096 + 100, rbx_out, rax_out;
  __asm__ volatile("mov $77, %%rbx\n mov %2, %%rax\n call *%3\n mov %%rbx, %0\n mov %%rax, %1"
                   : "=r"(rbx_out), "=r"(rax_out) : "r"(rax), "r"(chk) : "rax", "rbx", "r10", "r11", "cc", "memory");
  if (rbx_out != 77 || rax_out != rax) { fails++; printf("FAIL chkstk\n"); }
  if (misaligned) { fails++; printf("FAIL %d calls with rsp misaligned\n", misaligned); }
  printf(fails ? "HARNESS FAIL %d\n" : "HARNESS OK\n", fails);
  return fails != 0;
}
