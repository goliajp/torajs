// JSX in an imported `.tsx` module lowers through that module's own
// classic-runtime pragmas, while the importing `.ts` file has none.
import { card } from "./view.tsx";

console.log(card("Fruit", 3));
console.log(card("Empty", 0).length);
