// a closure made in a named class expression's heritage and called
// after the class is built reads the class scope's own name, which is
// initialized by then (§15.7.14 step 17): it answers the class, not
// the outer `const` of the same name that is still being initialized
class Base {}
let pending: (() => unknown) | undefined = undefined;
function later(f?: () => unknown): any {
  if (f) {
    pending = f;
    return Base;
  }
  return pending!();
}
try {
  const K = (class K extends (later(() => K), Base) {}, later());
  console.log(typeof K, K.name);
} catch (e) {
  console.log("threw", (e as Error).constructor.name);
}
