// A JavaScript module imports "#lib" first; the entry, importing the
// same name after it, reads the declaration file "#lib" maps to.
import { fromJs } from "./a.js";
import { triple, type Tripled } from "#lib";

const t: Tripled = { value: triple(2) };
console.log(fromJs(), t.value);
