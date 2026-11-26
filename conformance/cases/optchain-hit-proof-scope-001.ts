// A guard that runs inside the hit branch of `xs?.m(...)` proves `xs`
// present only on that branch. Past the join `xs` may still hold
// undefined, so `xs!.length` must throw the TypeError, not read the
// absent value as an array.
function viaParam(xs: number[] | undefined) {
  xs?.push(1, 2);
  try {
    console.log(xs!.length);
  } catch (e) {
    console.log(e instanceof TypeError);
  }
}
viaParam(undefined);
viaParam([5]);

function viaBlockLet(flag: boolean) {
  {
    let xs: number[] | undefined = flag ? [1] : undefined;
    xs?.push(1, 2);
    try {
      console.log(xs!.length);
    } catch (e) {
      console.log(e instanceof TypeError);
    }
  }
}
viaBlockLet(false);
viaBlockLet(true);

function viaJoin(flag: boolean) {
  {
    let xs: number[] | undefined = flag ? [1] : undefined;
    xs?.push(1, 2);
    try {
      console.log(xs!.join(","));
    } catch (e) {
      console.log(e instanceof TypeError);
    }
  }
}
viaJoin(false);
viaJoin(true);
