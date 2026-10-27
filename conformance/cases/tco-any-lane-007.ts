// A throw at the bottom of a deep chain of owned-copy tail calls: the
// frames are gone when it is thrown, the catch outside the chain takes
// it, and the closure the chain ran through keeps working with its
// captures intact.

function makeDeep(tag: string, state: any): any {
  let hits = 0;
  const f = function (n: any): any {
    if (n === 0) {
      hits += 1;
      if (state.k % 3 === 0) throw new Error(tag + state.k);
      return hits;
    }
    return get()(n - 1);
  };
  function get(): any {
    return f;
  }
  return f;
}

// 1000 chains of 1000 rounds each, every third one ending in a throw
const state: any = { k: 0 };
const deep = makeDeep("bottom ", state);
let caught = 0;
let last: any = 0;
let message = "";
for (let k = 0; k < 1000; k++) {
  state.k = k;
  try {
    last = deep(1000);
  } catch (e: any) {
    caught += 1;
    message = e.message;
  }
}
console.log("caught", caught, "last", last, message);

// one chain 100k rounds deep that throws, then the same closure again
state.k = 3;
try {
  deep(100000);
} catch (e: any) {
  console.log("deep", e.message);
}
state.k = 1;
console.log("after", deep(100000));

// a value the chain throws rather than an error, rethrown by an inner
// catch around the first call only
function makeThrowing(): any {
  let rounds = 0;
  const g = function (n: any): any {
    rounds += 1;
    if (n === 0) throw rounds;
    return pick()(n - 1);
  };
  function pick(): any {
    return g;
  }
  return g;
}
const thrower = makeThrowing();
let seen: any = null;
for (let i = 0; i < 3; i++) {
  try {
    try {
      thrower(50000);
    } catch (v: any) {
      throw v + 1;
    }
  } catch (v: any) {
    seen = v;
  }
}
console.log("rethrown", seen);
