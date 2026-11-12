import value from "./v.json" with { type: "json" };
// a second importer of the JSON module sees the object the first one
// extended: a JSON module's default is one ordinary object
export function seen(): string {
  return String((value as any).extra);
}
