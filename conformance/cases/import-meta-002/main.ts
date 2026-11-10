// import.meta's host properties read into typed bindings: strings and
// a boolean, the object itself null-prototyped and the same each time
const url: string = import.meta.url;
const main: boolean = import.meta.main;
const parts: string[] = [import.meta.dir, import.meta.file];
console.log(url.startsWith("file://"), url.endsWith("/import-meta-002/main.ts"));
console.log(main, !main);
console.log(parts.join("/") === import.meta.path, import.meta.filename === import.meta.path);
console.log(import.meta.dirname.length === import.meta.dir.length);
console.log(import.meta.file.toUpperCase());
console.log(Object.getPrototypeOf(import.meta) === null, typeof import.meta);
function again(): boolean {
  return import.meta === import.meta && import.meta.url === url;
}
console.log(again());
console.log(JSON.stringify(Object.keys(import.meta)));
