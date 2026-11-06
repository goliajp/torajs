// a closure called where it is written, handed an array of numbers
// that an `any` alias or an `any` element store wrote another kind
// into: the parameter reads the element as given
const esc = [1, 2, 3];
const view: any = esc;
view[2] = "7";
console.log(((xs: number[]) => xs[2] + 1)(esc), ((xs: number[], k: number) => xs[k])(esc, 2));
const v: any = 3;
const a = [1, 2];
a.push(v);
console.log(((xs: number[]) => xs[2])(a), ((n: number, xs: number[]) => xs.length + n)(1, a));
