// forEach's callback converts as a WebIDL callback function before the
// list is read (WebIDL §3.2.21), so a value that is not callable throws
// a TypeError even when there is no header to call it with
const empty: any = new Headers();
for (const cb of [undefined, null, 1, "f", {}]) {
  try {
    empty.forEach(cb);
    console.log("no throw");
  } catch (e) {
    console.log(e instanceof TypeError);
  }
}
const one: any = new Headers({ a: "1" });
try {
  one.forEach(undefined);
  console.log("no throw");
} catch (e) {
  console.log(e instanceof TypeError);
}
let calls = 0;
empty.forEach(() => calls++);
one.forEach(function (this: any, v: string, k: string, p: any) {
  calls++;
  console.log(k, v, p === one, this.tag);
}, { tag: "t" });
console.log(calls);
