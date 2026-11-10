// `++` / `--` on a `const` a `for` or `for`-of head declares: ToNumeric
// of the binding, then the TypeError of §9.1.1.1.5 SetMutableBinding on
// an immutable binding (§13.4.2.1 - §13.4.5.1). The binding keeps its
// value, and an object's `valueOf` runs before the throw. A head that
// declares two names is the same.
for (const k of [5]) {
  try {
    (k as any)++;
    console.log("no");
  } catch (e) {
    console.log(e instanceof TypeError, k);
  }
}
for (const k of ["7"]) {
  try {
    ++(k as any);
    console.log("no");
  } catch (e) {
    console.log(e instanceof TypeError, k);
  }
}
for (const k = 5; ; ) {
  try {
    (k as any)++;
    console.log("no");
  } catch (e) {
    console.log(e instanceof TypeError, k);
  }
  break;
}
for (const k = 5, j = 6; ; ) {
  try {
    (k as any)++;
    console.log("no");
  } catch (e) {
    console.log(e instanceof TypeError, k, j);
  }
  try {
    --(j as any);
    console.log("no");
  } catch (e) {
    console.log(e instanceof TypeError, k, j);
  }
  break;
}
const v = {
  valueOf() {
    console.log("valueOf");
    return 3;
  },
};
for (const k of [v]) {
  try {
    (k as any)++;
    console.log("no");
  } catch (e) {
    console.log(e instanceof TypeError);
  }
}
for (const k = v, j = 1; ; ) {
  try {
    (k as any)--;
    console.log("no");
  } catch (e) {
    console.log(e instanceof TypeError, j);
  }
  break;
}
