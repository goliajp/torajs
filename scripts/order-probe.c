// order-probe.dylib, inserted by scripts/order-file.sh generate into the release tr
// (DYLD_INSERT_LIBRARIES): records which functions of tr's own __text a run executes, and in what
// order each one first ran. Nothing of it reaches tr or what tr builds; it lives only in the
// process it is inserted into.
//
// At load it puts a brk on the first instruction of every function LC_FUNCTION_STARTS lists. The
// first call of a function traps to this library's exception thread, which stamps the function
// with the next sequence number and writes its instruction back; from then on the function runs
// at full speed. The record is a file mapped shared, so it is complete however the process ends.
//
// env: ORDER_PROBE_OUT  the record file (no variable, no probe)
//      ORDER_PROBE_TR   the executable to probe; any other main image is left alone
// Both, and DYLD_INSERT_LIBRARIES, are removed at load: the programs `tr run` spawns run unprobed.
//
// Record: a 4096-byte header (struct hdr), then for each of the cap = (size - 4096) / 16 slots,
// in three arrays, the function's unslid address (u64, ascending), its original instruction (u32)
// and its first-execution number (u32, 0 = never ran). nfn slots are used.
#include <fcntl.h>
#include <libkern/OSCacheControl.h>
#include <limits.h>
#include <mach-o/dyld.h>
#include <mach-o/getsect.h>
#include <mach-o/loader.h>
#include <mach/mach.h>
#include <mach/arm/thread_status.h>
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>

#define MAGIC 0x31626f7270726fULL /* "orprob1" */
#define BRK 0xd42fcae0u           /* brk #0x7e57 */
#define PAGE 16384u
#define MAX_THREADS 256

struct hdr {
  uint64_t magic, text_lo, text_size, slide, nfn, seq, traps, foreign, threads;
};

static struct hdr *H;
static uint64_t *ADDR;
static uint32_t *ORIG, *SEQ;
static uint64_t SLIDE;
static mach_port_t PORT;
static mach_port_t SEEN[MAX_THREADS];

// mach_exception_raise_state_identity and its reply; the code array is codeCnt long, so the
// fields behind it are found by offset
#pragma pack(push, 4)
struct req {
  mach_msg_header_t head;
  mach_msg_body_t body;
  mach_msg_port_descriptor_t thread, task;
  NDR_record_t ndr;
  exception_type_t exception;
  mach_msg_type_number_t code_cnt;
  uint32_t rest[2 * 2 + 2 + THREAD_STATE_MAX];
};
struct rep {
  mach_msg_header_t head;
  NDR_record_t ndr;
  kern_return_t ret;
  int flavor;
  mach_msg_type_number_t state_cnt;
  uint32_t state[THREAD_STATE_MAX];
};
#pragma pack(pop)

static long find(uint64_t a) {
  long lo = 0, hi = (long)H->nfn - 1;
  while (lo <= hi) {
    long m = (lo + hi) / 2;
    if (ADDR[m] == a) return m;
    if (ADDR[m] < a) lo = m + 1;
    else hi = m - 1;
  }
  return -1;
}

static void note_thread(mach_port_t t) {
  uint64_t n = H->threads < MAX_THREADS ? H->threads : MAX_THREADS;
  for (uint64_t k = 0; k < n; k++)
    if (SEEN[k] == t) return;
  if (n < MAX_THREADS) SEEN[n] = t;
  H->threads++;
}

// the page is writable but not executable while the instruction goes back, so every other
// thread is stopped first: none can fetch from it in that window
static void poke(uint64_t slid, uint32_t insn) {
  thread_act_array_t th;
  mach_msg_type_number_t n;
  if (task_threads(mach_task_self(), &th, &n) != KERN_SUCCESS) abort();
  mach_port_t self = mach_thread_self();
  char stopped[n ? n : 1];
  for (mach_msg_type_number_t k = 0; k < n; k++)
    stopped[k] = th[k] != self && thread_suspend(th[k]) == KERN_SUCCESS;
  vm_address_t page = (vm_address_t)slid & ~(vm_address_t)(PAGE - 1);
  if (vm_protect(mach_task_self(), page, PAGE, 0, VM_PROT_READ | VM_PROT_WRITE | VM_PROT_COPY) != KERN_SUCCESS)
    abort();
  *(uint32_t *)slid = insn;
  if (vm_protect(mach_task_self(), page, PAGE, 0, VM_PROT_READ | VM_PROT_EXECUTE) != KERN_SUCCESS) abort();
  sys_icache_invalidate((void *)slid, 4);
  for (mach_msg_type_number_t k = 0; k < n; k++) {
    if (stopped[k]) thread_resume(th[k]);
    mach_port_deallocate(mach_task_self(), th[k]);
  }
  mach_port_deallocate(mach_task_self(), self);
  vm_deallocate(mach_task_self(), (vm_address_t)th, n * sizeof *th);
}

static void *serve(void *arg) {
  (void)arg;
  static struct req rq;
  static struct rep rp;
  for (;;) {
    if (mach_msg(&rq.head, MACH_RCV_MSG, 0, sizeof rq, PORT, MACH_MSG_TIMEOUT_NONE, MACH_PORT_NULL) != KERN_SUCCESS)
      abort();
    uint32_t *p = rq.rest + rq.code_cnt * 2;
    int flavor = (int)p[0];
    mach_msg_type_number_t n = p[1];
    arm_thread_state64_t *st = (arm_thread_state64_t *)(p + 2);
    uint64_t pc = (uint64_t)__darwin_arm_thread_state64_get_pc(*st);
    long i = find(pc - SLIDE);
    int ours = i >= 0 && *(uint32_t *)pc == BRK;
    // a second thread can trap on an entry before the first trap put it back: it just reruns it
    int rerun = i >= 0 && !ours && SEQ[i] != 0;
    note_thread(rq.thread.name);
    if (ours) {
      SEQ[i] = (uint32_t)++H->seq;
      H->traps++;
      poke(pc, ORIG[i]);
    } else if (!rerun) {
      H->foreign++;
    }
    mach_port_deallocate(mach_task_self(), rq.thread.name);
    mach_port_deallocate(mach_task_self(), rq.task.name);
    rp.head.msgh_bits = MACH_MSGH_BITS(MACH_MSGH_BITS_REMOTE(rq.head.msgh_bits), 0);
    rp.head.msgh_remote_port = rq.head.msgh_remote_port;
    rp.head.msgh_local_port = MACH_PORT_NULL;
    rp.head.msgh_id = rq.head.msgh_id + 100;
    rp.ndr = rq.ndr;
    // a brk that is not ours goes on to the default handling
    rp.ret = ours || rerun ? KERN_SUCCESS : KERN_FAILURE;
    rp.flavor = flavor;
    rp.state_cnt = n;
    memcpy(rp.state, st, n * 4);
    rp.head.msgh_size = (mach_msg_size_t)((char *)rp.state - (char *)&rp) + n * 4;
    if (mach_msg(&rp.head, MACH_SEND_MSG, rp.head.msgh_size, 0, MACH_PORT_NULL, MACH_MSG_TIMEOUT_NONE,
                 MACH_PORT_NULL) != KERN_SUCCESS)
      abort();
  }
  return 0;
}

static uint64_t uleb(const uint8_t **p, const uint8_t *end) {
  uint64_t v = 0;
  int sh = 0;
  while (*p < end) {
    uint8_t b = *(*p)++;
    v |= (uint64_t)(b & 0x7f) << sh;
    sh += 7;
    if (!(b & 0x80)) break;
  }
  return v;
}

static _Noreturn void fail(const char *what) {
  fprintf(stderr, "order-probe: %s\n", what);
  _exit(97);
}

// the main image when it is the file `want` names, else none
static const struct mach_header_64 *main_image(const char *want) {
  char self[PATH_MAX];
  for (uint32_t k = 0; k < _dyld_image_count(); k++) {
    const struct mach_header_64 *c = (const struct mach_header_64 *)_dyld_get_image_header(k);
    if (c && c->filetype == MH_EXECUTE) {
      SLIDE = (uint64_t)_dyld_get_image_vmaddr_slide(k);
      return realpath(_dyld_get_image_name(k), self) && !strcmp(self, want) ? c : 0;
    }
  }
  return 0;
}

// maps the record file and fills in the function starts of __text
static void record(const struct mach_header_64 *mh, const uint8_t *text, unsigned long tsize, const char *out) {
  uint64_t text_vm = 0, link_vm = 0, link_off = 0, fs_off = 0, fs_size = 0;
  const struct load_command *lc = (const struct load_command *)(mh + 1);
  for (uint32_t k = 0; k < mh->ncmds; k++, lc = (const struct load_command *)((const char *)lc + lc->cmdsize)) {
    if (lc->cmd == LC_SEGMENT_64) {
      const struct segment_command_64 *sg = (const struct segment_command_64 *)lc;
      if (!strcmp(sg->segname, "__TEXT")) text_vm = sg->vmaddr;
      if (!strcmp(sg->segname, "__LINKEDIT")) {
        link_vm = sg->vmaddr;
        link_off = sg->fileoff;
      }
    } else if (lc->cmd == LC_FUNCTION_STARTS) {
      const struct linkedit_data_command *d = (const struct linkedit_data_command *)lc;
      fs_off = d->dataoff;
      fs_size = d->datasize;
    }
  }
  if (!text || !fs_size || !link_vm) fail("no __text or no LC_FUNCTION_STARTS");
  // every uleb of the table takes at least one byte, so it lists at most fs_size functions
  uint64_t cap = fs_size, nfn = 0;
  size_t len = 4096 + cap * 16;
  int fd = open(out, O_RDWR | O_CREAT | O_TRUNC, 0644);
  if (fd < 0 || ftruncate(fd, (off_t)len) != 0) fail("cannot create ORDER_PROBE_OUT");
  char *m = mmap(0, len, PROT_READ | PROT_WRITE, MAP_SHARED, fd, 0);
  if (m == MAP_FAILED) fail("cannot map ORDER_PROBE_OUT");
  close(fd);
  H = (struct hdr *)m;
  ADDR = (uint64_t *)(m + 4096);
  ORIG = (uint32_t *)(ADDR + cap);
  SEQ = ORIG + cap;
  const uint8_t *p = (const uint8_t *)(link_vm + SLIDE + (fs_off - link_off)), *end = p + fs_size;
  uint64_t tlo = (uint64_t)text - SLIDE, thi = tlo + tsize, a = text_vm;
  while (p < end) {
    uint64_t d = uleb(&p, end);
    if (!d) break;
    a += d;
    if (a >= tlo && a < thi) ADDR[nfn++] = a;
  }
  H->magic = MAGIC;
  H->text_lo = tlo;
  H->text_size = tsize;
  H->slide = SLIDE;
  H->nfn = nfn;
}

// puts a brk on every function start; only one thread runs this early, so all of __text is
// rewritten at once
static void arm(uint8_t *text, unsigned long tsize) {
  if (mach_port_allocate(mach_task_self(), MACH_PORT_RIGHT_RECEIVE, &PORT) != KERN_SUCCESS ||
      mach_port_insert_right(mach_task_self(), PORT, PORT, MACH_MSG_TYPE_MAKE_SEND) != KERN_SUCCESS ||
      task_set_exception_ports(mach_task_self(), EXC_MASK_BREAKPOINT, PORT,
                               (exception_behavior_t)(EXCEPTION_STATE_IDENTITY | MACH_EXCEPTION_CODES),
                               ARM_THREAD_STATE64) != KERN_SUCCESS)
    fail("cannot set the exception port");
  vm_address_t lo = (vm_address_t)text & ~(vm_address_t)(PAGE - 1);
  vm_address_t hi = ((vm_address_t)text + tsize + PAGE - 1) & ~(vm_address_t)(PAGE - 1);
  if (vm_protect(mach_task_self(), lo, hi - lo, 0, VM_PROT_READ | VM_PROT_WRITE | VM_PROT_COPY) != KERN_SUCCESS)
    fail("cannot write __text");
  for (uint64_t k = 0; k < H->nfn; k++) {
    uint32_t *q = (uint32_t *)(ADDR[k] + SLIDE);
    ORIG[k] = *q;
    *q = BRK;
  }
  if (vm_protect(mach_task_self(), lo, hi - lo, 0, VM_PROT_READ | VM_PROT_EXECUTE) != KERN_SUCCESS)
    fail("cannot make __text executable again");
  sys_icache_invalidate(text, tsize);
  pthread_t th;
  if (pthread_create(&th, 0, serve, 0) != 0) fail("cannot start the exception thread");
}

__attribute__((constructor)) static void init(void) {
  const char *out = getenv("ORDER_PROBE_OUT"), *want = getenv("ORDER_PROBE_TR");
  if (!out) return;
  char outp[PATH_MAX], wantp[PATH_MAX];
  snprintf(outp, sizeof outp, "%s", out);
  if (!want || !realpath(want, wantp)) fail("ORDER_PROBE_TR names no file");
  unsetenv("DYLD_INSERT_LIBRARIES");
  unsetenv("ORDER_PROBE_OUT");
  unsetenv("ORDER_PROBE_TR");
  const struct mach_header_64 *mh = main_image(wantp);
  if (!mh) return;
  unsigned long tsize = 0;
  uint8_t *text = getsectiondata(mh, "__TEXT", "__text", &tsize);
  record(mh, text, tsize, outp);
  arm(text, tsize);
  fprintf(stderr, "order-probe active functions=%llu\n", (unsigned long long)H->nfn);
}
