// URLSearchParams.prototype.toString replaced: the init still reads the list
const p = new URLSearchParams("a=1&b=2");
URLSearchParams.prototype.toString = function (): string {
  return "zz";
};
const c = new URLSearchParams(p);
console.log(c.get("a"), c.get("b"), c.size);
