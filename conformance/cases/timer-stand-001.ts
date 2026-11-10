// a program that installs its own setTimeout on the global object
// (a fake-timer polyfill) has its calls reach that function
const calls: string[] = [];
globalThis.setTimeout = ((f: any) => { calls.push("fake"); f(); return 0; }) as any;
setTimeout(() => { calls.push("cb"); }, 10);
console.log(calls.join(","));
