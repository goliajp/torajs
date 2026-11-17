// A regex literal thrown out of the function that built it: the
// exception keeps the object alive after the frame lets go of it.

function g(): void {
  const r = /a(b)/g;
  r.test("xab");
  throw r as any;
}

function h(): void {
  throw /c+d/y as any;
}

function k(flag: boolean): number {
  const r = /q/;
  if (flag) throw new Error("e:" + r.source);
  return r.test("q") ? 1 : 0;
}

for (let i = 0; i < 3; i = i + 1) {
  try {
    g();
  } catch (e) {
    const m = e.exec("zab");
    console.log(e.source, e.flags, e.lastIndex, m === null ? "none" : m[1]);
  }
  try {
    h();
  } catch (e) {
    console.log(e.source, e.sticky, e.test("ccd"), e.lastIndex);
  }
  try {
    console.log(k(i === 1));
  } catch (e) {
    console.log(e.message);
  }
}
