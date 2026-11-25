// an ambient variable declaration has no runtime existence: every
// declarator form, with or without a type, a literal initializer on a
// `const`, and a statement ended by a line break
declare const global: any;
declare let a: string, b: number;
declare var c;
declare let d
declare const k = 1;
declare const s = "x";
declare const n = -2;
declare const fnv: (a: number) => void;
declare let multi:
  | "a"
  | "b";
declare var obj: {
  a: number;
  b: { c: string };
};
console.log(typeof a, typeof b, typeof c, typeof d);
console.log(typeof k, typeof s, typeof n, typeof fnv, typeof multi, typeof obj);
