// an iterator step that is not an object is a TypeError, never a step
// whose done reads undefined: strings, symbols and bigints are heap
// values here, not objects
function stepping(v: any, method: string): any {
  const it: any = {
    next() {
      return method === "next" ? v : { value: 1, done: false };
    },
    throw(e: any) {
      return method === "throw" ? v : { value: "t", done: true };
    },
    return(r: any) {
      return method === "return" ? v : { value: r, done: true };
    },
  };
  const iterable: any = {};
  iterable[Symbol.iterator] = function () {
    return it;
  };
  return iterable;
}

function outcome(f: () => any): string {
  try {
    return "ok " + String(f());
  } catch (e) {
    return e instanceof TypeError ? "TypeError" : "other " + String(e);
  }
}

const nonobjs: any[] = [null, undefined, 1, true, "a", "a longer string", Symbol.iterator, 10n];

for (const v of nonobjs) {
  const iterable = stepping(v, "next");
  const label = typeof v;
  console.log(label, "spread", outcome(() => [...iterable].length));
  console.log(label, "for-of", outcome(() => {
    let n = 0;
    for (const x of iterable) {
      n++;
      if (n > 3) break;
    }
    return n;
  }));
  console.log(label, "destructure", outcome(() => {
    const [a] = iterable;
    return a;
  }));
  console.log(label, "Array.from", outcome(() => Array.from(iterable).length));
  console.log(label, "yield* next", outcome(() => {
    const g = function* () {
      yield* iterable;
    };
    return g().next().value;
  }));
  console.log(label, "yield* throw", outcome(() => {
    const src = stepping(v, "throw");
    const g = function* () {
      yield* src;
    };
    const gen = g();
    gen.next();
    return gen.throw(new Error("x")).value;
  }));
  console.log(label, "yield* return", outcome(() => {
    const src = stepping(v, "return");
    const g = function* () {
      yield* src;
    };
    const gen = g();
    gen.next();
    return gen.return(7).value;
  }));
}

// object steps keep delegating
const ok = stepping(null, "none");
const g = function* () {
  const r = yield* ok;
  return r;
};
const gen = g();
console.log(JSON.stringify(gen.next()));
console.log(JSON.stringify(gen.throw(new Error("x"))));
const gen2 = g();
gen2.next();
console.log(JSON.stringify(gen2.return(5)));
console.log(JSON.stringify(gen2.next()));
