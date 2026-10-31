import d from "./data.json";

export function readCount(): number {
  return d.count;
}

export function bump(): void {
  d.count += 10;
}

export const same = d;
