// spread arguments: a missing and an explicit undefined both take the default
const tag = "t";
function f(a: any, g = () => tag) {
  return a + ":" + g();
}
console.log(f(...([1] as any[])));
console.log(f(...([1, undefined] as any[])));
