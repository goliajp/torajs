// A feature test that only asks the type of a global through a cast
// answers the host's value without using it.
console.log(
  typeof (globalThis as any).CompressionStream,
  typeof (globalThis as any).fetch,
  typeof (globalThis as any).crypto,
);
