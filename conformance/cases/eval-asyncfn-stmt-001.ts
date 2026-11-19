// An indirect eval whose text holds an async function expression
// (§19.2.1.1, §15.8).

(0, eval)("[async function(){}]");
console.log("ok");
