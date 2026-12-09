// a receiver that started as an array literal and was later given
// something else: assigned directly, from a closure, by destructuring
const ys: number[] = [1, 2, 3];
const custom = {
  push(...a: number[]) {
    console.log("custom", a.length);
    return a.length;
  },
};

let r: any = [];
r = custom;
r.push(...ys);

let s = [];
s = custom as any;
s.push(...ys);

let q: any = [];
const swap = () => {
  q = custom;
};
swap();
q.push(0, ...ys);

let d: any = [];
[d] = [custom];
d.push(...ys);

const keep: any = [0];
keep.push(...ys);
console.log("keep", keep.length, keep.join(","));
