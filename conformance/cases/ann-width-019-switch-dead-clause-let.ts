// A `let` written in a switch clause after the clause has already left
// (return / break / throw / continue) is never initialized, yet it names
// its binding for every clause of the switch, next to a same-named
// binding outside the switch. A clause the switch jumps into
// past such a `let` writes the uninitialized binding and throws a
// ReferenceError; bun drops the unreachable `let` and writes the outer
// binding instead, so those calls are left out here. Where the `let` stays
// reachable (after an if/else that leaves on both arms, or ahead of the
// clause) the jump-in call is kept.

function viaReturn(k: number): number {
  let i: number = 0;
  switch (k) {
    default:
      return 0;
      let i: number = 2;
    case 1:
      i = 2.5;
  }
  return i;
}

function viaBreak(k: number): number {
  let i: number = 1;
  let t: number = 0;
  switch (k) {
    case 0:
      t = 7;
      break;
      let i: number = 2;
    case 1:
      i = 2.5;
      t = t + i;
  }
  return i + t;
}

function viaThrow(k: number): number {
  let i: number = 1;
  switch (k) {
    case 0:
      throw new RangeError("left");
      let i: number = 2;
    case 1:
      i = i + 0.5;
      return i;
  }
  return i;
}

function viaContinue(k: number): number {
  let i: number = 1;
  let t: number = 0;
  for (let n = 0; n < 2; n++) {
    switch (k) {
      case 0:
        t = t + 1;
        continue;
        let i: number = 2;
      case 1:
        i = 2.5;
        t = t + i;
    }
  }
  return i + t;
}

function viaBlock(k: number): number {
  let i: number = 3;
  switch (k) {
    case 0: {
      return 9;
    }
      let i: number = 2;
    case 1:
      i = 0.5;
      return i;
  }
  return i;
}

function viaIfElse(k: number): number {
  let i: number = 4;
  switch (k) {
    case 0:
      if (k < 1) return 10;
      else return 20;
      let i: number = 2;
    case 1:
      i = 1.5;
      return i;
  }
  return i;
}

function fallInto(k: number): number {
  let i: number = 1;
  switch (k) {
    case 0:
      let i: number = 2;
    case 1:
      i = i + 0.5;
      return i;
  }
  return i;
}

function run(tag: string, k: number): void {
  try {
    let r: number = 0;
    if (tag === "return") r = viaReturn(k);
    else if (tag === "break") r = viaBreak(k);
    else if (tag === "throw") r = viaThrow(k);
    else if (tag === "continue") r = viaContinue(k);
    else if (tag === "block") r = viaBlock(k);
    else if (tag === "ifelse") r = viaIfElse(k);
    else r = fallInto(k);
    console.log(tag, k, r);
  } catch (e) {
    console.log(tag, k, (e as Error).name);
  }
}

for (const tag of ["return", "break", "throw", "continue", "block"]) {
  run(tag, 0);
  run(tag, 5);
}
for (const tag of ["ifelse", "fall"]) {
  for (const k of [0, 1, 5]) {
    run(tag, k);
  }
}
