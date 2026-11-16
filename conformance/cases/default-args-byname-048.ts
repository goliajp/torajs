// new.target hands the function on as a value
const tag = "t";
let saved: any;
function F(this: any, g = () => tag) {
  saved = new.target;
  this.v = g();
}
console.log(new (F as any)().v);
console.log(new saved().v);
