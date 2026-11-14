// User Timing over the global `performance`: marks and measures with
// explicit times, the entry buffer read back sorted by start time,
// clearing by name and wholesale, and the conversion errors.
const a = performance.mark("a", { startTime: 10, detail: { k: 1 } });
console.log(a.name, a.entryType, a.startTime, a.duration, JSON.stringify(a.detail));
console.log(Object.prototype.toString.call(a), a instanceof PerformanceMark, a instanceof PerformanceEntry);
const b = performance.mark("b", { startTime: 25 });
console.log(b.detail);
const ab = performance.measure("ab", "a", "b");
console.log(ab.name, ab.entryType, ab.startTime, ab.duration, ab.detail, ab instanceof PerformanceMeasure);
console.log(Object.prototype.toString.call(ab));
const o = performance.measure("o", { start: 5, duration: 7, detail: "d" });
console.log(o.startTime, o.duration, o.detail);
const e = performance.measure("e", { start: "b", end: 40 });
console.log(e.startTime, e.duration);
const back = performance.measure("back", { end: "b", duration: 4 });
console.log(back.startTime, back.duration);
console.log(performance.getEntries().map((x) => x.name + ":" + x.entryType).join(","));
console.log(
  performance.getEntriesByType("mark").length,
  performance.getEntriesByName("a").length,
  performance.getEntriesByName("ab", "mark").length,
  performance.getEntriesByName("ab", "measure").length,
);
console.log(JSON.stringify(ab.toJSON()));
try {
  performance.measure("x", "nope");
} catch (err) {
  console.log("missing mark", err.name);
}
try {
  performance.mark("neg", { startTime: -1 });
} catch (err) {
  console.log("negative", err.name);
}
try {
  performance.measure("y", { start: 1 }, "b");
} catch (err) {
  console.log("endMark with options", err.name);
}
try {
  performance.measure("w", { start: 1, end: 2, duration: 1 });
} catch (err) {
  console.log("all three", err.name);
}
const now = performance.mark("now");
console.log(now.startTime > 0, typeof now.startTime);
// its time is the clock's: out of the buffer before the sorted reads below
performance.clearMarks("now");
const plain = performance.measure("plain");
console.log(plain.startTime, plain.duration > 0);
performance.clearMeasures("plain");
const detail = { n: 1 };
const cloned = performance.mark("cloned", { startTime: 50, detail });
detail.n = 2;
console.log(cloned.detail.n, cloned.detail === detail);
performance.clearMarks("a");
console.log(performance.getEntriesByType("mark").map((x) => x.name).join(","));
performance.clearMarks();
performance.clearMeasures("ab");
console.log(performance.getEntriesByType("mark").length, performance.getEntriesByType("measure").map((x) => x.name).join(","));
performance.clearMeasures();
console.log(performance.getEntries().length);
const c = new PerformanceMark("ctor", { startTime: 3 });
console.log(c.name, c.startTime, performance.getEntries().length);
try {
  new (PerformanceMeasure as any)();
} catch (err) {
  console.log("measure ctor", err.name);
}
