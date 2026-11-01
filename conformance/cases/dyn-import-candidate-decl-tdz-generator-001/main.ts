// a generator body reads a candidate's binding: in its dead zone
// before the candidate ran (a literal const too), initialized after
import("./a.ts").then((m: any) => console.log("after", m.gen().next().value, [...m.genK()].join(",")));
