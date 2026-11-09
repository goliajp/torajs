// a class whose name is not ascii prints it whole: as the prefix of an
// instance, as the class object, in its source text, and as the name an
// instance of a subclass shows of its parent; `instanceof` across two
// such classes compares the whole names. bun answers String(Ünïcode)
// with the identifier escaped (`class \u{dc}n\u{ef}code`); the
// expected line is the source text as written, which is what
// Function.prototype.toString returns (§20.2.3.5 step 2)
class Ünïcode {
  x = 1;
}
class 名前クラス extends Ünïcode {
  y = 2;
}
class Ast𝒳ral {}
const u = new Ünïcode();
console.log(u);
console.log(Ünïcode, 名前クラス, Ast𝒳ral);
console.log(String(Ünïcode));
console.log(new 名前クラス());
console.log(new Ast𝒳ral());
console.log(Ünïcode.name, Ünïcode.name.length, 名前クラス.name.length, Ast𝒳ral.name.length);
console.log(new 名前クラス() instanceof Ünïcode, u instanceof 名前クラス);
const a: any = u;
console.log(a, a.constructor.name);
