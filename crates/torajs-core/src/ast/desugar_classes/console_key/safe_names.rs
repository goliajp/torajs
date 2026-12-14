use crate::ast::dynamic_code::names_code_global;

pub(super) fn safe_binding(name: &str) -> bool {
    !matches!(name, "console" | "Object" | "JSON" | "undefined")
        && !names_code_global(name)
        && !name.starts_with("__ccmk_")
}

pub(super) fn safe_property(name: &str) -> bool {
    !names_code_global(name)
        && !name.starts_with("__")
        && !matches!(
            name,
            "constructor"
                | "getOwnPropertyDescriptor"
                | "getOwnPropertyDescriptors"
                | "defineProperty"
                | "defineProperties"
                | "getPrototypeOf"
        )
}
