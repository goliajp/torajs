// t awaits, so its statements wait in a run function while its classes
// are defined ahead of them; each binding still stays in its dead zone
// until the run reaches the declaration (§8.1.1.1 step 4)
const seen: string[] = [];
function make(): K {
  return new K();
}
const early = (): string => K.name;
try {
  seen.push("new " + typeof new K());
} catch (e) {
  seen.push("new " + (e instanceof ReferenceError));
}
try {
  seen.push("name " + K.name);
} catch (e) {
  seen.push("name " + (e instanceof ReferenceError));
}
try {
  seen.push("typeof " + typeof K);
} catch (e) {
  seen.push("typeof " + (e instanceof ReferenceError));
}
try {
  seen.push("closure " + early());
} catch (e) {
  seen.push("closure " + (e instanceof ReferenceError));
}
try {
  seen.push("function " + make().v);
} catch (e) {
  seen.push("function " + (e instanceof ReferenceError));
}
class K {
  v: number = 1;
  twin(): L {
    return new L();
  }
}
try {
  seen.push("method " + new K().twin().w);
} catch (e) {
  seen.push("method " + (e instanceof ReferenceError));
}
class L {
  w: number = 2;
}
await 0;
seen.push("after " + new K().v + " " + early() + " " + make().v + " " + new K().twin().w);
export function report(): string {
  return seen.join(", ");
}
