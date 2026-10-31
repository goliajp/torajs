import { st } from "./st.ts";
export function n() { return st.n; }
console.log("shared body");
st.n = st.n + 1;
