// A program that leans on everything the link synthesizes: the start
// code, an initializer, a constructor, a TLS callback, a thread-local,
// atexit / exit, write, ceil and round, and a frame past one page
// (__chkstk). `gen.sh` builds it.
typedef unsigned long long size_t;
long long write(int fd, const void *buf, size_t n);
void exit(int code);
int atexit(void (*f)(void));
double ceil(double);
double round(double);

__declspec(thread) int tls_hits = 1;
static int started;

static void __stdcall on_tls(void *module, unsigned long reason, void *reserved) {
  tls_hits += (int)reason;
}
#pragma section(".CRT$XLB", read)
__declspec(allocate(".CRT$XLB")) __attribute__((used)) void(__stdcall *const tls_callback)(void *, unsigned long, void *) = on_tls;

static int init(void) {
  started = 1;
  return 0;
}
#pragma section(".CRT$XIU", read)
__declspec(allocate(".CRT$XIU")) __attribute__((used)) int (*const initializer)(void) = init;

static void ctor(void) { started *= 3; }
#pragma section(".CRT$XCU", read)
__declspec(allocate(".CRT$XCU")) __attribute__((used)) void (*const constructor)(void) = ctor;

static void bye(void) { write(1, "bye\n", 4); }

__attribute__((noinline)) static int big(int i) {
  char buf[3 * 4096];
  buf[i] = (char)i;
  write(1, buf + i, 1);
  return buf[i];
}

int main(int argc, char **argv, char **envp) {
  atexit(bye);
  write(1, argv[0], 1);
  int r = (int)ceil(argc * 1.5) + (int)round(-2.5) + big(argc);
  if (started != 3)
    exit(1);
  return r + tls_hits;
}
