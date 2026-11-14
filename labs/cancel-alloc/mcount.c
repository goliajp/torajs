// Counts libc malloc / calloc / realloc calls of a process into a file
// (MCOUNT_OUT), through a shared mapping, so the count survives an exit
// that runs no atexit handler. Built and injected by run.sh with
// DYLD_INSERT_LIBRARIES; a cross-check for allocations that bypass the
// runtime's own allocator, which the census build counts.
#include <fcntl.h>
#include <stdint.h>
#include <stdlib.h>
#include <sys/mman.h>
#include <unistd.h>

static volatile uint64_t *counter;

__attribute__((constructor)) static void open_counter(void) {
  const char *path = getenv("MCOUNT_OUT");
  if (path == NULL) {
    return;
  }
  int fd = open(path, O_RDWR | O_CREAT | O_TRUNC, 0644);
  if (fd < 0 || ftruncate(fd, 4096) != 0) {
    return;
  }
  void *p = mmap(NULL, 4096, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0);
  close(fd);
  if (p != MAP_FAILED) {
    counter = (volatile uint64_t *)p;
  }
}

static void tick(void) {
  if (counter != NULL) {
    __atomic_fetch_add(counter, 1, __ATOMIC_RELAXED);
  }
}

static void *my_malloc(size_t n) {
  tick();
  return malloc(n);
}

static void *my_calloc(size_t c, size_t n) {
  tick();
  return calloc(c, n);
}

static void *my_realloc(void *p, size_t n) {
  tick();
  return realloc(p, n);
}

#define INTERPOSE(mine, theirs)                                              \
  __attribute__((used)) static struct {                                     \
    const void *replacement;                                                \
    const void *replacee;                                                   \
  } interpose_##theirs __attribute__((section("__DATA,__interpose"))) = {   \
      (const void *)(unsigned long)&mine, (const void *)(unsigned long)&theirs}

INTERPOSE(my_malloc, malloc);
INTERPOSE(my_calloc, calloc);
INTERPOSE(my_realloc, realloc);
