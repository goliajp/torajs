// A loop whose variable a closure writes leaves the loop by break,
// continue, return, throw or a labelled jump. A split loop over the same
// name that runs afterwards, its variable captured by a closure, keeps
// its own binding.
function again(tag: string): string {
  const got: string[] = [];
  for (const p of "ab,c,def".split(",")) {
    const read = () => p + "|";
    got.push(read(), String(p.length), String(p.charCodeAt(0)));
  }
  return tag + " " + got.join(" ");
}

const arr = ["ab", "c", "def"];

for (let p of arr) {
  const grow = () => {
    p = p + "~";
  };
  grow();
  if (p.length > 2) break;
}
console.log(again("break"));

for (let p of arr) {
  const grow = () => {
    p = p + "~";
  };
  grow();
  if (p.length < 3) continue;
  grow();
}
console.log(again("continue"));

function first(): string {
  for (let p of arr) {
    const grow = () => {
      p = p + "~";
    };
    grow();
    if (p.length === 2) return p;
  }
  return "";
}
console.log(first(), again("return"));

try {
  for (let p of arr) {
    const grow = () => {
      p = p + "~";
    };
    grow();
    if (p === "c~") throw new Error(p);
  }
} catch (e) {
  console.log("caught", (e as Error).message);
}
console.log(again("throw"));

outer: for (let i = 0; i < 2; i++) {
  for (let p of arr) {
    const grow = () => {
      p = p + "~";
    };
    grow();
    if (p === "ab~") continue outer;
  }
}
outer2: for (const q of [1, 2]) {
  for (let p of arr) {
    const grow = () => {
      p = p + String(q);
    };
    grow();
    break outer2;
  }
}
console.log(again("label"));

for (let p of "x,yy".split(",")) {
  const grow = () => {
    p = p + "~";
  };
  grow();
  if (p.length > 1) break;
}
const inline: string[] = [];
for (const p of "ab,c".split(",")) {
  const read = () => p + "|";
  inline.push(read(), String(p.length));
}
console.log("split then split", inline.join(" "));
