// The same library reached through `import()`: its namespace object is
// made at the program's start, and the library's write of its own
// `function String` reaches that object's live field.
const L: any = await import("./shadow-builtin-lib-reassign-006-lib");
console.log(L.String(1), L.callIt(2), String(3));
L.swap();
console.log(L.String(4), L.callIt(5), String(6));
