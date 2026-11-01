// a class expression in a function body reads a candidate's binding:
// in its dead zone before the candidate ran, initialized after
import("./a.ts").then((m: any) => console.log("after", m.clsx()));
