"use strict";
// import and export declarations that name types only are erased
// with the types, so they are no module syntax in a CommonJS file
import type { T } from "./t2";
export interface I {
  x: number;
}
export type U = { y: string };
export type { T };
export type { T2 } from "./t2";
const i: I = { x: 5 };
const u: U = { y: "why" };
module.exports = { i: i.x, u: u.y };
