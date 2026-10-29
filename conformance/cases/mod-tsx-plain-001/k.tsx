export const greeting = "hello from tsx";

export const first = <T,>(xs: T[]): T => xs[0];

export const pair = <K extends string, V = number>(k: K, v: V): string => k + ":" + String(v);

export function label(n: number): string {
  const v: unknown = n * 2;
  return "n=" + (v as number);
}
