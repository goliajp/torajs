// a promise whose constructor is null: Promise.resolve wraps it, and the
// job's then rejects the wrapper with SpeciesConstructor's TypeError
var promise1: any = new Promise(function () {});
promise1.constructor = null;
var promise2 = Promise.resolve(promise1);
console.log(promise1 === promise2);
promise2.then(
  () => console.log("ful"),
  (e: any) => console.log("rej", e.constructor.name),
);
