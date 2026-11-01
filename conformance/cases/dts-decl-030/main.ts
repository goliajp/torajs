// A "#" specifier reads the declaration file of the file its package's
// "imports" maps it to, as a path to that file does: both spellings
// read one declaration, so the module keeps its type and its call.
import { scale, type Scaled } from "#lib";
import { scaled } from "./h.ts";

const s: Scaled = scaled(3);
console.log(scale(1), s.by, s.value);
