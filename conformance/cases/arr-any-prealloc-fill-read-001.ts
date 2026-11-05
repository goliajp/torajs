// An any[] minted with holes (new Array(n), an elision) and then filled
// keeps its slot-hole mark: reads of it must answer the stored values,
// a slot emptied again by delete must read as absent (undefined, or the
// prototype's element), and a filled slot must win over the prototype.
function sum(a: any[], rounds: number): any {
  let t: any = 0;
  for (let r = 0; r < rounds; r++) {
    for (let i = 0; i < a.length; i++) t = t + a[i];
  }
  return t;
}
function modSum(a: any[], n: number): any {
  let t: any = 0;
  for (let i = 0; i < n; i++) t = t + a[i % a.length];
  return t;
}
function show(tag: string, a: any[]): void {
  let s = "";
  for (let i = 0; i < a.length; i++) s += String(a[i]) + (i in a ? "" : "?") + ",";
  console.log(tag, a.length, s);
}

const pre: any[] = new Array(6);
for (let j = 0; j < 6; j++) pre[j] = j + 0.5;
show("prealloc", pre);
console.log("sum prealloc", sum(pre, 3), modSum(pre, 100));

const mixed: any[] = new Array(5);
mixed[0] = 1; mixed[1] = "two"; mixed[2] = null; mixed[3] = false; mixed[4] = 4;
show("mixed", mixed);
console.log("mixed reads", mixed[0], mixed[1], mixed[2], mixed[3], mixed[4], mixed[5]);

const lit: any[] = [1, , 3];
lit[1] = 2;
show("elision filled", lit);
console.log("sum elision filled", sum(lit, 2));

const del: any[] = new Array(4);
for (let j = 0; j < 4; j++) del[j] = j * 10;
delete del[2];
show("filled then delete", del);
console.log("delete reads", del[0], del[1], del[2], del[3], 2 in del);
let undef = 0;
for (let i = 0; i < del.length; i++) if (del[i] === undefined) undef++;
console.log("delete undefined count", undef);
del[2] = 25;
show("refilled", del);
console.log("sum refilled", sum(del, 1));

// a loop that empties and refills slots while it reads
const live: any[] = new Array(4);
for (let j = 0; j < 4; j++) live[j] = j + 1;
let seen = "";
for (let i = 0; i < 8; i++) {
  const k = i % 4;
  seen += String(live[k]) + ";";
  if (i === 2) delete live[1];
  if (i === 6) live[1] = "back";
}
console.log("live", seen);

(Array.prototype as any)[1] = "P";
(Array.prototype as any)[3] = 33;
const pp: any[] = new Array(4);
for (let j = 0; j < 4; j++) pp[j] = j;
show("proto filled prealloc", pp);
console.log("proto filled reads", pp[0], pp[1], pp[2], pp[3], sum(pp, 2));
delete pp[1];
show("proto after delete", pp);
console.log("proto delete reads", pp[1], pp[3], sum(pp, 1));
const half: any[] = new Array(4);
half[0] = "a"; half[2] = "c";
show("proto half filled", half);
console.log("proto forEach", (() => { let s = ""; pp.forEach((v: any, i: any) => s += i + "=" + v + ";"); return s; })());
console.log("proto map", pp.map((v: any) => v));
console.log("proto spread", [...pp], [...half]);
console.log("proto find", pp.find((v: any) => v === "P"), half.findIndex((v: any) => v === "P"));
console.log("proto some", pp.some((v: any) => v === 33), pre.every((v: any) => v !== undefined));
delete (Array.prototype as any)[1];
delete (Array.prototype as any)[3];
show("after proto", pp);
const srt: any[] = new Array(5);
srt[0] = 3; srt[1] = 1; srt[2] = 2; srt[3] = 5; srt[4] = 4;
srt.sort();
show("sorted prealloc", srt);
