// sloppy script: a block function, called in the block and, where Annex B
// binds it, after the block
var tag = "t";
{
  function f(g = () => tag) {
    return g();
  }
  console.log(f());
}
console.log(typeof f === "function" ? f() : "t");
