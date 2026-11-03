// A `var crypto` written inside a top-level block, a `try` or a
// `for (var … of …)` head hoists to the program's own top level: every
// read is that binding, never the host object.
console.log(typeof crypto);
const n: number = process.argv.length;
if (n > 0) {
  var crypto: any = { randomUUID: (): string => "if" };
}
console.log(crypto.randomUUID());
try {
  var crypto: any = { randomUUID: (): string => "try" };
} catch (e) {}
console.log(crypto.randomUUID());
const xs: any[] = [{ randomUUID: (): string => "for-of" }];
for (var crypto of xs) {
}
console.log(crypto.randomUUID());
