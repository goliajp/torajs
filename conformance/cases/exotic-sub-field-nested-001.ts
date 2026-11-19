// Exotic subclasses with fields declared inside a function body.
function plain() {
  class Plain extends Map<number, number> {
    x = 1;
  }
  const i = new Plain([[1, 1]]);
  return [i.size, i.x].join(" ");
}
console.log(plain());

function local() {
  class Local extends Array<number> {
    tag = "local";
  }
  return new Local(1).tag;
}
class Top extends Array<number> {
  tag = "top";
}
console.log(new Top().tag, local());
