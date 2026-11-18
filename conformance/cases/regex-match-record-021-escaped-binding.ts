// The binding leaves through a function's return value, and `compile`
// is called on it by a key built at run time: later matches use the
// recompiled pattern.

const re = /a/;
const k = ["comp", "ile"].join("");

function get(): any {
  return re;
}

function run(s: string): void {
  const m = s.match(re);
  if (m) console.log(m.index, m[0]);
  else console.log("miss");
}

run("axbx");
get()[k]("x", "g");
run("axbx");
get()[k]("b");
run("axbx");
