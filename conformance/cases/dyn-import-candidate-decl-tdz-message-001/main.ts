// b runs before the candidate a it sits below, so a's const is still
// in its dead zone when b calls a's function: the read throws a
// ReferenceError naming the binding (§9.1.1.1.6)
import("./a.ts").then((m: any) => console.log("after", m.read()));
