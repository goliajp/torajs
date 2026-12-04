// a splice whose every argument is spread from an `any[]`: the
// start and delete count come from it, and so do the inserted items,
// a string and a fraction among them
const s: any = "s";
const d: any[] = [1, 1, s, 4.5];
const a: number[] = [10, 20, 30];
const removed = a.splice(...d);
console.log(removed.length, removed[0]);
console.log(a.length);
for (const x of a) console.log(typeof x, x);
