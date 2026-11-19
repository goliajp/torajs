// Two modules importing each other: evaluating `./a` first evaluates
// `./b`, whose class extends `A` before `./a` has initialized it
// (§16.2.1.5, §15.7.14): a ReferenceError, nothing printed.
// exit-code: 1
import { A, mk } from "./a";
console.log(new A().x, mk().y);
