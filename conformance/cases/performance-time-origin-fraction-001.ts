// performance.timeOrigin is a double with a fractional part: returned
// from a function or kept in an object field it is the same value the
// bare read gives, not the value with its fraction dropped.
function origin(): number {
  return performance.timeOrigin;
}
function wrap(): { t: number } {
  return { t: performance.timeOrigin };
}
const a = performance.timeOrigin;
console.log(origin() === a, wrap().t === a, origin() - a, wrap().t - a);
const xs: number[] = [];
xs.push(performance.timeOrigin);
console.log(xs[0] === a);
