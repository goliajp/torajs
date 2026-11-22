// A binding whose array an `any` slot can reach reads as that slot
// does, whether it is annotated, unannotated, or bound by a
// destructuring pattern: writes from the any side read back through it.
const so: { a: number; bb: number } = { a: 1, bb: 2 };

function main() {
  const n1: string[] = "a,b,c".split(",");
  const u1: any = n1;
  u1[1] = { k: 1 };
  console.log("let-split", JSON.stringify(n1), typeof n1[1], n1.length);

  const [n2]: string[][] = ["a,b,c".split(",")];
  const u2: any = n2;
  u2.push("s");
  u2[1] = { k: 2 };
  console.log("array-pattern", JSON.stringify(n2), typeof n2[1], n2[3], n2.length);

  const { f: n3 }: { f: string[] } = { f: Object.keys(so) };
  const u3: any = n3;
  u3[1] = { k: 3 };
  console.log("object-pattern", JSON.stringify(n3), typeof n3[1], n3.length);

  const [n4]: string[][] = [Object.keys(so)];
  const u4: any = n4;
  u4[0] = { k: 4 };
  console.log("array-pattern-keys", JSON.stringify(n4), typeof n4[0], n4.length);

  const { f: n5 }: { f: string[] } = { f: "x,y".split(",") };
  const u5: any = n5;
  u5.push({ k: 5 });
  console.log("object-pattern-split", JSON.stringify(n5), typeof n5[2], n5.length);
}
main();
