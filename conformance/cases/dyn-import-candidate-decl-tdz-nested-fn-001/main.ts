// a function declared inside another reads the binding through the
// same dead zone
import("./a.ts").then((m: any) => console.log("after", m.outer()));
