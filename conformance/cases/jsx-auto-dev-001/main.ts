// JSX in an imported `.tsx` module that names its import source with
// `@jsxImportSource`, lowered through the automatic runtime's
// development form.
import { elements } from "./app.tsx";

for (const e of elements()) console.log(e);
