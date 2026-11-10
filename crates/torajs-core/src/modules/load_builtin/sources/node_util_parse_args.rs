//! The `util` module's source, part two: `parseArgs`, with `strict`,
//! `allowPositionals`, `allowNegative`, `tokens`, and per option `type`,
//! `short`, `multiple` and `default`, and Node's error codes and
//! messages for each misuse.

pub(super) const SRC: &str = r#"// Node's `util.parseArgs`: command-line arguments split into option
// tokens and positionals, checked against the configured options in
// strict mode, with defaults filled in for options not given

function __own(obj: any, key: string): any {
  return Object.prototype.hasOwnProperty.call(obj, key) ? obj[key] : undefined;
}

function __option_type(options: any, name: string): any {
  const config = __own(options, name);
  return config === undefined ? undefined : __own(config, "type");
}

class __ParseArgsError extends TypeError {
  code: string;
  constructor(message: string, code: string) {
    super(message);
    this.code = code;
  }
  toString(): string {
    return this.name + " [" + this.code + "]: " + this.message;
  }
}

// Node names a dotted name a property, any other an argument
function __what(name: string): string {
  return name.includes(".") ? "property" : "argument";
}

function __invalid_type(name: string, type: string, v: unknown): CodedTypeError {
  return new CodedTypeError('The "' + name + '" ' + __what(name) + " must be " + type + "." + received(v), "ERR_INVALID_ARG_TYPE");
}

function __invalid_value(name: string, reason: string, v: unknown): CodedTypeError {
  return new CodedTypeError(
    "The " + __what(name) + " '" + name + "' " + reason + ". Received " + inspectWith(v, undefined),
    "ERR_INVALID_ARG_VALUE",
  );
}

// the arguments after the executable and the script
function __main_args(): string[] {
  const out: string[] = [];
  for (let i = 2; i < process.argv.length; i++) out.push(process.argv[i]);
  return out;
}

function __check_boolean(v: unknown, name: string): void {
  if (typeof v !== "boolean") throw __invalid_type(name, "of type boolean", v);
}

function __check_object(v: unknown, name: string): void {
  if (typeof v !== "object" || v === null || Array.isArray(v)) throw __invalid_type(name, "of type object", v);
}

function __check_array_of(v: unknown, kind: string, name: string): void {
  if (!Array.isArray(v)) throw __invalid_type(name, "an instance of Array", v);
  for (let i = 0; i < v.length; i++) {
    if (typeof v[i] !== kind) throw __invalid_type(name + "[" + i + "]", "of type " + kind, v[i]);
  }
}

function __check_config(options: any): void {
  for (const longOption of Object.keys(options)) {
    const config = options[longOption];
    __check_object(config, "options." + longOption);
    const type = __own(config, "type");
    if (type !== "string" && type !== "boolean") throw __invalid_type("options." + longOption + ".type", "('string|boolean')", type);
    if (Object.prototype.hasOwnProperty.call(config, "short")) {
      const short = config.short;
      if (typeof short !== "string") throw __invalid_type("options." + longOption + ".short", "of type string", short);
      if (short.length !== 1) throw __invalid_value("options." + longOption + ".short", "must be a single character", short);
    }
    const multiple = __own(config, "multiple");
    if (Object.prototype.hasOwnProperty.call(config, "multiple")) __check_boolean(multiple, "options." + longOption + ".multiple");
    const dflt = __own(config, "default");
    if (dflt !== undefined) {
      const name = "options." + longOption + ".default";
      if (multiple) __check_array_of(dflt, type, name);
      else if (typeof dflt !== type) throw __invalid_type(name, "of type " + type, dflt);
    }
  }
}

function __long_for_short(short: string, options: any): string {
  for (const name of Object.keys(options)) {
    if (__own(options[name], "short") === short) return name;
  }
  return short;
}

function __lone_short(arg: string): boolean {
  return arg.length === 2 && arg.charAt(0) === "-" && arg.slice(1, 2) !== "-";
}

function __lone_long(arg: string): boolean {
  return arg.length > 2 && arg.startsWith("--") && !arg.includes("=", 3);
}

function __long_and_value(arg: string): boolean {
  return arg.length > 2 && arg.startsWith("--") && arg.includes("=", 3);
}

// a short option followed by more characters: a group of booleans when
// the first takes no value, the option and its value when it does
function __short_with_more(arg: string, options: any, wantString: boolean): boolean {
  if (arg.length <= 2 || arg.charAt(0) !== "-" || arg.slice(1, 2) === "-") return false;
  const isString = __option_type(options, __long_for_short(arg.slice(1, 2), options)) === "string";
  return isString === wantString;
}

function __option_token(name: string, rawName: string, index: number, value: any, inlineValue: any): any {
  return { kind: "option", name, rawName, index, value, inlineValue };
}

function __tokens(args: string[], options: any): any[] {
  const tokens: any[] = [];
  let index = -1;
  let groupCount = 0;
  const rest = args.slice();
  while (rest.length > 0) {
    const arg: string = rest.shift()!;
    const next = rest[0];
    if (groupCount > 0) groupCount--;
    else index++;
    if (arg === "--") {
      tokens.push({ kind: "option-terminator", index });
      for (const value of rest) tokens.push({ kind: "positional", index: ++index, value });
      break;
    }
    if (__lone_short(arg)) {
      const name = __long_for_short(arg.slice(1, 2), options);
      let value: any = undefined;
      let inlineValue: any = undefined;
      if (__option_type(options, name) === "string" && next != null) {
        value = rest.shift();
        inlineValue = false;
      }
      tokens.push(__option_token(name, arg, index, value, inlineValue));
      if (value != null) ++index;
      continue;
    }
    if (__short_with_more(arg, options, false)) {
      const expanded: string[] = [];
      for (let i = 1; i < arg.length; i++) {
        const short = arg.slice(i, i + 1);
        if (__option_type(options, __long_for_short(short, options)) !== "string" || i === arg.length - 1) {
          expanded.push("-" + short);
        } else {
          expanded.push("-" + arg.slice(i));
          break;
        }
      }
      rest.unshift(...expanded);
      groupCount = expanded.length;
      continue;
    }
    if (__short_with_more(arg, options, true)) {
      const short = arg.slice(1, 2);
      tokens.push(__option_token(__long_for_short(short, options), "-" + short, index, arg.slice(2), true));
      continue;
    }
    if (__lone_long(arg)) {
      const name = arg.slice(2);
      let value: any = undefined;
      let inlineValue: any = undefined;
      if (__option_type(options, name) === "string" && next != null) {
        value = rest.shift();
        inlineValue = false;
      }
      tokens.push(__option_token(name, arg, index, value, inlineValue));
      if (value != null) ++index;
      continue;
    }
    if (__long_and_value(arg)) {
      const eq = arg.indexOf("=");
      const name = arg.slice(2, eq);
      tokens.push(__option_token(name, "--" + name, index, arg.slice(eq + 1), true));
      continue;
    }
    tokens.push({ kind: "positional", index, value: arg });
  }
  return tokens;
}

function __unknown_option(rawName: string, allowPositionals: boolean): __ParseArgsError {
  // Node's hint leaves its last quote open
  const hint = allowPositionals
    ? ". To specify a positional argument starting with a '-', place it at the end of the command after '--', as in '-- " +
      JSON.stringify(rawName)
    : "";
  return new __ParseArgsError("Unknown option '" + rawName + "'" + hint, "ERR_PARSE_ARGS_UNKNOWN_OPTION");
}

function __check_usage(options: any, token: any, allowPositionals: boolean, allowNegative: boolean): void {
  let name: string = token.name;
  if (!Object.prototype.hasOwnProperty.call(options, name)) {
    if (allowNegative && name.startsWith("no-")) {
      name = name.slice(3);
      if (!Object.prototype.hasOwnProperty.call(options, name) || __option_type(options, name) !== "boolean")
        throw __unknown_option(token.rawName, allowPositionals);
    } else {
      throw __unknown_option(token.rawName, allowPositionals);
    }
  }
  const short = __own(options[name], "short");
  const shortAndLong = (short ? "-" + short + ", " : "") + "--" + name;
  const type = __option_type(options, name);
  if (type === "string" && typeof token.value !== "string")
    throw new __ParseArgsError("Option '" + shortAndLong + " <value>' argument missing", "ERR_PARSE_ARGS_INVALID_OPTION_VALUE");
  if (type === "boolean" && token.value != null)
    throw new __ParseArgsError("Option '" + shortAndLong + "' does not take an argument", "ERR_PARSE_ARGS_INVALID_OPTION_VALUE");
}

function __check_option_like(token: any): void {
  const v = token.value;
  if (token.inlineValue || v == null || !(v.length > 1 && v.charAt(0) === "-")) return;
  const raw: string = token.rawName;
  const example = raw.startsWith("--") ? "'" + raw + "=-XYZ'" : "'--" + token.name + "=-XYZ' or '" + raw + "-XYZ'";
  throw new __ParseArgsError(
    "Option '" + raw + "' argument is ambiguous.\nDid you forget to specify the option argument for '" + raw +
      "'?\nTo specify an option argument starting with a dash use " + example + ".",
    "ERR_PARSE_ARGS_INVALID_OPTION_VALUE",
  );
}

function __store(name: string, value: any, options: any, values: any, allowNegative: boolean): void {
  if (name === "__proto__") return;
  let key = name;
  let v = value;
  if (allowNegative && key.startsWith("no-") && v === undefined) {
    key = key.slice(3);
    v = false;
  }
  const newValue = v ?? true;
  const config = __own(options, key);
  if (config !== undefined && __own(config, "multiple")) {
    if (values[key]) values[key].push(newValue);
    else values[key] = [newValue];
  } else {
    values[key] = newValue;
  }
}

export function parseArgs(config?: any): any {
  const cfg = config === undefined ? {} : config;
  const args = __own(cfg, "args") ?? __main_args();
  const strict = __own(cfg, "strict") ?? true;
  const allowPositionals = __own(cfg, "allowPositionals") ?? !strict;
  const returnTokens = __own(cfg, "tokens") ?? false;
  const allowNegative = __own(cfg, "allowNegative") ?? false;
  const options = __own(cfg, "options") ?? Object.create(null);
  if (!Array.isArray(args)) throw __invalid_type("args", "an instance of Array", args);
  __check_boolean(strict, "strict");
  __check_boolean(allowPositionals, "allowPositionals");
  __check_boolean(returnTokens, "tokens");
  __check_boolean(allowNegative, "allowNegative");
  __check_object(options, "options");
  __check_config(options);
  const tokens = __tokens(args, options);
  const values: any = Object.create(null);
  const positionals: string[] = [];
  for (const token of tokens) {
    if (token.kind === "option") {
      if (strict) {
        __check_usage(options, token, allowPositionals, allowNegative);
        __check_option_like(token);
      }
      __store(token.name, token.value, options, values, allowNegative);
    } else if (token.kind === "positional") {
      if (!allowPositionals)
        throw new __ParseArgsError(
          "Unexpected argument '" + token.value + "'. This command does not take positional arguments",
          "ERR_PARSE_ARGS_UNEXPECTED_POSITIONAL",
        );
      positionals.push(token.value);
    }
  }
  for (const name of Object.keys(options)) {
    const dflt = __own(options[name], "default");
    if (dflt !== undefined && values[name] === undefined && name !== "__proto__") values[name] = dflt;
  }
  const result: any = { values, positionals };
  if (returnTokens) result.tokens = tokens;
  return result;
}
"#;
