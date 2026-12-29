use super::Effects;
use crate::semantic::BindingIndex;
use crate::tree::NodeIndex;

/// Single action of a running function.
#[derive(Clone, Copy, Debug)]
pub struct Step {
    /// Node that the action belongs to.
    pub node: NodeIndex,

    /// What the action does.
    pub operation: Operation,

    /// What the action may do besides computing a value.
    pub effects: Effects,
}

/// What a step does.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Operation {
    /// Loads a literal.
    Constant,

    /// Loads the variadic arguments.
    Variadic,

    /// Loads a variable.
    Read(BindingIndex),

    /// Stores into a variable. The node is the variable's name, the statement if that combines the
    /// old value with another, or the function if the variable is its receiver.
    Write(BindingIndex, Source),

    /// Loads a field, or the method of a method call.
    Get,

    /// Stores into a field, including one of a table constructor.
    Set(Source),

    /// Applies a unary, binary or compound assignment operator.
    Operate,

    /// Joins the parts of an interpolated string.
    Interpolate,

    /// Takes the value of the operand or branch that ran last.
    Select,

    /// Creates a table, before its fields are evaluated.
    Table,

    /// Creates a function.
    Closure,

    /// Creates a class, before its methods.
    Class,

    /// Calls a function or method.
    Call,

    /// Starts the next round of a `for` loop, or ends the loop.
    Iterate,

    /// Runs malformed syntax.
    Unknown,
}

/// Where a stored value comes from.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Source {
    /// The first or only value of an expression, or what a statement creates.
    Value(NodeIndex),

    /// A later value of a call or of the variadic arguments.
    Rest(NodeIndex),

    /// Nothing, which leaves nil.
    Nil,

    /// The caller of a function, or the iterator of a loop.
    External,
}
