// JavaScript code may give import.meta new properties, take them away
// and change its prototype, as with any ordinary object
export function run() {
  import.meta.added = "blubb";
  console.log(import.meta.added, Object.getOwnPropertyDescriptor(import.meta, "nope"));
  console.log(delete import.meta.added, import.meta.added);
  var proto = { inherited: 1 };
  Object.setPrototypeOf(import.meta, proto);
  console.log(Object.getPrototypeOf(import.meta) === proto, import.meta.inherited);
  Object.preventExtensions(import.meta);
  console.log(Object.isExtensible(import.meta), import.meta.file);
  return import.meta;
}
export function meta() {
  return import.meta;
}
