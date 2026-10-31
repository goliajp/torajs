# torajs-resolve

Module specifier resolution for JavaScript and TypeScript in `no_std`
Rust, with no dependencies. The crate never touches a file system: the
parts that need one take it from the caller.

- classify a specifier: relative, absolute, `#` import, URL, Node builtin,
  or package name plus subpath (Node `ESM_RESOLVE` / `PACKAGE_RESOLVE`)
- resolve a package subpath through `package.json` `"exports"` and a `#`
  specifier through `"imports"`, with conditions, `*` patterns, `null`
  exclusions and array fallbacks (Node `PACKAGE_EXPORTS_RESOLVE`,
  `PACKAGE_IMPORTS_RESOLVE`, `PACKAGE_TARGET_RESOLVE`)
- turn a resolved target into a file path (percent-decoding, query and
  fragment removal)
- probe extensions and `index` files in Bun's order, including `./x.js`
  finding `./x.ts`
- read `package.json` with object key order preserved, which condition
  matching depends on
- read `tsconfig.json` / `jsconfig.json` (JSON with comments and trailing
  commas) and map a specifier through `compilerOptions.paths`: an exact
  key first, then the `*` key with the longest prefix, then the longest
  suffix; `baseUrl` is reported as written but not applied
- find a package in `node_modules` from the importing directory upward,
  a package's own name (self-reference) and a `#` specifier's package
  scope, over a file system the caller implements (`FileSystem`)

## Usage

```rust
use torajs_resolve::{PackageJson, Resolved, Specifier, resolve_exports, resolve_file};

let Specifier::Bare { name, subpath } = Specifier::parse("lib/feature").unwrap() else {
    unreachable!()
};
assert_eq!(name, "lib");

let pkg = PackageJson::parse(r#"{
    "exports": { "./*": { "import": "./esm/*.js", "require": "./cjs/*.cjs" } }
}"#).unwrap();
let target = resolve_exports(pkg.exports().unwrap(), &subpath.to_key(), &["import"]).unwrap();
assert_eq!(target, Resolved::Path("./esm/feature.js".into()));

let on_disk = ["src/util.ts"];
let found = resolve_file("src/util.js", |p| on_disk.contains(&p));
assert_eq!(found.as_deref(), Some("src/util.ts"));
```

## Where it differs from Node

Node's documented algorithm and its implementation disagree in two
places; the crate follows the implementation:

- an array target skips a `null` entry instead of returning it;
- empty path segments in a target (`./a//b`) are accepted.

Where Bun and Node differ, the crate takes Bun's behaviour, which runs
more programs: a `node_modules/<name>` directory without `"exports"`
that has no file for the request does not end the search, a
`package.json` that is not JSON reads as absent, and `"main"` and
`index` are probed with extensions (in a JavaScript-first order inside
`node_modules`).

An `"imports"` target of the form `node:<name>` resolves to the builtin.
Node rejects it as an invalid target; Bun accepts it.

## License

MIT OR Apache-2.0.
