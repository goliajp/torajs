async function* g() { yield 1; yield 2; }
for await (const v of g()) console.log("x", v);
