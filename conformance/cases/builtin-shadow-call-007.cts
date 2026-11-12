// Annex B §B.3.6.1 — a call as a sloppy for-in / for-of head runs the
// call, then PutValue on the non-reference throws the realm's
// ReferenceError (§6.2.5.6), not whatever a binding of that name in
// scope holds. Oracle: node v27.0.0 (.expected) — bun 1.4.4 rejects the
// head at parse time, the one place its transpiler skips Annex B.
function f() {
  return {};
}
function run(ReferenceError) {
  try {
    for (f() in { a: 1 }) {
    }
  } catch (e) {
    console.log("in", e.name, e instanceof Error, typeof ReferenceError);
  }
  try {
    for (f() of [1]) {
    }
  } catch (e) {
    console.log("of", e.name, e instanceof Error, ReferenceError(1));
  }
}
run(function (v) {
  return "user:" + v;
});
