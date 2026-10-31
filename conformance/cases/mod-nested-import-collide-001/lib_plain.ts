import { helper } from "./dep.ts";
export function h() {
  return helper() + "!";
}
export function hn() {
  return helper.name;
}
