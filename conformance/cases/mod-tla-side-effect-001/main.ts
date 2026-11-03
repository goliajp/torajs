// a module reached only through a side-effect import evaluates fully,
// its top-level await included, before the importer's body runs
// (§16.2.1.5.3.1 InnerModuleEvaluation: the importer's
// [[PendingAsyncDependencies]] holds it until the dependency settles)
import { log } from "./log.ts";
import "./tla.ts";

log("main body");
