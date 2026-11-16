// An array of objects with a number field written through a view whose
// field is `any`: the number view reads back what was written, of any
// kind, from the same element.
const arr: { n: number }[] = [{ n: 1 }, { n: 1 }, { n: 1 }, { n: 1 }];
const anyArr: { n: any }[] = arr;
anyArr[0].n = 2;
anyArr[1].n = "x";
anyArr[2].n = "a longer string";
anyArr[3].n = { k: 1 };
for (const o of arr) console.log(JSON.stringify(o.n), typeof o.n);
console.log(arr[0].n + 1, anyArr[3].n.k, anyArr[1] === arr[1]);
