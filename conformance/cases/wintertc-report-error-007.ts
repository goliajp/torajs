// An unhandledrejection event no one canceled (HTML §8.1.4.7) goes on to
// the host's own report, here a `process.on("unhandledRejection")`
// listener, which keeps the run at 0; a canceled one stops at the global
// object. bun 1.4.4 fires no unhandledrejection event, so the expected
// output is written from the spec.
Promise.reject("first");
Promise.reject("second");
process.on("unhandledRejection", (r: any) => {
  console.log("process", r);
});
addEventListener("unhandledrejection", (e: any) => {
  console.log("global", e.reason);
  if (e.reason === "second") {
    e.preventDefault();
  }
});
