// an object literal's generator method is named by its key; a
// computed key names it from the key's runtime value
var named = Symbol("tag");
var anon = Symbol();
var k = "dyn";
var o: any = {
  *id() {},
  *[named]() {},
  *[anon]() {},
  *[k]() {},
};
console.log(o.id.name);
console.log(o[named].name);
console.log(JSON.stringify(o[anon].name));
console.log(o.dyn.name);
var m = ({ *method() { yield 1; } } as any).method;
console.log(m.name, [...m()].length);
