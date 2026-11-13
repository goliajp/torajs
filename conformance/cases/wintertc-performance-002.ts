// A `performance` declared in a function keeps its own value there; the
// free reads outside it still reach the global object.
function report(performance: { toJSON(): string }): string {
  return performance.toJSON();
}
console.log(report({ toJSON: () => "own" }));
const g = performance;
console.log(typeof g.toJSON().timeOrigin, Object.prototype.toString.call(g));
