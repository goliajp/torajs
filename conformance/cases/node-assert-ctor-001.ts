// how a wrongly typed argument's value is named: by its constructor,
// or inspected when it has none; the expected text is bun's — Node 26
// shows a keyed null-prototype object at depth -1 ("[Object: null
// prototype]") and an anonymous class instance as "{}"
import assert from "node:assert";
class Point {
  x = 1;
}
const bare: any = Object.create(null);
const keyed: any = Object.create(null);
keyed.a = 1;
const anon = new (class {})();
for (const bad of [new Point(), {}, [1, 2], new Map(), bare, keyed, anon] as any[]) {
  try {
    assert.match("x", bad);
  } catch (err: any) {
    console.log(err.code, err.message);
  }
}
