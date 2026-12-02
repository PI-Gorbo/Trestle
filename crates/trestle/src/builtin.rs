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

pub const BUILTIN_FUNCTIONS: &[BuiltinFunctionValue] = &[BuiltinFunctionValue {
    name: "concat",
    num_args: 2,
    ty: || Type::Fn {
        parameter: Some(Box::new(Type::Literal(Literal::String))),
        return_type: Box::new(Type::Fn {
            parameter: Some(Box::new(Type::Literal(Literal::String))),
            return_type: Box::new(Type::Literal(Literal::String)),
        }),
    },
    implementation: |args| {
        let [Value::String(str1), Value::String(str2)] = args else {
            unreachable!("type-check failed")
        };
        Value::String(format!("{str1}{str2}"))
    },
}];

pub fn builtin_literals_type_names() -> impl Iterator<Item = &'static str> {
    BUILTIN_LITERALS
        .iter()
        .map(|prelude_type| prelude_type.name)
}

pub fn prelude_span() -> SourceSpan {
    SourceSpan::from(0..0)
}
