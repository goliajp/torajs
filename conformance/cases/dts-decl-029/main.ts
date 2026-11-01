// A dependency written in JavaScript imports pkg before the program's
// own TypeScript does; the program's import still reads pkg's
// declaration file, its type included.
import { viaDep } from "dep";
import { boxed } from "./h.ts";

console.log(viaDep(), boxed().value);
