// a library that imports K writes K only inside a class expression
// named K: that K is the class's own immutable binding (§15.7.14
// step 3), not the import binding, so the write is a TypeError at run
// time (§9.1.1.1.5 step 5), not an early error about the import
import { K } from "./s.ts";
export const C = class K {
  static f(): void {
    K = K;
  }
};
export const v = new K().v;
