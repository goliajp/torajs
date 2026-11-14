// reportError (HTML §8.1.4.6 report an exception, WinterTC Minimum
// Common API §5.2): the error goes to stderr, the program goes on, and
// the run ends with 1 since no one canceled the error event.
//
// exit-code: 1
console.log(typeof reportError);
reportError(new Error("boom"));
console.log("after an error");
reportError(42);
reportError("text");
reportError(undefined);
reportError({ a: 1 });
console.log("after the others");
