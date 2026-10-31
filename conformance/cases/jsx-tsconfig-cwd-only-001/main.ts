// The jsx options of a tsconfig.json apply only when it sits in the
// working directory, which here is not this case's directory: the
// configs beside these files are not read, and both modules lower
// through the automatic runtime from `react`.
import { view } from "./view.tsx";
import { inner } from "./sub/inner.tsx";

(globalThis as any).h = (type: string) => "classic " + type;

console.log(JSON.stringify(view()));
console.log(JSON.stringify(inner()));
