// an object literal with a member no struct layout names — a computed
// key, a spread of an `any` value — builds an object with every one of
// its properties, and an annotation on the binding converts nothing
// (sec 14.3.1.2): the properties the type does not name stay
const src: any = { a: 1, b: 2 };
const s1: { a: number } = { ...src };
console.log(Object.keys(s1).join(","), JSON.stringify(s1), s1.a);
const k = "b" + "";
const s2: { a: number } = { a: 1, [k]: 2 };
console.log(Object.keys(s2).join(","), JSON.stringify(s2), s2.a);
const s3: { a: number } = { ...src, __proto__: null };
console.log(Object.getPrototypeOf(s3) === null, Object.keys(s3).join(","));
