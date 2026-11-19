// Eval statements whose text holds an async function, an async arrow or
// an async generator expression (§19.2.1.1, §15.6, §15.8, §15.9).

eval("[async function(){}]");
console.log("async fn");
eval("[async () => 1]");
console.log("async arrow");
eval("[async function*(){}]");
console.log("async gen");
(0, eval)("[async function(){}]");
console.log("indirect");
