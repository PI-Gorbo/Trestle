mod error;

pub use error::EvalError;

use std::collections::BTreeMap;
use std::rc::Rc;

use miette::SourceSpan;

use crate::binding_resolution::BindingId;
use crate::builtin::{BUILTIN_FUNCTIONS, BuiltinFunctionValue};
use crate::parse::ast::{BinaryOp, UnaryOp};
use crate::type_check::typed_ast::{
    self, ExpressionKind, TypeCheckedExpression, TypeCheckedLiteral, TypeCheckedProgram,
};

#[derive(Debug, Clone)]
pub struct ClosureValue {
    pub lambda: Rc<typed_ast::Lambda>,
    pub env: Environment,
    pub self_binding: Option<BindingId>,
}

#[derive(Debug, Clone)]
pub struct BuiltInFunction {
    pub value: BuiltinFunctionValue,
    pub args: Vec<Value>,
}

#[derive(Debug, Clone)]
pub enum Value {
    Int(i64),
    Bool(bool),
    Float(f64),
    String(String),
    Record(BTreeMap<String, Value>),
    Unit,
    Closure(ClosureValue),
    BuiltInFunction(BuiltInFunction),
}

#[derive(Debug, Clone, Default)]
pub struct Environment(Option<Rc<Scope>>);

#[derive(Debug)]
struct Scope {
    id: BindingId,
    value: Value,
    parent: Option<Rc<Scope>>,
}

impl Environment {
    fn new() -> Self {
        Environment(None)
    }

    pub fn new_with_builtin_values() -> Self {
        BUILTIN_FUNCTIONS
            .iter()
            .enumerate()
            .fold(Environment::new(), |agg, (index, builtin)| {
                let binding_id = BindingId(index);

                agg.extend(
                    binding_id,
                    Value::BuiltInFunction(BuiltInFunction {
                        value: builtin.clone(),
                        args: Vec::new(),
                    }),
                )
            })
    }

    pub fn extend(&self, id: BindingId, value: Value) -> Self {
        Self(Some(Rc::new(Scope {
            id,
            value,
            parent: self.0.clone(),
        })))
    }

    pub fn lookup(&self, id: BindingId) -> Option<&Value> {
        let mut current = self.0.as_deref();
        while let Some(scope) = current {
            if scope.id == id {
                return Some(&scope.value);
            }
            current = scope.parent.as_deref();
        }
        None
    }
}

pub fn evaluate(program: TypeCheckedProgram) -> Result<Value, EvalError> {
    program
        .expressions
        .iter()
        .try_fold(
            (Environment::new_with_builtin_values(), Value::Unit),
            |(mut env, _), expr| {
                let value = eval_expr(&mut env, expr)?;

                Ok((env, value))
            },
        )
        .map(|(_, value)| value)
}

fn eval_expr(env: &mut Environment, expr: &TypeCheckedExpression) -> Result<Value, EvalError> {
    match &expr.kind {
        ExpressionKind::Literal(literal) => Ok(match literal {
            TypeCheckedLiteral::Int(value) => Value::Int(*value),
            TypeCheckedLiteral::Bool(value) => Value::Bool(*value),
            TypeCheckedLiteral::Float(value) => Value::Float(*value),
            TypeCheckedLiteral::String(value) => Value::String(value.clone()),
            TypeCheckedLiteral::Unit => Value::Unit,
            TypeCheckedLiteral::Record(fields) => Value::Record(
                fields
                    .iter()
                    .map(|(name, field)| Ok((name.clone(), eval_expr(env, field)?)))
                    .collect::<Result<BTreeMap<_, _>, EvalError>>()?,
            ),
        }),

        ExpressionKind::Var(id) => Ok(env
            .lookup(*id)
            .ok_or_else(|| {
                EvalError::invariant_due_to_type_check(
                    expr.span,
                    "resolved variable is not bound in the environment",
                )
            })?
            .clone()),

        ExpressionKind::Binary(op, lhs, rhs) => {
            let lhs = eval_expr(env, lhs)?;
            let rhs = eval_expr(env, rhs)?;
            eval_binary(*op, lhs, rhs, expr.span)
        }

        ExpressionKind::Let { binding, value } => {
            let mut bound = eval_expr(env, value)?;

            // If the RHS of the expression is a lambda, then when we evaluate it, it will be a closure.
            if let (ExpressionKind::Lambda(_), Value::Closure(ClosureValue { self_binding, .. })) =
                (&value.kind, &mut bound)
            {
                // We then 'inject' the binding
                *self_binding = Some(*binding);
            }

            *env = env.extend(*binding, bound);
            Ok(Value::Unit)
        }

        ExpressionKind::Unary(op, operand) => {
            let evaluated_operand = eval_expr(env, operand)?;
            eval_unary(*op, evaluated_operand, operand.span)
        }

        ExpressionKind::If {
            condition,
            then_branch,
            else_branch,
        } => {
            let Value::Bool(taken) = eval_expr(env, condition)? else {
                return Err(EvalError::invariant_due_to_type_check(
                    condition.span,
                    "if condition did not evaluate to a Bool",
                ));
            };
            match (taken, else_branch) {
                (true, _) => eval_expr(env, then_branch),
                (false, Some(else_branch)) => eval_expr(env, else_branch),
                (false, None) => Ok(Value::Unit),
            }
        }

        ExpressionKind::Lambda(lambda) => Ok(Value::Closure(ClosureValue {
            lambda: Rc::new(lambda.clone()),
            env: env.clone(),
            self_binding: None,
        })),

        ExpressionKind::FunctionInvocation {
            function,
            arguments,
        } => {
            let evaluated_function = eval_expr(env, function)?;

            if arguments.is_empty() {
                if let Value::Closure(ClosureValue { lambda, .. }) = &evaluated_function {
                    if lambda.parameter.is_none() {
                        return Ok(apply(evaluated_function, None, function.span)?);
                    }
                }
            }

            let applied_function_result =
                arguments
                    .iter()
                    .try_fold(evaluated_function, |evaluated_function, arg| {
                        let evaluated_arg = eval_expr(env, arg)?;
                        Ok(apply(
                            evaluated_function,
                            Some(evaluated_arg),
                            function.span,
                        )?)
                    });

            applied_function_result
        }

        ExpressionKind::Block(exprs) => {
            let mut inner = env.clone();
            let mut result = Value::Unit;
            for expr in exprs {
                result = eval_expr(&mut inner, expr)?;
            }

            Ok(result)
        }

        ExpressionKind::FieldAccess { field_name, target } => {
            let evaluated_target = eval_expr(env, target)?;
            let Value::Record(record_inner) = evaluated_target else {
                return Err(EvalError::invariant_due_to_type_check(
                    target.span,
                    "field access target did not evaluate to a record",
                ));
            };

            record_inner.get(field_name).cloned().ok_or_else(|| {
                EvalError::invariant_due_to_type_check(
                    expr.span,
                    "record is missing a type-checked field",
                )
            })
        }

        ExpressionKind::TypeDeclaration {
            identifier: _,
            type_expression: _,
        } => Ok(Value::Unit),
    }
}

fn apply_closure(
    ClosureValue {
        lambda,
        env,
        self_binding,
    }: ClosureValue,
    arg: Option<Value>,
    span: SourceSpan,
) -> Result<Value, EvalError> {
    // Register the self_binding in the environment, BEFORE we apply.
    let env = match self_binding {
        Some(binding_id) => env.extend(
            binding_id,
            Value::Closure(ClosureValue {
                lambda: lambda.clone(),
                env: env.clone(),
                self_binding,
            }),
        ),
        None => env,
    };

    let mut env = match (arg, &lambda.parameter) {
        (Some(arg), Some(param)) => env.extend(param.binding, arg),
        (None, None) => env,
        _ => {
            return Err(EvalError::invariant_due_to_type_check(
                span,
                "argument count does not match the closure's parameter",
            ));
        }
    };

    eval_expr(&mut env, &lambda.body)
}

fn apply_builtin(
    mut builtin_function: BuiltInFunction,
    arg: Option<Value>,
) -> Result<Value, EvalError> {
    if let Some(arg) = arg {
        builtin_function.args.push(arg);
    }

    if builtin_function.value.num_args == builtin_function.args.len() {
        // Apply the collected arguments to the implementation
        return Ok((builtin_function.value.implementation)(
            &builtin_function.args,
        ));
    }

    Ok(Value::BuiltInFunction(builtin_function))
}

fn apply(closure: Value, arg: Option<Value>, span: SourceSpan) -> Result<Value, EvalError> {
    match closure {
        Value::Closure(closure_value) => apply_closure(closure_value, arg, span),
        Value::BuiltInFunction(builtin_function) => apply_builtin(builtin_function, arg),
        _ => {
            return Err(EvalError::invariant_due_to_type_check(
                span,
                "cannot apply to a value that is not a closure or builtin function",
            ));
        }
    }
}

fn eval_binary(op: BinaryOp, lhs: Value, rhs: Value, span: SourceSpan) -> Result<Value, EvalError> {
    match op {
        BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div => {
            let (Value::Int(l), Value::Int(r)) = (lhs, rhs) else {
                return Err(EvalError::invariant_due_to_type_check(
                    span,
                    "arithmetic operands did not evaluate to Ints",
                ));
            };

            let (symbol, result) = match op {
                BinaryOp::Add => ("+", l.checked_add(r)),
                BinaryOp::Sub => ("-", l.checked_sub(r)),
                BinaryOp::Mul => ("*", l.checked_mul(r)),
                BinaryOp::Div if r == 0 => return Err(EvalError::DivisionByZero { span }),

                BinaryOp::Div => ("/", l.checked_div(r)),
                _ => unreachable!(),
            };

            result.map(Value::Int).ok_or(EvalError::ArithmeticOverflow {
                operator: symbol,
                lhs: l,
                rhs: r,
                span,
            })
        }

        BinaryOp::Lt
        | BinaryOp::Gt
        | BinaryOp::Le
        | BinaryOp::Ge
        | BinaryOp::Eq
        | BinaryOp::Neq => {
            let (Value::Int(l), Value::Int(r)) = (lhs, rhs) else {
                return Err(EvalError::invariant_due_to_type_check(
                    span,
                    "comparison operands did not evaluate to Ints",
                ));
            };

            Ok(Value::Bool(match op {
                BinaryOp::Lt => l < r,
                BinaryOp::Gt => l > r,
                BinaryOp::Le => l <= r,
                BinaryOp::Ge => l >= r,
                BinaryOp::Eq => l == r,
                BinaryOp::Neq => l != r,
                _ => unreachable!(),
            }))
        }

        BinaryOp::And | BinaryOp::Or => {
            let (Value::Bool(l), Value::Bool(r)) = (lhs, rhs) else {
                return Err(EvalError::invariant_due_to_type_check(
                    span,
                    "logical operands did not evaluate to Bools",
                ));
            };

            Ok(Value::Bool(match op {
                BinaryOp::And => l && r,
                BinaryOp::Or => l || r,
                _ => unreachable!(),
            }))
        }
        BinaryOp::Pipe => {
            let output = apply(rhs, Some(lhs), span)?;
            Ok(output)
        }
    }
}

fn eval_unary(op: UnaryOp, operand: Value, span: SourceSpan) -> Result<Value, EvalError> {
    match op {
        UnaryOp::Neg => {
            let Value::Int(n) = operand else {
                return Err(EvalError::invariant_due_to_type_check(
                    span,
                    "negation operand did not evaluate to an Int",
                ));
            };

            n.checked_neg()
                .map(Value::Int)
                .ok_or(EvalError::ArithmeticOverflow {
                    operator: "-",
                    lhs: 0,
                    rhs: n,
                    span,
                })
        }
        UnaryOp::Not => {
            let Value::Bool(b) = operand else {
                return Err(EvalError::invariant_due_to_type_check(
                    span,
                    "`!` operand did not evaluate to a Bool",
                ));
            };
            Ok(Value::Bool(!b))
        }
    }
}
