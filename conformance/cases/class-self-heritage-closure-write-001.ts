// a closure made in a class's heritage and called after the class is
// built writes the class scope's own name, an immutable binding: in
// strict code (a class is always strict, §11.2.2) the write raises a
// TypeError (§9.1.1.1.5 step 5)
class Base {}
let pending: (() => void) | undefined = undefined;
function later(f?: () => void): any {
  if (f) pending = f;
  else if (pending) pending();
  return Base;
}
const seen: string[] = [];
try {
  class K extends later(() => {
    K = 1 as any;
  }) {}
  later();
  seen.push("decl " + typeof K);
} catch (e) {
  seen.push("decl " + (e instanceof TypeError));
}
try {
  const C = class K extends later(() => {
    K = 1 as any;
  }) {};
  later();
  seen.push("expr " + typeof C);
} catch (e) {
  seen.push("expr " + (e instanceof TypeError));
}
console.log(seen.join(", "));
