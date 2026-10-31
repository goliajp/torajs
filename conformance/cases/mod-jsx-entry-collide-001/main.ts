// A library's JSX imports its runtime under `_jsxDEV` / `_Fragment`;
// the entry's own top-level bindings of those spellings stay its own.
import { view } from "./view.tsx";
const _jsxDEV = "mine";
const _Fragment = 3;
console.log(view(), _jsxDEV, _Fragment);
