// a push spread whose receiver is not an array calls that receiver's
// own push once, with every element: an object literal, an alias of
// one, a parameter typed by one, a closure capture, a name an array
// uses elsewhere, a method's this, a block-scoped shadow
const ys: number[] = [1, 2, 3];

const o = {
  push(...items: number[]) {
    console.log("o.push", items.length);
    return 0;
  },
};
const p = {
  push: function (...a: number[]) {
    console.log("p.push", arguments.length, a.length);
    return 0;
  },
};
o.push(...ys);
o.push(0, ...ys);
p.push(...ys);

const alias = o;
alias.push(...ys);

function viaParam(r: typeof o): void {
  r.push(...ys);
}
viaParam(o);

function viaClosure(): () => void {
  const c = {
    push(...v: number[]) {
      console.log("c.push", v.length);
      return v.length;
    },
  };
  return () => {
    c.push(...ys);
  };
}
viaClosure()();

function arrayHere(): void {
  const xs: number[] = [9];
  xs.push(...ys);
  console.log("array", xs.length, xs.join(","));
}
function objectHere(): void {
  const xs = {
    push(...v: number[]) {
      console.log("object", v.length);
      return v.length;
    },
  };
  xs.push(...ys);
}
arrayHere();
objectHere();

const bag = {
  n: 0,
  push(...v: number[]) {
    this.n = this.n + v.length;
    return this.n;
  },
  fill(src: number[]) {
    this.push(...src);
  },
};
bag.fill(ys);
console.log("bag", bag.n);

const outer: number[] = [9];
{
  const outer = {
    push(...v: number[]) {
      console.log("inner", v.length);
      return 0;
    },
  };
  outer.push(...ys);
}
outer.push(...ys);
console.log("outer", outer.length, outer.join(","));
