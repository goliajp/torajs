// A strict tail call through an `any` receiver's method: the method is
// read off an object, which the callee can change while it runs, so the
// call holds what it enters. A closure of the function the call sits in
// enters that function's owned copy and the frame goes; anything else
// is the ordinary method call.

function churn(): any {
  const keep: any[] = [];
  for (let i = 0; i < 2000; i++) {
    const tag = "junk" + i;
    keep.push((x: any): any => x + tag);
  }
  return keep.length;
}

// 100k rounds through an own property, both arms of a conditional
let calls = 0;
const o: any = {};
o.step = function (n: any): any {
  if (n === 0) {
    calls += 1;
    o.last = "done";
    return o.last;
  }
  return n % 2 === 0 ? o.step(n - 1) : o.step2(n - 1);
};
o.step2 = o.step;
console.log("own", o.step(100000), calls);

// the method drops the object's hold on itself, makes closures of its
// own size, and reads its capture; the next round's object is a local
// whose method only that object holds
function mk(label: string): any {
  const box: any = {};
  const run = function (n: any): any {
    Object.assign(box, { run: null });
    if (n % 25000 === 0) churn();
    if (n === 0) return label + " end";
    const next: any = mk(label);
    return next.run(n - 1);
  };
  Object.assign(box, { run });
  return box;
}
const first: any = mk("cap").run;
console.log(first(100000));

// a method that is not a closure of the caller's function, a builtin
// method, and a missing one
const p: any = {
  other(n: any): any {
    return "other " + n;
  },
};
function viaOther(n: any): any {
  return p.other(n + 1);
}
function viaBuiltin(s: any): any {
  return s.charAt(1);
}
function viaMissing(x: any): any {
  return x.nope(1);
}
console.log(viaOther(1), viaBuiltin("xyz"));
try {
  viaMissing({});
} catch (e) {
  console.log("missing", e instanceof TypeError);
}

// the same three from closures, which have an owned copy: the call is
// the shim's, over a receiver the site holds
const holder: any = {};
holder.other = function (n: any): any {
  return p.other(n + 2);
};
holder.builtin = function (s: any): any {
  return s.charAt(2);
};
holder.missing = function (x: any): any {
  return x.nope(1);
};
console.log(holder.other(1), holder.builtin("xyz"));
try {
  holder.missing({});
} catch (e) {
  console.log("missing", e instanceof TypeError);
}
// a method that replaces itself before the last round: the site enters
// what the object holds at the call
const swap: any = {};
const last = function (m: any): any {
  return "last " + m;
};
swap.go = function (n: any): any {
  if (n === 1) swap.go = last;
  return swap.go(n - 1);
};
console.log(swap.go(50000));
