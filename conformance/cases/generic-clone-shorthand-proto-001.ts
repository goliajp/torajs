// a shorthand `{ __proto__ }` in a generic body defines an own property
// named __proto__ and leaves the prototype alone (§B.3.1)
function sp<T>(x: T): any {
  const __proto__: any = [x];
  const o: any = { __proto__ };
  return [Object.getPrototypeOf(o) === __proto__, Object.keys(o).join(), Array.isArray(o.__proto__)];
}
console.log("shorthand proto", JSON.stringify(sp<number>(1)), JSON.stringify(sp<string>("a")));
function plain(x: number): any {
  const __proto__: any = [x];
  const o: any = { __proto__ };
  return [Object.getPrototypeOf(o) === __proto__, Object.keys(o).join(), Array.isArray(o.__proto__)];
}
console.log("shorthand proto plain", JSON.stringify(plain(1)));
