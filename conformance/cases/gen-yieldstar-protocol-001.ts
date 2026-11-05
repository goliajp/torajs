// `yield* src` in a sync generator runs the delegation protocol
// (§27.5.3.2): `next` read once and called with one argument, a
// `throw(e)` / `return(v)` resumption forwarded to the inner iterator's
// `throw` / `return` (read only when needed), a missing `throw` closing
// the iterator before the TypeError, a done step's `value` getter run
// once and its throw reaching the delegating body, a non-object step or
// iterator a TypeError.

function iterable(it: any): any {
  const o: any = {};
  o[Symbol.iterator] = function () { return it; };
  return o;
}

// a done step's throwing `value` getter is the body's throw
const r1 = Object.defineProperty({ done: true }, "value", { get() { throw 1; } });
function* g1() {
  try { yield* iterable({ next: () => r1 }); } catch (e) { console.log("caught", e); }
}
console.log(JSON.stringify(g1().next()));

// next: read once, called with the received value, `this` = iterator
let nextReads = 0;
const it2: any = {
  n: 0,
  get next() {
    nextReads++;
    return function (this: any) {
      console.log("next args", arguments.length, arguments[0], this === it2);
      this.n++;
      return this.n < 3 ? { value: this.n * 10, done: false } : { value: "fin", done: true };
    };
  },
};
function* g2() {
  const v = yield* iterable(it2);
  console.log("yield* value", v);
}
const i2 = g2();
console.log(JSON.stringify(i2.next("a")), JSON.stringify(i2.next("b")), JSON.stringify(i2.next("c")));
console.log("next reads", nextReads);

// throw(e) forwards to the inner `throw`; its done step is the yield*'s value
let throwReads = 0;
const it3: any = {
  next() { return { value: 1, done: false }; },
  get throw() {
    throwReads++;
    return function (x: any) { console.log("inner throw got", x, arguments.length); return { value: "t-done", done: true }; };
  },
};
function* g3() {
  const v = yield* iterable(it3);
  console.log("after throw", v);
  yield "tail";
}
const i3 = g3();
i3.next();
console.log("throw reads before", throwReads);
console.log(JSON.stringify(i3.throw("E")));
console.log("throw reads after", throwReads);

// a throwing `throw` getter: caught around the yield*
const it4: any = { next() { return { value: 1, done: false }; } };
Object.defineProperty(it4, "throw", { get() { throw "get-throw"; } });
function* g4() {
  try { yield* iterable(it4); } catch (e) { console.log("caught", e); }
}
const i4 = g4();
i4.next();
console.log(JSON.stringify(i4.throw("x")));

// no `throw`: the iterator is closed, then a TypeError
const it5: any = {
  next() { return { value: 1, done: false }; },
  return() { console.log("closed", arguments.length); return {}; },
};
function* g5() {
  try { yield* iterable(it5); } catch (e: any) { console.log("caught", e instanceof TypeError); }
}
const i5 = g5();
i5.next();
console.log(JSON.stringify(i5.throw("x")));

// return(v) forwards to the inner `return`; a done step completes with its value
const it6: any = {
  next() { return { value: 1, done: false }; },
  return(x: any) { console.log("inner return got", x); return { value: "r-done", done: true }; },
};
function* g6() {
  try { yield* iterable(it6); console.log("not here"); } finally { console.log("finally runs"); }
}
const i6 = g6();
i6.next();
console.log(JSON.stringify(i6.return("R")));
console.log(JSON.stringify(i6.next()));

// return(v) whose inner step is not done keeps delegating
let k7 = 0;
const it7: any = {
  next() { return { value: "n" + k7++, done: false }; },
  return(x: any) { return { value: "still-" + x, done: false }; },
};
function* g7() { yield* iterable(it7); }
const i7 = g7();
i7.next();
console.log(JSON.stringify(i7.return("R")), JSON.stringify(i7.next()));

// no `return`: the generator completes with v
function* g8() { yield* iterable({ next() { return { value: 1, done: false }; } }); }
const i8 = g8();
i8.next();
console.log(JSON.stringify(i8.return("v8")), JSON.stringify(i8.next()));

// a non-object step and a non-object iterator are TypeErrors
function* g9() { yield* iterable({ next() { return 5; } }); }
try { g9().next(); } catch (e: any) { console.log("step", e instanceof TypeError); }
function* g10() { yield* iterable(7); }
try { g10().next(); } catch (e: any) { console.log("iterator", e instanceof TypeError); }
