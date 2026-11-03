export class B {
  x: number | string = "lib";
  y = 1;
}
export class D extends B {
  declare x: string;
}
export function make(): D {
  return new D();
}
