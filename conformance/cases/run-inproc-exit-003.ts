// process.exit(42) from inside a promise callback, with output from
// the synchronous part and the callback both flushed
//
// exit-code: 42
console.log("sync");
Promise.resolve(7).then((v) => {
  console.log("then", v);
  process.exit(42);
});
console.log("after then");
