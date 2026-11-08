// A program that writes fetch on the global object and declares its
// own top-level `Object` still gets the host's fetch property installed
// ahead of its first statement: installing it reads no binding the
// program can shadow. Nothing is requested.

function install(): void {
  globalThis.fetch = ((u: string) => Promise.resolve("mock " + u)) as any;
}
const Object: any = 5;
install();
fetch("a").then((r: any) => console.log(r, Object));
