// A split loop's variable shares its name with a binding a closure
// writes — an earlier loop's variable, or an outer `let` still live.
// The split loop's own slot is a plain view, not a capture box, so
// closing the loop must not release it as one.
const arr = ["ab", "c"];
const seen: string[] = [];
for (let p of arr) {
  const grow = () => {
    p = p + "~";
  };
  grow();
  seen.push(p);
}
const lens: number[] = [];
for (const p of "ab,c,def".split(",")) {
  lens.push(p.length, p.charCodeAt(0));
}
console.log(seen.join(" "), lens.join(" "));

function outer(src: string): string {
  let q = "q";
  const bump = () => {
    q = q + "!";
  };
  bump();
  let acc = "";
  for (const q of src.split(",")) {
    acc += q + "|";
  }
  bump();
  return acc + q;
}
console.log(outer("x,yy,zzz"));
