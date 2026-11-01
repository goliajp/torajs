# Changelog

All notable changes to `torajs-resolve` are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `Specifier::parse`: relative, absolute, `#`, URL, builtin and package
  specifiers; `BUILTINS` and `SCHEME_ONLY_BUILTINS` from Node 26.12.1.
- `resolve_exports` and `resolve_imports` with `Resolved` targets, and
  `pattern_key_compare`.
- `url_path_to_file_path`.
- `resolve_file`, `EXTENSIONS` and `rewritten_extensions` (Bun's probing
  order).
- `PackageJson` and the order-preserving `json` reader, which accepts what
  ECMA-262 `JSON.parse` accepts: strings are `JsonString` (WTF-8, so an
  unpaired `\u` surrogate escape is kept), and nesting depth is unlimited
  (neither parsing nor dropping a `Value` recurses).
- `ResolveError` with Node error codes, including `ModuleNotFound`.
- `Resolver` over a caller's `FileSystem`: packages through
  `node_modules` (`resolve_package`, with self-reference), `#` imports
  (`resolve_hash`), and files and directories with `package.json`
  `"main"` (`load_path`); `NODE_MODULES_EXTENSIONS` and
  `MAIN_FIELD_EXTENSIONS` (Bun's probing orders).
- `Module`, what `Resolver` resolves a specifier to (non-exhaustive).
- `Tsconfig` (`extends`, `compilerOptions.paths` and, as written,
  `compilerOptions.baseUrl` from a `tsconfig.json` / `jsconfig.json`),
  `TsconfigPaths` (an exact key first, then the `*` key with the longest
  prefix, then the longest suffix), and `json::parse_jsonc` (comments,
  trailing commas and a leading byte order mark).
- `Tsconfig::jsx`, `jsx_factory`, `jsx_fragment_factory` and
  `jsx_import_source`: the `compilerOptions.jsx*` options as written.
