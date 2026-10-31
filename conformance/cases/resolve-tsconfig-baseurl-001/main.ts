// tsconfig.json `baseUrl`: `paths` targets are joined to `baseUrl`
// rather than to the directory of the config (`@/name` reaches
// `src/lib/name.ts`, not `lib/name.ts`), a bare specifier found under
// `baseUrl` wins over a package of the same name in `node_modules`, a
// bare specifier not under `baseUrl` still reaches `node_modules`, and
// in `ext/` a `baseUrl` set by the extended config is relative to that
// config's own directory.
import { name } from "@/name";
import { shadowName } from "shadow";
import { pkgName } from "pkgonly";
import { extUser } from "./ext/user.ts";
console.log(name);
console.log(shadowName);
console.log(pkgName);
console.log(extUser);
