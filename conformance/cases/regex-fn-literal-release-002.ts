"use strict";
// A regex literal passed in a tail call: the caller releases what it
// holds before the callee runs, and the callee still reads a live
// object.

function useRe(r: RegExp, s: string): string {
  return r.source + "/" + r.flags + ":" + r.test(s) + ":" + r.lastIndex;
}

function typedTail(s: string): string {
  return useRe(/a/g, s);
}

const anyUse: any = (r: any, s: any) => r.source + ":" + r.test(s) + ":" + r.lastIndex;

function anyTail(s: string): any {
  return anyUse(/b+/y, s);
}

function selfTail(n: number, acc: string): string {
  if (n === 0) return acc;
  const m = /x(\d)/.exec("x" + n);
  return selfTail(n - 1, acc + (m === null ? "?" : m[1]));
}

for (let i = 0; i < 3; i = i + 1) {
  console.log(typedTail("bab"), anyTail("bbx"), selfTail(4, ""));
}
