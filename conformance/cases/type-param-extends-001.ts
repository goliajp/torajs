// constraints on every declaration form, including a later parameter
// constrained by an earlier one and a default reading through it
type Mapper<T, R extends T[] = T[]> = (xs: T[]) => R;
const dup: Mapper<number> = (xs) => xs.concat(xs);
console.log(dup([1, 2]).length);

interface Entry<K extends string, V extends number = number> {
  key: K;
  val: V;
}
const e: Entry<"x"> = { key: "x", val: 3 };
console.log(e.key, e.val * 2);

class Keyed<T extends { id: number }> {
  constructor(public item: T) {}
  key(): number {
    return this.item.id * 10;
  }
}
const kd = new Keyed({ id: 4, label: "four" });
console.log(kd.key(), kd.item.label);

function longest<T extends { length: number }, U extends T = T>(a: T, b: U): number {
  return a.length > b.length ? a.length : b.length;
}
console.log(longest("abc", "de"), longest([1], [2, 3]));

const wrap = <T extends string = "w">(x: T): string => `[${x}]`;
console.log(wrap("in"));
