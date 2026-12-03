(globalThis as any)["__undef_slot__string"] = 5;
(globalThis as any)["__undef_slot__number"] = "s";
const m = await import("./m.ts");
console.log("main", m.z === "zz" && m.n === 1);
