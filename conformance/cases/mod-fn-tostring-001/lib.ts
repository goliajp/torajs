// a module's functions answer their own text, read from this file
// (§20.2.3.5): the "é" below shifts every later byte offset by one
export const label = "é";

export function add(a: number, b: number): number {
  return a + b;
}

export const twice = (x: number): number => x * 2;

export const obj = {
  greet(name: string): string {
    return "hi " + name;
  },
};

export class Point {
  x: number;
  constructor(x: number) {
    this.x = x;
  }
  get double(): number {
    return this.x * 2;
  }
  norm(): number {
    return Math.abs(this.x);
  }
}

export async function load(n: number): Promise<number> {
  return n + 1;
}

export function* count(n: number) {
  let i = 0;
  while (i !== n) {
    yield i;
    i += 1;
  }
}
