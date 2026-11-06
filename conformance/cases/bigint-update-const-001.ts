// `++` / `--` on a bigint `const` written from a nested function:
// ToNumeric hands the BigInt back (§13.4.4.1), and §9.1.1.1.5 throws a
// TypeError when the stepped value is stored back. The binding keeps
// its value.
//
// The oracle is an `.expected` file rather than bun: bun refuses the
// program outright ("This assignment will throw because `fixed` is a
// constant"). node runs it and prints the same lines, with its own
// wording of the TypeError's message.
const fixed = 1n;
function stepFixed(): void {
  ++fixed;
}
try {
  stepFixed();
  console.log("prefix: NO THROW");
} catch (e: any) {
  console.log("prefix:", e.constructor.name, e.message);
}

function local(): bigint {
  const c = 2n;
  const step = () => c--;
  try {
    step();
    console.log("postfix: NO THROW");
  } catch (e: any) {
    console.log("postfix:", e.constructor.name, e.message);
  }
  return c;
}
console.log(local(), fixed);
