// A module body's top-level await of an out-of-range element read
// answers `undefined`, as the same await inside a function does.
const xs: number[] = [];
for (let i = 0; i < 3; i++) xs.push(i + 0.5);
const y = await xs[10];
console.log("top", y, typeof y);
export {};
