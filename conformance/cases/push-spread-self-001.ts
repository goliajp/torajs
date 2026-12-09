// an array appended to itself through a spread: the appended
// elements are the ones it had when the call began
const n1: number[] = [1, 2];
n1.push(...n1);
console.log(n1.length, n1.join(","));
n1.push(...n1);
console.log(n1.length, n1.join(","));

const s1: string[] = ["a", "b"];
s1.push("c");
s1.push(...s1);
console.log(s1.length, s1.join(","));

const o1: { v: number }[] = [{ v: 1 }, { v: 2 }];
o1.push({ v: 3 });
o1.push(...o1);
console.log(o1.length, o1.map((o) => o.v).join(","));

const a1: any[] = [1, "b"];
a1.push(...a1);
console.log(a1.length, a1.join(","));

const big: number[] = [];
for (let i = 0; i < 16; i = i + 1) big.push(i);
big.push(...big);
console.log(big.length, big[15], big[16], big[31]);

const empty: number[] = [];
empty.push(...empty);
console.log(empty.length);

const j1: string[] = JSON.parse('["x","y"]');
j1.push(...j1);
console.log(j1.length, j1.join(","));
