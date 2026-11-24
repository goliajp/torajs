// §10.1.8.1 OrdinaryGet for an integer key on an ArrayBuffer or a
// DataView: own properties first, then the family prototype, then
// %Object.prototype% — with the buffer itself as the receiver.
const buf: any = new ArrayBuffer(8);
const view: any = new DataView(new ArrayBuffer(4));

// Nothing planted anywhere: every key misses.
console.log(buf[0], view[0], buf[7], view[-1]);

// %Object.prototype% is reached with no own bag at all.
(Object.prototype as any)[0] = 5;
console.log(buf[0], view[0], new ArrayBuffer(8 as any)[0 as any]);

// The family prototype sits between, and shadows the root.
(ArrayBuffer.prototype as any)[1] = 7;
(DataView.prototype as any)[1] = 9;
(Object.prototype as any)[1] = 11;
console.log(buf[1], view[1]);

// An own property shadows both; an own entry storing undefined
// shadows too.
buf[0] = "own";
view[0] = undefined;
console.log(buf[0], view[0]);
console.log(buf[1], view[1]);

// An own index getter sees the buffer as `this`.
Object.defineProperty(buf, "2", { get() { return this === buf; } });
Object.defineProperty(view, "2", { get() { return this === view; } });
console.log(buf[2], view[2]);

// So does a getter on the family prototype or the root.
Object.defineProperty(ArrayBuffer.prototype, "3", { get() { return this === buf; }, configurable: true });
Object.defineProperty(Object.prototype, "4", { get() { return this === view; }, configurable: true });
console.log(buf[3], view[4], buf[4]);

// Out of range and negative keys are ordinary property names too;
// "01" is not the spelling of an index, so it does not alias 1.
(ArrayBuffer.prototype as any)[-3] = "neg";
(ArrayBuffer.prototype as any)[100] = "far";
console.log(buf[-3], buf[100], buf[8], view[100]);
(Object.prototype as any)["01"] = "zero-one";
console.log(buf["01"], buf[1]);
const k = "01";
console.log(buf[k], view[k]);

delete (Object.prototype as any)[0];
delete (Object.prototype as any)[1];
delete (Object.prototype as any)[4];
delete (Object.prototype as any)["01"];
delete (ArrayBuffer.prototype as any)[1];
console.log(buf[1], view[1], new ArrayBuffer(2 as any)[0 as any]);
