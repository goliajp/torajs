// ambient namespaces, modules and global augmentations are erased
// with everything inside them
export {};
declare namespace N {
  const a: number;
  function f(): void;
  interface I {
    x: number;
  }
  namespace M {
    let z: string;
  }
}
declare namespace A.B.C {
  type T = number;
}
declare module "virtual-mod" {
  export const v: number;
  export default function f(): void;
}
declare module "short-mod";
declare module Foo.Bar {
  const q: number;
}
declare global {
  interface Window {
    foo: number;
  }
  var gv: number;
}
console.log(typeof N, typeof A, typeof Foo, typeof gv);
