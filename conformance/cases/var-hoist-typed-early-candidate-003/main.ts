// a module imported after a top-level await: its typed `var` written
// after its declaration reads the written value
await 0;
const m = await import("./m.ts");
console.log(m.n);
