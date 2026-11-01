// typeof of a binding in its dead zone throws (§13.5.3.1)
import("./a.ts").then((m: any) => console.log("after", m.kind()));
