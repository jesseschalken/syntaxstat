use tree_sitter_language::LanguageFn;

unsafe extern "C" {
    fn tree_sitter_objcpp() -> *const ();
}

/// The bundled Objective-C++ grammar, including C++ and Objective-C syntax.
pub const LANGUAGE: LanguageFn = unsafe { LanguageFn::from_raw(tree_sitter_objcpp) };
