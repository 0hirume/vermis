use super::Value;
use crate::token::{Keyword, Symbol, TokenKind};
use crate::tree::Tree;

pub(super) fn unary(operator: TokenKind, operand: Value) -> Value {
    match (operator, operand) {
        (TokenKind::Keyword(Keyword::Not), operand) => operand
            .truthiness()
            .map_or(Value::Unknown, |is_truthy| Value::Boolean(!is_truthy)),

        (TokenKind::Symbol(Symbol::Subtract), Value::Number(number)) => Value::Number(-number),
        _ => Value::Unknown,
    }
}

pub(super) fn binary(tree: &Tree<'_>, operator: TokenKind, left: Value, right: Value) -> Value {
    let TokenKind::Symbol(operator) = operator else {
        return Value::Unknown;
    };

    match operator {
        Symbol::Equal => equals(tree, left, right).map_or(Value::Unknown, Value::Boolean),

        Symbol::NotEqual => {
            equals(tree, left, right).map_or(Value::Unknown, |is_equal| Value::Boolean(!is_equal))
        }

        Symbol::Concatenate | Symbol::ConcatenateAssignment if is_text(left) && is_text(right) => {
            Value::Truthy
        }

        _ => match (left, right) {
            (Value::Number(left), Value::Number(right)) => arithmetic(operator, left, right),
            _ => Value::Unknown,
        },
    }
}

fn arithmetic(operator: Symbol, left: f64, right: f64) -> Value {
    Value::Number(match operator {
        Symbol::Add | Symbol::AddAssignment => left + right,
        Symbol::Subtract | Symbol::SubtractAssignment => left - right,
        Symbol::Multiply | Symbol::MultiplyAssignment => left * right,
        Symbol::Divide | Symbol::DivideAssignment => left / right,
        Symbol::FloorDivide | Symbol::FloorDivideAssignment => (left / right).floor(),
        Symbol::Modulo | Symbol::ModuloAssignment => left - (left / right).floor() * right,
        Symbol::Power | Symbol::PowerAssignment => left.powf(right),
        Symbol::LessThan => return Value::Boolean(left < right),
        Symbol::LessThanOrEqual => return Value::Boolean(left <= right),
        Symbol::GreaterThan => return Value::Boolean(left > right),
        Symbol::GreaterThanOrEqual => return Value::Boolean(left >= right),
        _ => return Value::Unknown,
    })
}

fn is_text(value: Value) -> bool {
    matches!(value, Value::Number(_) | Value::String(_))
}

#[expect(clippy::float_cmp, reason = "Luau compares numbers exactly")]
fn equals(tree: &Tree<'_>, left: Value, right: Value) -> Option<bool> {
    match (left, right) {
        (Value::Truthy, Value::Nil | Value::Boolean(false))
        | (Value::Nil | Value::Boolean(false), Value::Truthy)
        | (Value::Falsy, Value::Boolean(true))
        | (Value::Boolean(true), Value::Falsy) => Some(false),

        (Value::Truthy | Value::Falsy | Value::Unknown, _)
        | (_, Value::Truthy | Value::Falsy | Value::Unknown)
        | (Value::Table(_), Value::Table(_))
        | (Value::Function(_), Value::Function(_)) => None,

        (Value::Number(left), Value::Number(right)) => Some(left == right),

        (Value::String(left), Value::String(right)) => {
            (tree.text(left) == tree.text(right)).then_some(true)
        }

        _ => Some(left == right),
    }
}
