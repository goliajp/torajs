//! The `internal/util/inspect` module's source, part five: the coded
//! TypeError Node's argument checks throw, and how their messages name
//! the value they received.

pub(super) const SRC: &str = r#"// Node's coded errors carry `code` and print as `Name [CODE]: message`
export class CodedTypeError extends TypeError {
  code: string;
  constructor(message: string, code: string) {
    super(message);
    this.code = code;
  }
  toString(): string {
    return this.name + " [" + this.code + "]: " + this.message;
  }
}

// the constructor is read in place: one held in a binding stands every
// builtin method call in the program down to the dynamic lane
function __instance_text(v: any): string {
  if (v.constructor !== undefined && v.constructor !== null && typeof v.constructor.name === "string")
    return "an instance of " + v.constructor.name;
  return inspectWith(v, undefined);
}

// how Node names the type of a value it did not expect
export function typeText(v: unknown): string {
  if (v === null || v === undefined) return String(v);
  if (typeof v === "function") return "function " + (v as any).name;
  if (typeof v === "object") return __instance_text(v);
  let shown = inspectWith(v, undefined);
  if (shown.length > 28) shown = shown.slice(0, 25) + "...";
  return "type " + typeof v + " (" + shown + ")";
}

export function received(v: unknown): string {
  return " Received " + typeText(v);
}
"#;
