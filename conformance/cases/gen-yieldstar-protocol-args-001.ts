// An object literal's `next` / `throw` / `return` that read `arguments`
// keep them when a generator delegates to the object with `yield*`:
// the delegation reads the methods off its lifted iterator and calls
// them through the any lane, as a for-of loop's close does.
var nextArgs: any, nextThis: any, throwArgs: any, returnArgs: any;
var spy = {
  next: function () {
    nextArgs = arguments;
    nextThis = this;
    return { value: 1, done: false };
  },
  throw: function () {
    throwArgs = arguments;
    return { value: 2, done: false };
  },
  return: function () {
    returnArgs = arguments;
    return { value: 3, done: true };
  },
};
var spyIterable: any = {};
spyIterable[Symbol.iterator] = function () {
  return spy;
};
function* g() {
  yield* spyIterable;
}
var iter = g();
iter.next(9876);
console.log(nextArgs.length, nextArgs[0], nextThis === spy);
iter.next("b");
console.log(nextArgs.length, nextArgs[0]);
console.log(JSON.stringify(iter.throw("e")), throwArgs.length, throwArgs[0]);
console.log(JSON.stringify(iter.return("r")), returnArgs.length, returnArgs[0]);
