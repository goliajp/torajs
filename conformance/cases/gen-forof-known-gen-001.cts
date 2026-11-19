// A generator iterating another generator with for-of: `break`, an
// outer `return()` inside the loop, and recursion (§14.7.5.7, §27.5).

function* inner1() {
  try {
    yield 1;
    yield 2;
    yield 3;
  } finally {
    console.log("fin");
  }
}
function* outer1() {
  for (const v of inner1()) {
    if (v === 2) break;
    yield v;
  }
  yield 9;
}
console.log([...outer1()].join(","));

function* inner2() {
  try {
    yield 1;
    yield 2;
  } finally {
    console.log("fin");
  }
}
function* outer2() {
  for (const v of inner2()) {
    yield v;
  }
}
var it = outer2();
console.log(it.next().value);
console.log(JSON.stringify(it.return(5)));

function* cd(n) {
  if (n > 0) {
    yield n;
    for (const v of cd(n - 1)) yield v;
  }
}
console.log([...cd(3)].join(","));
