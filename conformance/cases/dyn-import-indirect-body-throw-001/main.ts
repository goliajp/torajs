// a module below two import() targets throws: both imports reject with
// the very value it threw, and its body does not run a second time
import("./a.ts").then(
  () => console.log("a resolved"),
  (e: any) => {
    console.log("a rejected", e.message);
    return import("./b.ts").then(
      () => console.log("b resolved"),
      (e2: any) => console.log("b rejected", e2 === e),
    );
  },
);
