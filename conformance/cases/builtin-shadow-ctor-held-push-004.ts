// A function that only reads the name off a constructor held in a
// const still makes every builtin method call in the program dispatch
// at run time; its answers and the typed pushes elsewhere are both
// right.
function received(v: any): string {
  if (typeof v === "object") {
    const ctor = v.constructor;
    if (ctor !== undefined && ctor !== null && typeof ctor.name === "string" && ctor.name.length > 0)
      return "an instance of " + ctor.name;
    return "an object";
  }
  return "type " + typeof v;
}
function read(q: string): string[] {
  const n: string[] = [];
  const s: string[] = q.split("&");
  for (let k = 0; k < s.length; k++) n.push(s[k]);
  return n;
}
class Point {
  x = 1;
}
const nums: number[] = [];
for (let i = 0; i < 4; i++) nums.push(i * 2);
console.log(received(new Point()), received([1]), received(Object.create(null)), received(3));
console.log(read("x&y&z").join(","), read("ab&cd").indexOf("cd"), nums.join(","));
