// a module that imports its own namespace and names an export its
// dependency lacks fails to link: the import() rejects with a
// SyntaxError and the module never evaluates
import("./a.ts").then(
  () => console.log("resolved"),
  (e) => console.log(e.name),
);
