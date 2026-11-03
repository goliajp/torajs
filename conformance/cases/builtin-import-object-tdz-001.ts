// exit-code: 1
// an object literal the program builds from an imported built-in
// function and a `const` declared after it reads that binding in its
// temporal dead zone (§9.1.1.1.1 GetBindingValue): evaluating the
// literal throws a ReferenceError, whether or not anything reads the
// object afterwards
import { existsSync } from "fs";

console.log("start");
const o = { existsSync, later };
const later = 1;
console.log("unreached", later);
