//! The `fs` / `fs/promises` runtime namespace arms of
//! [`super::try_match`], one family moved out whole.

use crate::check::Type;

pub(super) fn try_match(obj_ty: &Type, name: &str) -> Option<Type> {
    let ty = match (obj_ty, name) {
        /* v0.3 #1 — fs module surface (Phase 2.0a substrate).
         * Synchronous file I/O; throw on error is Phase 2.0b. */
        (Type::Object("fs"), "readFileSync") => {
            Type::Function(vec![Type::String], Box::new(Type::String))
        }
        (Type::Object("fs"), "writeFileSync" | "appendFileSync") => {
            Type::Function(vec![Type::String, Type::String], Box::new(Type::Void))
        }
        (Type::Object("fs"), "unlinkSync" | "mkdirSync") => {
            Type::Function(vec![Type::String], Box::new(Type::Void))
        }
        (Type::Object("fs"), "existsSync") => {
            Type::Function(vec![Type::String], Box::new(Type::Boolean))
        }
        /* T-18.b (v0.5.0) — fs.readdirSync(path) returns
         * Array<string> with one entry per child (`.` /
         * `..` filtered, matching bun spec). */
        (Type::Object("fs"), "readdirSync") => Type::Function(
            vec![Type::String],
            Box::new(Type::Array(Box::new(Type::String))),
        ),
        // the errno-answering helpers the self-hosted module functions
        // read: `access(2)`'s errno (0 on success), an errno's libuv
        // code and text, and a string as `util.inspect` spells it
        (Type::Object("fs"), "accessErrno") => {
            Type::Function(vec![Type::String, Type::Number], Box::new(Type::Number))
        }
        (Type::Object("fs"), "errnoCode" | "errnoText") => {
            Type::Function(vec![Type::Number], Box::new(Type::String))
        }
        (Type::Object("fs"), "inspectStr") => {
            Type::Function(vec![Type::String], Box::new(Type::String))
        }
        (Type::Object("fs_promises"), "readdir") => Type::Function(
            vec![Type::String],
            Box::new(Type::Promise(Box::new(Type::Array(Box::new(Type::String))))),
        ),
        /* T-18.a (v0.5.0) — `fs/promises` module. Each
         * method calls the matching sync helper from
         * `fs.<X>Sync` then wraps the result in
         * Promise.resolve(...). MVP "synchronous-then-
         * resolve" — real I/O suspension needs T-16
         * state-machine async/await. Bun-parity:
         * `import { readFile } from "fs/promises"; await
         * readFile(p)` yields the file contents
         * byte-identical with bun. */
        (Type::Object("fs_promises"), "readFile") => Type::Function(
            vec![Type::String],
            Box::new(Type::Promise(Box::new(Type::String))),
        ),
        (Type::Object("fs_promises"), "writeFile" | "appendFile") => Type::Function(
            vec![Type::String, Type::String],
            Box::new(Type::Promise(Box::new(Type::Void))),
        ),
        (Type::Object("fs_promises"), "unlink" | "mkdir") => Type::Function(
            vec![Type::String],
            Box::new(Type::Promise(Box::new(Type::Void))),
        ),
        (Type::Object("fs_promises"), "exists") => Type::Function(
            vec![Type::String],
            Box::new(Type::Promise(Box::new(Type::Boolean))),
        ),
        _ => return None,
    };
    Some(ty)
}
