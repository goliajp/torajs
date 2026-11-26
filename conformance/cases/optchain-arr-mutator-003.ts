// A comma or a cast around an array place is that array:
// `xs!.pop()`, `(0, xs).pop()`, `(xs as number[]).shift()` mutate it.
// An assertion that lies (`xs!` on undefined or null) is the TypeError
// of reading a method off a nullish value.
const xs: number[] | undefined = [1, 2, 3] as number[] | undefined;
console.log(xs!.pop(), xs!.length);

const ys = [1, 2, 3];
console.log((0, ys).pop(), ys.length);

function castShift(a: number[] | undefined) {
  return (a as number[]).shift();
}
const zs = [7, 8];
console.log(castShift(zs), zs.length);

function lyingPop(a: number[] | undefined) {
  try {
    return a!.pop();
  } catch (e) {
    return e instanceof TypeError;
  }
}
console.log(lyingPop([1]), lyingPop(undefined));

function lyingShift(a: string[] | null) {
  try {
    return a!.shift();
  } catch (e) {
    return e instanceof TypeError;
  }
}
console.log(lyingShift(["a"]), lyingShift(null));

function lyingUnshift(a: number[] | undefined) {
  try {
    return a!.unshift(5);
  } catch (e) {
    return e instanceof TypeError;
  }
}
console.log(lyingUnshift([1]), lyingUnshift(undefined));
