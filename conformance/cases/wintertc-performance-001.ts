// `performance` as a value (W3C High Resolution Time, the Performance
// interface): an alias calls `now()` and reads `timeOrigin`, `toJSON()`
// answers an object holding `timeOrigin`, and the tag is
// `[object Performance]`. bun's toJSON() also holds `timing` and Node's
// `nodeTiming` / `eventLoopUtilization`, so only `timeOrigin` is read.
const p = performance;
const t0 = p.now();
console.log(typeof t0, t0 >= 0, p.now() >= t0);
console.log(typeof performance, typeof p);
console.log(p.timeOrigin === performance.timeOrigin, performance.timeOrigin > 1e12);
console.log(performance.toString());
console.log(Object.prototype.toString.call(performance), String(p), `${performance}`);
const j = performance.toJSON();
console.log(typeof j, typeof j.timeOrigin, j.timeOrigin === performance.timeOrigin);
console.log(JSON.parse(JSON.stringify(performance)).timeOrigin === performance.timeOrigin);
console.log(typeof performance.toJSON, typeof p.now);
class Clock {
  now(): number {
    return -1;
  }
}
console.log(new Clock().now(), performance.now() >= t0);
console.log(globalThis.performance.now() >= t0, self.performance.timeOrigin === p.timeOrigin);
