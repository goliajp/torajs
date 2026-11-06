// §8.6.2 + §13.15.2 — a parameter default whose first evaluation step
// reads or writes its own parameter or a later one hits the dead zone:
// `b &&= 0`, `b ||= 0`, `b ??= 0` and `b += 1` read `b` first, and
// `b = f()` evaluates `f()` before the write throws. A supplied
// argument never evaluates the default.
let calls = 0;
const side = () => {
  calls = calls + 1;
  return 7;
};
function t(name: string, f: () => void) {
  try {
    f();
    console.log(name, "no throw");
  } catch (e) {
    console.log(name, e instanceof ReferenceError, calls);
  }
}
t("and", () => ((a = (b &&= 0), b) => {})());
t("or", () => ((a = (b ||= 0), b) => {})());
t("nullish", () => ((a = (b ??= 0), b) => {})());
t("add", () => ((a = (b += 1), b) => {})());
t("self", () => ((a = (a &&= 0)) => {})());
t("write", () => ((a = (b = side()), b) => {})());
t("fn", () => (function (a = (b ||= 0), b) {})());
t("seq", () => ((a = (b ??= 0, 1), b) => {})());
((a = (b &&= 0), b) => console.log("supplied", a, b))(3, 4);
((a = (b = side()), b) => console.log("later operand", a, b))(5, 6);
console.log("calls", calls);
