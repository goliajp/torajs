// an object of the program's own whose replace method takes the
// regexp first and re-initialises it through a key built at run time:
// the string replace that follows sees the new pattern's groups
const s = process.argv[2] ?? "zbz";
const re = /(a)/;
const key = ["comp", "ile"].join("");
const obj = {
  replace(r: RegExp, cb: (m: string, p1: string) => string): string {
    (r as any)[key]("b");
    return "obj";
  },
};
console.log(obj.replace(re, (m: string, p1: string) => m + p1));
console.log(s.replace(re, (m: string, p1: string) => m + p1));
