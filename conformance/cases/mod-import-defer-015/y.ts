import defer * as xd from "./x.ts";

export function peek(): string {
  try {
    return String(xd.w);
  } catch (e) {
    return (e as Error).constructor.name;
  }
}
