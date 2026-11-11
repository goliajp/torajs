import { getMeta } from "./lib.ts";
export function viaOther(): any {
  return getMeta();
}
export function ownMeta(): any {
  return import.meta;
}
