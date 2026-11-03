// A user function whose name starts with `__new_` is not a class
// factory: an `any` argument into its `number` / `boolean` parameter
// binds the value as passed (§10.2.1.3).

function __new_thing(x: number): string {
  return typeof x + ":" + (x + 1)
}
function __new_flag(b: boolean): string {
  return typeof b + ":" + b
}
const s: any = "5"
const one: any = 1
console.log(__new_thing(s), __new_thing(one), __new_flag(one), __new_flag(s))
