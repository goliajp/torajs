// A write through the global object changes what the probe answers.
globalThis.fetch = 5 as any;
console.log(typeof (globalThis as any).fetch);
