export function describe(n: number): string {
  const m = new Map([[n, String(n * 2)]]);
  return m.get(n) + " " + Object.keys({ a: 1, b: 2 }).join(",") + " " + typeof Map;
}
