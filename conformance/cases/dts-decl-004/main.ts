// Declared functions imported under names the module merge renames
// apart from the entry's own: the helper's binding `hi`, and the
// package's `shout`. The calls run as the package wrote them.
import { h } from "./helper.ts";
import { greet } from "pkg";

const hi = "entry";
const shout = (s: string) => s + "?";
console.log(h(), hi, greet("main"), shout("own"));
