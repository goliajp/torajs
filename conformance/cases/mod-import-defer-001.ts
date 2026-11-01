// import-defer proposal — `defer` is a CONTEXTUAL keyword only when
// the next token is `*`; as a plain default binding name it must
// keep working (test262 valid-default-binding-named-defer). The
// deferred-namespace form itself is mod-import-defer-002..005.
import defer from "./mod-import-defer-001-lib.ts";
console.log(defer);
