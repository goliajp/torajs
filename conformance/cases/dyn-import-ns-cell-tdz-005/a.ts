import { y, probe } from "./b.ts";

export const early = probe();
export let x = 1;
export const z = x + y;
export const late = probe();
