// A Map or Set binding that holds an any value walks it with forEach;
// a callback whose parameter is annotated `number` takes each value as
// it is: the annotation converts nothing (§10.2.1.3, §24.1.3.5, §24.2.4.7).

function f(x: number) {
  console.log("in f");
  console.log(x);
  console.log(typeof x);
  return 7;
}

function mapOf(v: any): any {
  return new Map([[1, v]]);
}

function setOf(v: any): any {
  return new Set([v]);
}

const m1: Map<any, any> = mapOf(new Map([[1, 2]]));
m1.forEach(f);
const m2: Map<any, any> = mapOf("7");
m2.forEach(f);
const m3: Map<any, any> = mapOf(10n);
m3.forEach(f);

const s1: Set<any> = setOf(new Map([[1, 2]]));
s1.forEach(f);
const s2: Set<any> = setOf("7");
s2.forEach(f);
const s3: Set<any> = setOf(10n);
s3.forEach(f);

console.log("end");
