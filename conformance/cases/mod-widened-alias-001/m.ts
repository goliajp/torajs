// `r` is declared from a string, but a function stores an `any` value
// into it: what it holds is no longer known from its initializer, so
// neither is what `msg`, a copy of it, holds
let r = "";
function set(e: any) {
  r = e.name;
}
set({ name: 5 });
export const msg = r;
export function get() {
  return msg;
}
let s = "";
function setS(e: any) {
  s = e.name;
}
setS({ name: "hi" });
export const text = s;
export const twice = text;
