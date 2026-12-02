use miette::SourceSpan;

use crate::{
    evaluate::Value,
    type_check::typed_ast::{Literal, Type},
};

#[derive(Debug, Clone)]
pub struct BuiltinFunctionValue {
    pub name: &'static str,
    pub num_args: usize,
    pub ty: fn() -> Type,
    pub implementation: fn(&[Value]) -> Value,
}

pub struct BuiltinType {
    pub name: &'static str,
    pub ty: Type,
}

pub const BUILTIN_LITERALS: &[BuiltinType] = &[
    BuiltinType {
        name: "Int",
        ty: Type::Literal(Literal::Int),
    },
    BuiltinType {
        name: "Float",
        ty: Type::Literal(Literal::Float),
    },
    BuiltinType {
        name: "String",
        ty: Type::Literal(Literal::String),
    },
    BuiltinType {
        name: "Bool",
        ty: Type::Literal(Literal::Bool),
    },
    BuiltinType {
        name: "Unit",
        ty: Type::Literal(Literal::Unit),
    },
];

fn func(parameter: Type, return_type: Type) -> Type {
    Type::Fn {
        parameter: Some(Box::new(parameter)),
        return_type: Box::new(return_type),
    }
}

const INT: Type = Type::Literal(Literal::Int);
const FLOAT: Type = Type::Literal(Literal::Float);
const STRING: Type = Type::Literal(Literal::String);
const BOOL: Type = Type::Literal(Literal::Bool);
const UNIT: Type = Type::Literal(Literal::Unit);

// Append only: builtin `i` is bound at `BindingId(i)`.
pub const BUILTIN_FUNCTIONS: &[BuiltinFunctionValue] = &[
    BuiltinFunctionValue {
        name: "concat",
        num_args: 2,
        ty: || func(STRING, func(STRING, STRING)),
        implementation: |args| {
            let [Value::String(str1), Value::String(str2)] = args else {
                unreachable!("type-check failed")
            };
            Value::String(format!("{str1}{str2}"))
        },
    },
    // shortcut: writes to stdout, lost in wasm; replace with a `log` effect.
    BuiltinFunctionValue {
        name: "print",
        num_args: 1,
        ty: || func(STRING, UNIT),
        implementation: |args| {
            let [Value::String(s)] = args else {
                unreachable!("type-check failed")
            };
            println!("{s}");
            Value::Unit
        },
    },
    BuiltinFunctionValue {
        name: "int_to_string",
        num_args: 1,
        ty: || func(INT, STRING),
        implementation: |args| {
            let [Value::Int(i)] = args else {
                unreachable!("type-check failed")
            };
            Value::String(i.to_string())
        },
    },
    BuiltinFunctionValue {
        name: "float_to_string",
        num_args: 1,
        ty: || func(FLOAT, STRING),
        implementation: |args| {
            let [Value::Float(f)] = args else {
                unreachable!("type-check failed")
            };
            Value::String(f.to_string())
        },
    },
    BuiltinFunctionValue {
        name: "bool_to_string",
        num_args: 1,
        ty: || func(BOOL, STRING),
        implementation: |args| {
            let [Value::Bool(b)] = args else {
                unreachable!("type-check failed")
            };
            Value::String(b.to_string())
        },
    },
    BuiltinFunctionValue {
        name: "int_to_float",
        num_args: 1,
        ty: || func(INT, FLOAT),
        implementation: |args| {
            let [Value::Int(i)] = args else {
                unreachable!("type-check failed")
            };
            Value::Float(*i as f64)
        },
    },
    // Truncates toward zero; NaN becomes 0 and out-of-range values saturate.
    BuiltinFunctionValue {
        name: "float_to_int",
        num_args: 1,
        ty: || func(FLOAT, INT),
        implementation: |args| {
            let [Value::Float(f)] = args else {
                unreachable!("type-check failed")
            };
            Value::Int(*f as i64)
        },
    },
    // Counts Unicode scalar values, not bytes.
    BuiltinFunctionValue {
        name: "string_length",
        num_args: 1,
        ty: || func(STRING, INT),
        implementation: |args| {
            let [Value::String(s)] = args else {
                unreachable!("type-check failed")
            };
            Value::Int(s.chars().count() as i64)
        },
    },
];

pub fn builtin_literals_type_names() -> impl Iterator<Item = &'static str> {
    BUILTIN_LITERALS
        .iter()
        .map(|prelude_type| prelude_type.name)
}

pub fn prelude_span() -> SourceSpan {
    SourceSpan::from(0..0)
}
