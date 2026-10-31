// An arrow written inside a generic body over the body's type
// parameter: a field initializer typed by the field, one assigned in
// the constructor, one local to a method or a generic function.
class G<T> {
  each: (v: T) => void = (v) => { console.log("each", v); };
  run(v: T): void { this.each(v); }
}
new G<number>().run(1);
const gs = new G<string>();
gs.run("y");
gs.each = (v) => { console.log("g", v); };
gs.run("z");
new G<number>().each(2);

class H<T> {
  each: (v: T) => void;
  constructor() { this.each = (v: T) => { console.log("h", v); }; }
  twice(v: T): void { const f = (x: T) => { this.each(x); }; f(v); f(v); }
}
const h = new H<boolean>();
h.each(true);
h.twice(false);

function w<T>(v: T): T[] { const f = (x: T): T[] => [x, x]; return f(v); }
console.log(w(3), w("s").join("+"));
