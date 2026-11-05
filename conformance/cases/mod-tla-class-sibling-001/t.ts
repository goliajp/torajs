(globalThis as any).check = false;
console.log("t before");
await 0;
(globalThis as any).check = true;
console.log("t after");
