// a class method's optional parameter is no parameter of a built-in
// method that shares its name: the array's push gets what was written
class Sink {
  text = "";
  n = 0;
  push(a: string, enc?: string) {
    this.text += (enc === undefined ? a : enc + ":" + a) + ";";
    this.n += 1;
    return this.n;
  }
}
const xs: number[] = [];
console.log(xs.push(1), xs.push(2, 3), xs.length, xs.join(","));
const s = new Sink();
console.log(s.push("a"), s.push("b", "hex"), s.text);
const ys: string[] = ["z"];
ys.push("y");
console.log(ys.length, ys.join(","));
