// `++` / `--` on a `const` at its declaring level: §13.4.2.1 - §13.4.5.1 run
// GetValue and ToNumeric on the binding, then PutValue reaches
// §9.1.1.1.5 SetMutableBinding on an immutable binding, a TypeError in
// strict and sloppy code alike. The binding keeps its value. Under
// `as any` the operand is not a number, which tsc accepts.
//
// The oracle is an `.expected` file rather than bun: bun refuses the
// program outright ("This assignment will throw because `k` is a
// constant").
const k: string = "5";
try {
  (k as any)++;
  console.log("NO THROW");
} catch (e: any) {
  console.log("string postfix:", e instanceof TypeError, k);
}
try {
  --(k as any);
  console.log("NO THROW");
} catch (e: any) {
  console.log("string prefix:", e instanceof TypeError, k);
}

const n = 5;
try {
  n++;
  console.log("NO THROW");
} catch (e: any) {
  console.log("number:", e instanceof TypeError, n);
}

const big = 5n;
try {
  big--;
  console.log("NO THROW");
} catch (e: any) {
  console.log("bigint:", e instanceof TypeError, big);
}

// ToNumeric runs before the throw
const o = {
  valueOf(): number {
    console.log("valueOf");
    return 1;
  },
};
try {
  (o as any)++;
  console.log("NO THROW");
} catch (e: any) {
  console.log("object:", e instanceof TypeError);
}

function local(): void {
  const c: boolean = true;
  try {
    ++(c as any);
    console.log("NO THROW");
  } catch (e: any) {
    console.log("local:", e instanceof TypeError, c);
  }
}
local();

let shadow = 0;
{
  const shadow = 1;
  try {
    shadow++;
  } catch (e: any) {
    console.log("block:", e instanceof TypeError, shadow);
  }
}
shadow++;
console.log("outer let:", shadow);
