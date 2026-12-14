// the entry module's own top-level binding named undefined does not reach another module's `void`
import { probe, viaFn } from "./lib";
const undefined: any = 9;
const o: any = { y: 1 };
console.log(probe(o), viaFn(o), void o.y, undefined);
