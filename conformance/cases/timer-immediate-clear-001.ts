// an immediate shares the timers' numbering but not their clears:
// clearImmediate takes the immediate itself, clearTimeout leaves it alone
const t = setTimeout(() => console.log("timeout survives clearImmediate"), 1);
const i = setImmediate(() => console.log("i ran"));
console.log(t, i);
console.log(+i - +t, typeof i);
clearImmediate(t as any);
clearTimeout(i as any);
const byNumber = setImmediate(() => console.log("cleared by number? no"));
clearImmediate(+byNumber as any);
const byString = setImmediate(() => console.log("cleared by string? no"));
clearImmediate(String(+byString) as any);
const gone = setImmediate(() => console.log("never"));
console.log(clearImmediate(gone));
clearImmediate(gone);
clearImmediate(undefined as any);
const r = setImmediate(() => console.log("r ran"));
console.log(r.hasRef(), (r as any).unref() === r, r.hasRef(), (r as any).ref() === r, r.hasRef());
console.log(typeof (r as any).close, typeof (r as any).refresh);
try {
  setImmediate(5 as any);
} catch (e: any) {
  console.log(e instanceof TypeError, e.message);
}
const inner = setImmediate(() => {
  console.log("inner ran, hasRef", inner.hasRef());
  clearImmediate(inner);
  console.log("after clearing itself", inner.hasRef());
});
