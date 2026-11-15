// An array of objects with a number field seen as an array of objects
// with an `any` field: both names are one array, and the `any` view
// reads each field off the element it holds.
const arr: { n: number }[] = [{ n: 1 }, { n: 1.5 }, { n: 2 }];
const anyArr: { n: any }[] = arr;
console.log(anyArr[0].n, anyArr === arr, typeof anyArr[1].n);
console.log(anyArr.map((o) => o.n).join(","), arr[2].n);
