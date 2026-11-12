import { getMeta } from "./lib.ts";
export const meta: any = import.meta;
export function own(): any {
  return import.meta;
}
export function lib(): any {
  return getMeta();
}
