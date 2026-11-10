// the lengths and names WebIDL gives the interface object and its
// operations (§3.7.1, §3.7.6): the constructor's init and forEach's
// thisArg are optional and not counted
const P: any = Headers.prototype;
console.log(Headers.length, Headers.name);
for (const n of ["append", "delete", "get", "getSetCookie", "has", "set", "forEach", "entries", "keys", "values"]) {
  console.log(n, P[n].length, P[n].name);
}
