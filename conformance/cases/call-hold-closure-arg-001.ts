"use strict";
// a function argument read out of a place the callee overwrites stays
// alive for the whole call, and so does the environment it captured
const R: string = Date.now() > 0 ? "r" : "q";
function mkf(tag: string): () => string {
  const s = tag + R + "-captured-string";
  const pad = [s, s];
  return (): string => s + ":" + pad.join("");
}
function churnf(): number {
  const a: (() => string)[] = [];
  for (let i = 0; i < 400; i++) a.push(mkf("w" + i));
  return a.length;
}

let GF: (() => string) | null = mkf("global");
function fg(a: () => string): string {
  GF = null;
  churnf();
  return a();
}
console.log(fg(GF!));

let GN: (() => string) | null = mkf("nochurn");
function fn(a: () => string): string {
  GN = null;
  return a();
}
console.log(fn(GN!));

const FX: (() => string)[] = [mkf("element")];
function fe(a: () => string): string {
  FX.length = 0;
  churnf();
  return a();
}
console.log(fe(FX[0]));
