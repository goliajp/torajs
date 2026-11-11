// an immediate that throws ends the process with 1, after the jobs that
// are ready without waiting: the rest of its turn and the next turn's
//
// exit-code: 1
setImmediate(() => {
  console.log("a throws");
  throw new Error("boom");
});
setImmediate(() => console.log("b, same turn"));
setImmediate(() => setImmediate(() => console.log("c, next turn")));
