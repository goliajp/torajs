function a$$b(x: number): number { return x + 1; }
function a(x: number): number { return x + 4; }
console.log(a$$b(1), [1, 2].map(a$$b).join(","), a$$b.name, a(1));
