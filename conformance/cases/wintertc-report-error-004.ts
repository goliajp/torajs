// An event handler other than OnErrorEventHandler cancels its event by
// returning false (HTML §8.1.8.1): the rejection whose handler returned
// false is not reported, the other one is, and the run ends with 1.
// bun 1.4.4 has no `onunhandledrejection` global (assigning it writes a
// plain global no one calls), so the expected output is written from
// the spec.
//
// exit-code: 1
Promise.reject("a");
Promise.reject("b");
onunhandledrejection = (e: any) => {
  console.log("handler", e.reason);
  return e.reason === "a" ? false : undefined;
};
console.log("end of script");
