import { x } from "./a.ts";
export function y() { return x() + 1; }
console.log("b body", x());
