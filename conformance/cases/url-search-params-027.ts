// each pair converts to a sequence<USVString> by
// CreateSequenceFromIterable, which never closes the pair's iterator:
// an element whose string conversion throws leaves `return` uncalled.
// the outer iterator is not closed either (WebIDL §3.2.21.1 "create a
// sequence from an iterable", step 3.3: converting an element has no
// IteratorClose on an abrupt completion)
let returns = 0;
let outerReturns = 0;
let nexts = 0;
const bad: any = {
  toString() {
    throw new TypeError("no string");
  },
};
const pair = (items: any[]): any => ({
  [Symbol.iterator]() {
    let i = 0;
    return {
      next() {
        nexts++;
        return i < items.length ? { value: items[i++], done: false } : { value: undefined, done: true };
      },
      return() {
        returns++;
        return {};
      },
    };
  },
});
const outer = (pairs: any[]): any => ({
  [Symbol.iterator]() {
    let i = 0;
    return {
      next() {
        return i < pairs.length ? { value: pairs[i++], done: false } : { value: undefined, done: true };
      },
      return() {
        outerReturns++;
        return {};
      },
    };
  },
});
const show = (tag: string, init: any) => {
  try {
    const p = new URLSearchParams(init);
    console.log(tag, p.toString());
  } catch (e) {
    console.log(tag, "threw", e instanceof TypeError);
  }
  console.log(tag, "returns", returns, "outer", outerReturns, "nexts", nexts);
};
show("a", outer([pair(["k", bad])]));
show("b", outer([pair([bad, "v", "w"])]));
show("c", outer([pair(["k", "v"]), pair(["x", "y", "z"])]));
show("d", outer([pair(["k", "v"]), 5]));
show("e", outer([pair(["k", "v"]), {}]));
show("f", outer([pair(["k", "v"]), pair(["s", "t"])]));
// the methods are called, not read for a `call` of their own
let calls = 0;
const own = (f: any): any => {
  f.call = () => {
    calls++;
    return { done: true };
  };
  return f;
};
const steps = (items: any[]): any =>
  own(function () {
    let i = 0;
    return {
      next: own(function () {
        return i < items.length ? { value: items[i++], done: false } : { done: true };
      }),
    };
  });
const odd: any = {};
odd[Symbol.iterator] = steps([{ [Symbol.iterator]: steps(["p", "q"]) }]);
console.log(new URLSearchParams(odd).toString(), calls);
