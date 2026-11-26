// A write in an imported module changes what the probe answers.
import "./global-typeof-probe-007-lib";
console.log(typeof (globalThis as any).Blob);
