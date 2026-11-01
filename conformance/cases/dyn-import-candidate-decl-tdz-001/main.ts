// b runs before the candidate a it sits below; a's const is still in
// its dead zone there, and initialized once a has run
import("./a.ts").then((m: any) => console.log("after", m.read()));
