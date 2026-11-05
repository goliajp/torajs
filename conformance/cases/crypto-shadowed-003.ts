// A parameter, a catch binding, a local `let` and an arrow parameter
// named crypto shadow the host object only inside their own scope; the
// host object stays readable everywhere else.
function viaParam(crypto: string): string {
  return crypto;
}
console.log(viaParam("param"));
try {
  throw "caught";
} catch (crypto) {
  console.log(crypto);
}
function viaLet(): number {
  let crypto = 7;
  return crypto;
}
console.log(viaLet());
const viaArrow = (crypto: number): number => crypto * 2;
console.log(viaArrow(4));
console.log(typeof crypto.randomUUID());
console.log(crypto.randomUUID().length);
function outer(): number {
  return crypto.randomUUID().length;
}
console.log(outer());
