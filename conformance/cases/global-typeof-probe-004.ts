// A module's own class of the name is no property of the global object.
class Blob {}
console.log(typeof (globalThis as any).Blob, typeof Blob);
