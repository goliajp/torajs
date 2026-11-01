// a literal const waits for the import like any other: read early it
// is in its dead zone, read after it holds its literal
import("./a.ts").then((m: any) => console.log("after", m.get(), m.K, m.S, m.B));
