// Errors and cancellation of a ReadableStream: controller.error
// rejects pending and later reads and the reader's closed promise;
// cancel runs the source's cancel with the reason and reads done; a
// locked stream refuses a second reader and its own cancel; a released
// reader rejects reads and its closed promise.
const boom = new Error("boom");
let ctl: any = null;
const e1 = new ReadableStream({
  start(c: any) {
    ctl = c;
  },
});
const r1 = e1.getReader();
r1.read().then(
  () => console.log("e1 read ok"),
  (e: any) => console.log("e1 pending read", e === boom),
);
r1.closed.catch((e: any) => console.log("e1 closed", e === boom));
ctl.error(boom);
console.log("e1 desiredSize", ctl.desiredSize);
r1.read().catch((e: any) => console.log("e1 later read", e === boom));
try {
  ctl.enqueue(1);
} catch (e: any) {
  console.log("e1 enqueue after error", e instanceof TypeError);
}

const c2 = new ReadableStream({
  start(c: any) {
    c.enqueue("q");
  },
  cancel(reason: any) {
    console.log("c2 source cancel", reason);
    return new Promise((res: any) => setTimeout(res, 1));
  },
});
const r2 = c2.getReader();
try {
  c2.getReader();
} catch (e: any) {
  console.log("c2 second reader", e instanceof TypeError);
}
c2.cancel("nope").catch((e: any) => console.log("c2 locked cancel", e instanceof TypeError));
r2.cancel("why").then((v: any) => console.log("c2 cancel done", v));
r2.read().then((res: any) => console.log("c2 read after cancel", res.done, res.value));
r2.closed.then(() => console.log("c2 closed"));

try {
  new ReadableStream({
    start(c: any) {
      throw new Error("start throws");
    },
  });
} catch (e: any) {
  console.log("c3 constructor", e.message);
}
const c3e = new ReadableStream({
  start(c: any) {
    return Promise.reject(new Error("start rejects"));
  },
});
c3e.getReader().closed.catch((e: any) => console.log("c3e closed", e.message));
