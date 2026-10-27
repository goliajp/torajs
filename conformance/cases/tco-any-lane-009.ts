// A call in tail position as the right operand of `&&` / `||`
// (§15.10.2) in a function that has an owned copy (each one also
// returns such a call directly): the answer is the call's, 10k rounds
// deep.

let rounds = 0;
const all = function (n: any): any {
  rounds += 1;
  if (n % 5 === 4) return getAll()(n - 1);
  return n === 0 || (n > 0 && getAll()(n - 1));
};
function getAll(): any {
  return all;
}
console.log("or-and", all(10000), rounds);

const firstFalse = function (n: any): any {
  if (n === 0) return 0;
  if (n % 5 === 4) return getFirst()(n - 1);
  return n % 7 !== 0 && getFirst()(n - 1);
};
function getFirst(): any {
  return firstFalse;
}
console.log("and", firstFalse(10000), firstFalse(13));

let acc = 0;
const fallback = function (n: any): any {
  if (n === 0) return acc;
  acc += 1;
  if (n % 5 === 4) return getFallback()(n - 1);
  return (n % 1000 === 0 && null) || getFallback()(n - 1);
};
function getFallback(): any {
  return fallback;
}
console.log("or", fallback(10000));
