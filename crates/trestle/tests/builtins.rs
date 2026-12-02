//! Pins the builtin prelude in one snapshot. The corpus hides builtins (see
//! `normalise_binding_ids` in `corpus.rs`), so adding one changes only this file.

use trestle::binding_resolution::BindingId;
use trestle::builtin::{BUILTIN_FUNCTIONS, BUILTIN_LITERALS};
use trestle::evaluate::{BuiltInFunction, Environment, Value};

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

#[test]
fn builtin_values() {
    // The evaluator seeds builtin `i` at `BindingId(i)`; the corpus hides these scopes.
    let env = Environment::new_with_builtin_values();
    let values: Vec<_> = (0..BUILTIN_FUNCTIONS.len())
        .map(|i| match env.lookup(BindingId(i)) {
            Some(Value::BuiltInFunction(BuiltInFunction { value, args })) => {
                (i, value.name, value.num_args, args)
            }
            other => panic!("expected builtin at BindingId({i}), got {other:?}"),
        })
        .collect();
    insta::assert_debug_snapshot!(values);
}
