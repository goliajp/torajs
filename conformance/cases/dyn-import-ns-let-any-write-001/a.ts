const t: (number | string)[] = [1, "x"];
export let a = 0;
export let b = "";
[a, b] = t as any;
export let c: string = "c";
c = t[0] as any;
export function read(): string {
  return typeof a + ":" + a + " " + typeof b + ":" + b + " " + typeof c + ":" + c;
}
