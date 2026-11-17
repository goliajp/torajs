// controller.desiredSize before and after terminate and error
let a: any = undefined;
let b: any = undefined;
new TransformStream({ start(c: any) { a = c; } }, undefined, { highWaterMark: 3 });
new TransformStream({ start(c: any) { b = c; } });
console.log(a.desiredSize, b.desiredSize);
a.terminate();
b.error(new Error("x"));
console.log(a.desiredSize, b.desiredSize);
try { a.enqueue(1); } catch (e: any) { console.log("enqueue after terminate", e.name); }
