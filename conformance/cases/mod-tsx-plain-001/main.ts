// A `.tsx` module without JSX compiles: its exports, a generic arrow
// spelled `<T,>` so JSX cannot read it, and an `as` cast.
import { greeting, first, pair, label } from "./k.tsx";

console.log(greeting);
console.log(first([3, 4, 5]));
console.log(pair("a", 1));
console.log(label(7));
