// A regex literal evaluated before a yield and used after it: each
// resumption of the generator still sees the object it was given.

function f(r: RegExp, n: string): string {
  return r.source + ":" + n + ":" + r.test("aa") + ":" + r.lastIndex;
}

function* gen(): Generator<string, string, string> {
  const out = f(/a/g, yield "one");
  const r = /b+/g;
  const got = yield "two";
  return out + "|" + r.test("xbb") + ":" + r.lastIndex + ":" + got;
}

function* each(): Generator<string, string, string> {
  for (let i = 0; i < 3; i = i + 1) {
    yield "abc".replace(/b/g, "" + i);
  }
  return "end";
}

for (let i = 0; i < 3; i = i + 1) {
  const it = gen();
  const a = it.next("x");
  const b = it.next("n" + i);
  const c = it.next("g" + i);
  console.log(a.value, b.value, c.value, c.done);
}
const parts: string[] = [];
for (const s of each()) parts.push(s);
console.log(parts.join(","));
