// In a `.tsx` a generic arrow spells its type parameters so JSX cannot
// read them: a trailing comma, a constraint, or a default.
const id = <T,>(x: T): T => x;
const keys = <T extends object>(o: T): string[] => Object.keys(o);
const orDefault = <T = string>(x: T | undefined, d: T): T => (x === undefined ? d : x);
const both = <A, B>(a: A, b: B): string => String(a) + "/" + String(b);

console.log(id(42));
console.log(id("s"));
console.log(keys({ a: 1, b: 2 }).join(","));
console.log(orDefault(undefined, "dflt"));
console.log(both(1, true));
console.log(1 < 2, 3 > 2);
