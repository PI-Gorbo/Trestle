//! Pins the builtin prelude in one snapshot. The corpus hides builtins (see
//! `normalise_binding_ids` in `corpus.rs`), so adding one changes only this file.

use trestle::builtin::{BUILTIN_FUNCTIONS, BUILTIN_LITERALS};

#[test]
fn builtin_types() {
    let types: Vec<_> = BUILTIN_LITERALS.iter().map(|t| (t.name, &t.ty)).collect();
    insta::assert_debug_snapshot!(types);
}

#[test]
fn builtin_functions() {
    // `implementation` is a fn pointer, whose Debug output isn't stable across builds.
    let functions: Vec<_> = BUILTIN_FUNCTIONS
        .iter()
        .map(|f| (f.name, f.num_args, (f.ty)()))
        .collect();
    insta::assert_debug_snapshot!(functions);
}
