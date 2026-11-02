// c and m import each other and only the import() reaches m; m's
// exported const keeps every body from waiting for the import, and m's
// body still runs, before c's
const r = await import("./c.ts").then(
  (ns: any) => "resolved " + ns.w + " " + ns.h(),
  (e: any) => "caught " + e,
);
console.log(r);
