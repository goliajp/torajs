let [__a, __b] = [1, 2];
const { __c } = { __c: 30 };
export function sum(): number {
  return __a + __b + __c;
}
console.log("m runs", __a, __b, __c);
