// names a program spells itself do not collide with what a
// candidate's bindings take
const __dyninit_v = "user";
import("./m.ts").then((m: any) => console.log("got", m.v, __dyninit_v, m.both()));
