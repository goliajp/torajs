// a and b construct a class each imports from a different module and
// name it nowhere else
import { C } from "./p.ts";
export const fromA = new C().tag;
