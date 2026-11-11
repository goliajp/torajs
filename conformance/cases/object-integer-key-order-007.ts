// Object spread and destructuring rest copy through CopyDataProperties
// (§7.3.25), which reads the source's keys in [[OwnPropertyKeys]]
// order: a getter under an integer key runs before the string-keyed
// ones, whatever order the literal declared them in.
const g = {
  get a() {
    console.log("get a");
    return 1;
  },
  get 1() {
    console.log("get 1");
    return 2;
  },
  b: 3,
  get 0() {
    console.log("get 0");
    return 4;
  },
};
const c = { ...g };
console.log(JSON.stringify(c));
console.log(Object.keys(c).join("|"));
const { b, ...rest } = g;
console.log(b, JSON.stringify(rest));

const t = { x: 1, 5: "five", y: 2, 3: "three" };
const u = { ...t };
console.log(Object.keys(u).join("|"));
console.log(JSON.stringify({ z: 0, ...t }));
