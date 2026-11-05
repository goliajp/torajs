// two modules with top-level await below one importer start in the
// same synchronous pass (§16.2.1.5.3.2 ExecuteAsyncModule) and resume
// as their own awaits settle: c, with one await, finishes before b,
// with two; a runs after both
import "./a.ts";
console.log("main body");
