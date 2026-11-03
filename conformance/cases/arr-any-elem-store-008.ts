// two arrays of numbers each take an `any` element; one is then handed
// to a `number[]` parameter of an object literal method, the other is
// only read: the array the method never sees reads its element as given
const v: any = "q";
const a = [1, 2];
a.push(v);
const o = {
  f(xs: number[]) {
    return xs.length;
  },
};
console.log(o.f(a));
const b = [1, 2];
b.push(v);
console.log(b.length, b[2], typeof b[2], b.join("|"));
const c = [3];
c[1] = null as any;
console.log(c[1], typeof c[1]);
