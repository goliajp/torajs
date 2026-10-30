// A sloppy script whose class bodies are strict: a getter-only write
// inside a class method throws, the same write at the top level of the
// script is ignored.
var o = { get p() { return "a"; } };
class K {
  run(): string {
    try { o.p = "b"; return "no throw"; } catch (e) { return String(e instanceof TypeError); }
  }
  arrow(): string {
    const f = () => { o.p = "c"; return "no throw"; };
    try { return f(); } catch (e) { return "arrow " + String(e instanceof TypeError); }
  }
}
var k = new K();
console.log(k.run(), k.arrow());
o.p = "d";
console.log(o.p);
