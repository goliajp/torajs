// an initializer that throws rejects the import, and a second import
// of the module rejects with the very same value (§16.2.1.5.3)
import("./m.ts").then(
  () => console.log("resolved"),
  (e: any) => {
    console.log("rejected", e.message);
    return import("./m.ts").then(
      () => console.log("resolved again"),
      (e2: any) => console.log("rejected again", e2 === e),
    );
  },
);
console.log("sync end");
