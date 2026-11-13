// a closure inside a function specialized per call (its parameter is
// untyped) stores a value its own types make `any` into a `let`
// (`push` stands down to the dynamic call once a builtin prototype is
// reachable): the clone's reads of that `let` are `any` too, so an
// index read and a compound write through it work
const protoNames = Object.getOwnPropertyNames(Object.prototype).join(",");
function run(value) {
  const statements = ["let a"];
  function add(call) {
    let idx = -1;
    idx = statements.push("a" + call) - 1;
    statements[idx] += ".done";
    console.log(statements[idx], idx);
  }
  for (const v of value) add(".add(" + v + ")");
  return statements.join(";") + " " + (protoNames.length > 0);
}
console.log(run(new Set([3, 4])));
