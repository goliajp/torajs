// l reads its deferred namespace at its own top level, which runs at
// program start before x's place among the modules: the read evaluates
// x there (§16.2.1.4.1 EvaluateModuleSync), and the fields answer what
// x's body wrote, its `const` past its dead zone and its `var` past
// undefined
import { l } from "./l.ts";
console.log("main", l);
