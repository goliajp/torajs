// exit-code: 1
// An error reported while the global error event is being dispatched
// (a handler calling reportError) goes to the console without another
// event (HTML "report an exception", error reporting mode), so the
// handler runs once; the outer report is canceled by the handler's
// true, the inner one sets the exit code. bun 1.4.4 never calls
// onerror; the expected output follows the standard.
let calls = 0;
onerror = (message: any, source: any, line: any, col: any, error: any): boolean => {
  calls++;
  console.log("onerror", calls, error.message);
  reportError(new Error("inner"));
  return true;
};
reportError(new Error("outer"));
console.log("after", calls);
