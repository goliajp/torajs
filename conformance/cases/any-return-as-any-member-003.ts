// A function that returns the call of one handing back a value of any
// kind, or a member of that call, keeps what the value is.
class H {
  s: string = "d";
}
const h = new H();
function g(): string {
  return (h as any).s;
}
function f(): string {
  return g();
}
function k(): number {
  return f().length;
}
let acc = 0;
for (let i = 0; i < 3; i++) acc += k();
console.log(typeof g(), typeof f(), acc);
