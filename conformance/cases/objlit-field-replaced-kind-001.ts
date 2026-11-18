// A number-array member of an object literal whose name an `any`
// holder writes reads through the any lane. A push of a string through
// that read would change the element kind of an array a typed holder
// still reads as numbers, so it throws a TypeError rather than leave the
// typed holder reading a string as a number. bun has no typed holders
// and pushes the string; this case is checked against its .expected.
// Known deviation: `b` itself never receives an `any` value; it reads
// through the any lane only because it shares the member name `items`.
// The push is a static type error on `number[]`, which should be refused
// at compile time; the TypeError pinned below is not specified behaviour.
const make = () => ({ items: [0] });
const loose: any = make();
loose.items = ["z"];
const b = { items: [1, 2] };
const typed = b.items;
b.items.push(3);
console.log(b.items.length, typed[2] + 1);
try {
  b.items.push("a");
  console.log("pushed", b.items.length);
} catch (e) {
  console.log("THROW", e instanceof TypeError, (e as Error).message);
}
console.log(typed.length, typed[0] + typed[1] + typed[2]);
b.items.unshift(0.5);
b.items.length = 2;
console.log(JSON.stringify(typed), JSON.stringify(loose.items));
