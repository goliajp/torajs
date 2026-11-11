// The scope of a binding named like a builtin is its own block or
// function and no wider (§14.2.2 / §10.2.11): the same call written
// outside it still reaches the builtin. A template substitution's
// ToString (§13.2.8.6) is the abstract operation, not a lookup of the
// name `String`, so a user `String` in scope does not supply it.

function viaParam(Number: any, String: any): any {
  return Number(4) + "|" + String(5);
}
function viaLocal(): any {
  const Math = { max: (a: any, b: any): any => "max:" + a + b };
  return Math.max(1, 2);
}

console.log(viaParam((v: any) => "p:" + v, (v: any) => "q:" + v));
console.log(viaLocal(), Math.max(1, 2));
{
  const Boolean = (v: any): any => "blk:" + v;
  console.log(Boolean(0));
}
console.log(Boolean(0), Number("4"), String(5));
{
  const String = (v: any): any => "user:" + v;
  const n = 6;
  console.log(`${n}!`, String(n));
}
for (const parseFloat of [(v: any): any => "loop:" + v]) {
  console.log(parseFloat("1.5"));
}
console.log(parseFloat("1.5"));
try {
  throw (v: any): any => "caught:" + v;
} catch (JSON: any) {
  console.log(JSON(1));
}
console.log(JSON.stringify([1]));
