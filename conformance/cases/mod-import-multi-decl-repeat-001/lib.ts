function tick<T>(label: string, v: T): T {
  console.log("eval", label);
  return v;
}
export const [c, d = tick("d", 2)] = tick("arr", [1]);
export const { e, f: g } = tick("obj", { e: "e", f: "f" });
