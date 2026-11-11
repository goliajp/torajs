// The first object of the PE link fixture; `gen.sh` builds it.
extern "C" {
__declspec(dllimport) void __stdcall ExitProcess(unsigned code);
unsigned long __stdcall GetTickCount(void);
__declspec(thread) int tls_counter = 7;
__attribute__((noinline)) inline int twice(int x) { return x * 2; }
__attribute__((weak)) int overridden(void) { return 1; }
__attribute__((weak)) int fallback(void) { return 2; }
__attribute__((weak)) int absent(void);
int from_b(int);
int (*table[])(void) = {overridden, fallback};
__attribute__((noinline)) int bump(void) { return ++tls_counter; }
void start(void) {
  int r = twice(bump()) + from_b(1) + table[0]() + table[1]() + (int)GetTickCount();
  if (absent)
    r += absent();
  ExitProcess(r);
}
}
