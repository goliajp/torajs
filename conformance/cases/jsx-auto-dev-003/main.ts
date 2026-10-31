// A `.tsx` module without any JSX pragma imports its runtime from
// `react/jsx-dev-runtime`, resolved like any other package import.
import { view, frag } from "./view.tsx";

console.log(JSON.stringify(view(["a", "b"])));
console.log(JSON.stringify(frag()));
