// A strict tail call whose callee is a call's result enters the
// callee's owned copy when the callee is a closure of the function the
// call sits in: the frame goes, and the reference the site held goes
// with the call.

function churn(): any {
  const keep: any[] = [];
  for (let i = 0; i < 2000; i++) {
    const tag = "junk" + i;
    keep.push((x: any): any => x + tag);
  }
  return keep.length;
}

// the callee returns itself through a helper, 100k rounds deep
let calls = 0;
(function f(n: any): any {
  if (n === 0) {
    calls += 1;
    return;
  }
  function getF(): any {
    return f;
  }
  return getF()(n - 1);
})(100000);
console.log("self", calls);

// the same through a tagged template
let tagged = "";
(function (): any {
  function getF(): any {
    return f;
  }
  function f(strs: any, n: any): any {
    if (n === 0) {
      tagged = "tag " + strs[0] + "|" + strs.length;
      return;
    }
    return getF()`a${n - 1}b`;
  }
  f(["x"], 100000);
})();
console.log(tagged);

// every round calls a fresh closure of its own function, and the only
// other holder lets go of it before the round reads its capture
const holder: { f: any } = { f: null };
let total = 0;
function make(k: number): any {
  const label = "k" + k;
  holder.f = function (n: any): any {
    holder.f = null;
    if (n % 20000 === 0) churn();
    total += label.length;
    if (n === 0) return label;
    return make(n)(n - 1);
  };
  return holder.f;
}
console.log("fresh", make(7)(100000), total);

// a call's result that is another function keeps the ordinary call
function other(n: any): any {
  return n === 0 ? "other done" : pick(n)(n - 1);
}
function pick(n: any): any {
  return n % 2 === 0 ? other : back;
}
function back(n: any): any {
  if (n === 0) return "back done";
  return pick(n)(n - 1);
}
console.log(back(1000), other(999));
