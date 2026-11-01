// a parameter default reading a binding in its dead zone throws
import("./a.ts").then((m: any) => console.log("after", m.pick()));
