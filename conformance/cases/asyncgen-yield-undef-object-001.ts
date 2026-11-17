// An async generator over a union with an object yields undefined for an
// object that is undefined.
const no = Date.now() < 0;
class Foo { constructor(public x: number) {} }
function mko(c: boolean): Foo | undefined { return c ? new Foo(2) : undefined; }
function ta(x: any): string { return x === undefined ? "undef" : x === null ? "null" : typeof x; }
async function* g(): AsyncGenerator<Foo | number | undefined> { yield mko(no); yield mko(!no); yield 3; }
async function* h(): AsyncGenerator<Foo | undefined> { yield mko(no); yield mko(!no); }
(async () => {
  const out: string[] = [];
  for await (const v of g()) out.push(ta(v));
  for await (const v of h()) out.push("h:" + ta(v));
  const it = g(); const s = await it.next(); out.push("n:" + ta(s.value));
  console.log("RESULT", out.join(","));
})();
