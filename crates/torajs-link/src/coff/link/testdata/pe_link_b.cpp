// The second object of the PE link fixture; `gen.sh` builds it.
extern "C" {
__declspec(thread) int tls_b = 5;
__attribute__((noinline)) inline int twice(int x) { return x * 2; }
int overridden(void) { return 10; }
int from_b(int x) { return twice(x) + tls_b; }
}
