// A for-of over a typed generator owes it a `return()` only when a
// `break` stops the loop early (§7.4.9, §14.7.5.7). A `break` that
// targets a nested switch or an inner loop, and a `continue`, leave the
// loop running; the generator's `finally` shows whether a close ran.

const log: string[] = [];

function* range(tag: string, end: number) {
  try {
    for (let i = 0; i < end; i = i + 1) yield i;
  } finally {
    log.push(tag + ":finally");
  }
}

let sum = 0;
for (const v of range("natural", 4)) sum = sum + v;
console.log("natural", sum, log.join("|"));

log.length = 0;
for (const v of range("break", 9)) {
  if (v === 2) break;
}
console.log("break", log.join("|"));

log.length = 0;
let s2 = 0;
for (const v of range("switch", 4)) {
  switch (v) {
    case 1:
      break;
    default:
      s2 = s2 + v;
  }
}
console.log("switch", s2, log.join("|"));

log.length = 0;
let s3 = 0;
for (const v of range("inner", 3)) {
  for (let j = 0; j < 10; j = j + 1) {
    if (j === v) break;
    s3 = s3 + 1;
  }
}
console.log("inner", s3, log.join("|"));

log.length = 0;
let s4 = 0;
for (const v of range("continue", 5)) {
  if (v % 2 === 0) continue;
  s4 = s4 + v;
}
console.log("continue", s4, log.join("|"));

log.length = 0;
outer: for (const a of range("outer", 3)) {
  for (const b of range("nested", 3)) {
    if (b === 1) continue outer;
    if (a === 2) break outer;
  }
}
console.log("labeled", log.join("|"));

log.length = 0;
for (const v of range("try", 9)) {
  try {
    if (v === 1) break;
  } finally {
    log.push("body:" + v);
  }
}
console.log("try", log.join("|"));

log.length = 0;
const items: any = [1, 2, 3];
let s5 = 0;
for (const v of items) s5 = s5 + v;
for (const v of items) {
  if (v === 2) break;
}
console.log("any", s5);
