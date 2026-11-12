// a pending AbortSignal.timeout does not keep the process alive
const s = AbortSignal.timeout(200);
s.onabort = () => console.log("fired");
console.log("end of script", s.aborted);
