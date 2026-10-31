import { st } from "./st.ts";
export function v() { return st.v; }
console.log("b body", v());
st.v = 7;
