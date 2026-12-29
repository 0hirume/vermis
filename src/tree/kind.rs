use std::ops::Range;
use std::slice;

use super::field::{CAPACITY, Packed, Slot};
use super::storage::{Extent, Storage};
use super::{NodeIndex, NodeList, TokenIndex};

/// Node that is about to be stored.
pub(crate) trait Syntax {
    const TAG: Tag;

    /// Packs the fields into a word, moving them to `words` if one is too few.
    fn pack(self, words: &mut Vec<u32>) -> u32;
}

/// Defines every kind of node once, along with its packed form.
///
/// Fields are declared in source order.
macro_rules! schema {
    ($(
        $(#[$description:meta])*
        $kind:ident $({ $( $(#[$detail:meta])* $field:ident: $type:ty, )* })?,
    )*) => {
        /// Named syntax fields; optional fields may be absent or missing during recovery.
        #[derive(Clone, Copy, Debug, Eq, PartialEq)]
        pub enum NodeKind {
            $( $(#[$description])* $kind $({ $( $(#[$detail])* $field: $type, )* })?, )*
        }

        /// Kind of a node, without its fields.
        #[derive(Clone, Copy, Debug, Eq, PartialEq)]
        pub enum Tag {
            $( $(#[$description])* $kind, )*
        }

        impl Tag {
            /// Every kind of node.
            pub const ALL: &'static [Self] = &[$( Self::$kind, )*];

            /// Returns the packed form of the kind's fields.
            pub(super) const fn slots(self) -> &'static [Slot] {
                match self {
                    $( Self::$kind => &[$($( <$type as Packed>::SLOT, )*)?], )*
                }
            }
        }

        impl NodeKind {
            pub(super) fn store(
                self,
                storage: &mut Storage,
                tokens: Range<TokenIndex>,
            ) -> NodeIndex {
                match self {
                    $( Self::$kind $({ $( $field, )* })? => storage.push(
                        syntax::$kind { $($( $field, )*)? },
                        tokens,
                        Extent::Token,
                    ), )*
                }
            }

            /// Restores a node from its packed fields.
            #[cfg_attr(not(debug_assertions), inline(always))]
            pub(super) fn unpack(tag: Tag, data: &u32, words: &[u32]) -> Self {
                match tag {
                    $( Tag::$kind => {
                        let fields = load(const { Tag::$kind.slots() }, data, words);
                        $($( let ($field, fields) = <$type>::unpack(fields); )*)?
                        debug_assert!(fields.is_empty());

                        Self::$kind $({ $( $field, )* })?
                    } )*
                }
            }
        }

        /// One type for each kind of node, so that storing a node needs no dispatch.
        pub(crate) mod syntax {
            use super::*;

            $(
                pub(crate) struct $kind {
                    $($( pub(crate) $field: $type, )*)?
                }

                impl Syntax for $kind {
                    const TAG: Tag = Tag::$kind;

                    #[cfg_attr(not(debug_assertions), inline(always))]
                    fn pack(self, words: &mut Vec<u32>) -> u32 {
                        let fields = Fields::default();
                        $($( let fields = self.$field.pack(fields); )*)?

                        fields.store(words)
                    }
                }
            )*
        }
    };
}

/// Packed fields of one node.
#[derive(Default)]
pub(super) struct Fields {
    words: [u32; CAPACITY],
    length: usize,
}

impl Fields {
    #[inline]
    pub(super) fn with(mut self, word: u32) -> Self {
        self.words[self.length] = word;
        self.length += 1;

        self
    }

    /// Stores the fields, returning the node's data.
    #[cfg_attr(not(debug_assertions), inline(always))]
    fn store(&self, words: &mut Vec<u32>) -> u32 {
        match self.words[..self.length] {
            [] => 0,
            [word] => word,

            ref fields => {
                let offset = words.len() as u32;
                words.extend_from_slice(fields);

                offset
            }
        }
    }
}

/// Returns the packed fields described by `slots`.
#[cfg_attr(not(debug_assertions), inline(always))]
pub(super) fn load<'words>(
    slots: &[Slot],
    data: &'words u32,
    words: &'words [u32],
) -> &'words [u32] {
    match Slot::total(slots) {
        0 => &[],
        1 => slice::from_ref(data),
        length => &words[*data as usize..][..length],
    }
}

schema! {
    /// Complete source file.
    Root {
        /// Top-level statement block.
        block: NodeIndex,
        /// End-of-input token.
        end_of_file: TokenIndex,
    },

    /// Ordered statements.
    Block {
        /// Statements in source order.
        statements: NodeList,
    },

    /// Source consumed during recovery.
    Error,

    /// Required syntax absent from the source.
    Missing,

    /// Identifier.
    Name {
        /// Source token.
        token: TokenIndex,
    },

    /// Numeric literal.
    Number {
        /// Source token.
        token: TokenIndex,
    },

    /// String literal or interpolation segment.
    String {
        /// Source token.
        token: TokenIndex,
    },

    /// Boolean literal.
    Boolean {
        /// Source token.
        token: TokenIndex,
    },

    /// Nil literal.
    Nil {
        /// Source token.
        token: TokenIndex,
    },

    /// Variadic expression or parameter.
    Variadic {
        /// `...` token.
        ellipsis: TokenIndex,
        /// `:` token.
        colon: Option<TokenIndex>,
        /// Type annotation.
        annotation: Option<NodeIndex>,
    },

    /// Local variable declaration.
    Local {
        /// Leading keyword token.
        keyword: TokenIndex,
        /// Declared bindings.
        bindings: NodeList,
        /// `=` token.
        assignment: Option<TokenIndex>,
        /// Value expressions in source order.
        values: NodeList,
    },

    /// Constant declaration.
    Constant {
        /// Leading keyword token.
        keyword: TokenIndex,
        /// Declared bindings.
        bindings: NodeList,
        /// `=` token.
        assignment: Option<TokenIndex>,
        /// Value expressions in source order.
        values: NodeList,
    },

    /// Assignment statement.
    Assignment {
        /// Assignment targets.
        targets: NodeList,
        /// `=` token.
        assignment: Option<TokenIndex>,
        /// Value expressions in source order.
        values: NodeList,
    },

    /// Compound assignment statement.
    CompoundAssignment {
        /// Assignment target.
        target: NodeIndex,
        /// Operator token.
        operator: TokenIndex,
        /// Value expression.
        value: NodeIndex,
    },

    /// Call used as a statement.
    CallStatement {
        /// Call expression.
        call: NodeIndex,
    },

    /// Function declaration or expression.
    Function {
        /// Attributes in source order.
        attributes: Option<NodeIndex>,
        /// Declaration prefix, such as `local` or `declare`.
        prefix: Option<TokenIndex>,
        /// Leading keyword token.
        keyword: Option<TokenIndex>,
        /// Name node.
        name: Option<NodeIndex>,
        /// Generic parameter list.
        generics: Option<NodeIndex>,
        /// Function parameters.
        parameters: NodeIndex,
        /// Return type syntax.
        returns: Option<NodeIndex>,
        /// Statement body.
        body: Option<NodeIndex>,
        /// `end` token.
        end: Option<TokenIndex>,
    },

    /// Qualified function name.
    FunctionName {
        /// Name components separated by dots.
        path: NodeList,
        /// `:` token.
        colon: Option<TokenIndex>,
        /// Method name.
        method: Option<NodeIndex>,
    },

    /// Function parameter list.
    Parameters {
        /// Opening delimiter token.
        opening: Option<TokenIndex>,
        /// Function parameters.
        parameters: NodeList,
        /// Closing delimiter token.
        closing: Option<TokenIndex>,
    },

    /// Name with an optional type annotation.
    Binding {
        /// Name node.
        name: NodeIndex,
        /// `:` token.
        colon: Option<TokenIndex>,
        /// Type annotation.
        annotation: Option<NodeIndex>,
    },

    /// Return type annotation.
    Returns {
        /// `:` token.
        colon: TokenIndex,
        /// Type annotation.
        annotation: NodeIndex,
    },

    /// Conditional statement.
    If {
        /// If and elseif branches.
        branches: NodeList,
        /// Else branch.
        otherwise: Option<NodeIndex>,
        /// `end` token.
        end: Option<TokenIndex>,
    },

    /// If or elseif branch.
    Branch {
        /// Leading keyword token.
        keyword: TokenIndex,
        /// Condition expression or binding.
        condition: NodeIndex,
        /// `then` token.
        then: Option<TokenIndex>,
        /// Statement body.
        body: NodeIndex,
    },

    /// Else branch.
    Else {
        /// Leading keyword token.
        keyword: TokenIndex,
        /// Statement body.
        body: NodeIndex,
    },

    /// While loop.
    While {
        /// Leading keyword token.
        keyword: TokenIndex,
        /// Condition expression or binding.
        condition: NodeIndex,
        /// `do` token.
        do_keyword: Option<TokenIndex>,
        /// Statement body.
        body: NodeIndex,
        /// `end` token.
        end: Option<TokenIndex>,
    },

    /// Repeat-until loop.
    Repeat {
        /// Leading keyword token.
        keyword: TokenIndex,
        /// Statement body.
        body: NodeIndex,
        /// `until` token.
        until: Option<TokenIndex>,
        /// Condition expression or binding.
        condition: NodeIndex,
    },

    /// Numeric for loop.
    NumericFor {
        /// Leading keyword token.
        keyword: TokenIndex,
        /// Declared binding.
        binding: NodeIndex,
        /// `=` token.
        assignment: Option<TokenIndex>,
        /// Initial loop value.
        start: NodeIndex,
        /// Comma before the limit.
        range_separator: Option<TokenIndex>,
        /// Loop limit expression.
        end: NodeIndex,
        /// Comma before the step.
        step_separator: Option<TokenIndex>,
        /// Loop step expression.
        step: Option<NodeIndex>,
        /// `do` token.
        do_keyword: Option<TokenIndex>,
        /// Statement body.
        body: NodeIndex,
        /// `end` token.
        end_keyword: Option<TokenIndex>,
    },

    /// Generic for loop.
    GenericFor {
        /// Leading keyword token.
        keyword: TokenIndex,
        /// Declared bindings.
        bindings: NodeList,
        /// `in` token.
        in_keyword: Option<TokenIndex>,
        /// Value expressions in source order.
        values: NodeList,
        /// `do` token.
        do_keyword: Option<TokenIndex>,
        /// Statement body.
        body: NodeIndex,
        /// `end` token.
        end: Option<TokenIndex>,
    },

    /// Do block.
    Do {
        /// Leading keyword token.
        keyword: TokenIndex,
        /// Statement body.
        body: NodeIndex,
        /// `end` token.
        end: Option<TokenIndex>,
    },

    /// Return statement.
    Return {
        /// Leading keyword token.
        keyword: TokenIndex,
        /// Value expressions in source order.
        values: NodeList,
    },

    /// Break statement.
    Break {
        /// Leading keyword token.
        keyword: TokenIndex,
    },

    /// Continue statement.
    Continue {
        /// Leading keyword token.
        keyword: TokenIndex,
    },

    /// Exported declaration.
    Export {
        /// Attributes in source order.
        attributes: Option<NodeIndex>,
        /// Leading keyword token.
        keyword: TokenIndex,
        /// Declared syntax.
        declaration: NodeIndex,
    },

    /// Type alias declaration.
    TypeAlias {
        /// Leading keyword token.
        keyword: TokenIndex,
        /// Name node.
        name: NodeIndex,
        /// Generic parameter list.
        generics: Option<NodeIndex>,
        /// `=` token.
        assignment: Option<TokenIndex>,
        /// Type annotation.
        annotation: NodeIndex,
    },

    /// Ambient declaration.
    Declaration {
        /// Leading keyword token.
        keyword: TokenIndex,
        /// `extern` token.
        external: Option<TokenIndex>,
        /// Declared syntax.
        declaration: NodeIndex,
    },

    /// Class declaration.
    Class {
        /// `local` or `const` token.
        prefix: Option<TokenIndex>,
        /// `open` token.
        open: Option<TokenIndex>,
        /// Leading keyword token.
        keyword: Option<TokenIndex>,
        /// Name node.
        name: NodeIndex,
        /// Superclass clause.
        extends: Option<NodeIndex>,
        /// `with` token.
        with: Option<TokenIndex>,
        /// Class members in source order.
        members: NodeList,
        /// `end` token.
        end: Option<TokenIndex>,
    },

    /// Class property.
    Property {
        /// Visibility modifier token.
        public: TokenIndex,
        /// Declared binding.
        binding: NodeIndex,
    },

    /// Superclass clause.
    Extends {
        /// Leading keyword token.
        keyword: TokenIndex,
        /// Superclass expression.
        superclass: NodeIndex,
    },

    /// Function attributes.
    Attributes {
        /// Attributes in source order.
        attributes: NodeList,
    },

    /// Bracketed attribute group.
    AttributeGroup {
        /// Opening delimiter token.
        opening: TokenIndex,
        /// Attributes in source order.
        attributes: NodeList,
        /// Closing delimiter token.
        closing: Option<TokenIndex>,
    },

    /// Single attribute.
    Attribute {
        /// Name node.
        name: NodeIndex,
        /// Argument syntax.
        arguments: Option<NodeIndex>,
    },

    /// Call arguments.
    Arguments {
        /// Opening delimiter token.
        opening: Option<TokenIndex>,
        /// Value expressions in source order.
        values: NodeList,
        /// Closing delimiter token.
        closing: Option<TokenIndex>,
    },

    /// Generic parameter list.
    Generics {
        /// Opening delimiter token.
        opening: TokenIndex,
        /// Function parameters.
        parameters: NodeList,
        /// Closing delimiter token.
        closing: Option<TokenIndex>,
    },

    /// Generic parameter with an optional default.
    Generic {
        /// Name node.
        name: NodeIndex,
        /// `...` token.
        ellipsis: Option<TokenIndex>,
        /// `=` token.
        assignment: Option<TokenIndex>,
        /// Default type or type pack.
        default: Option<NodeIndex>,
    },

    /// Unary expression.
    Unary {
        /// Operator token.
        operator: TokenIndex,
        /// Operand expression.
        operand: NodeIndex,
    },

    /// Binary expression.
    Binary {
        /// Left operand.
        left: NodeIndex,
        /// Operator token.
        operator: TokenIndex,
        /// Right operand.
        right: NodeIndex,
    },

    /// Parenthesized expression.
    Group {
        /// Opening delimiter token.
        opening: TokenIndex,
        /// Expression node.
        expression: NodeIndex,
        /// Closing delimiter token.
        closing: Option<TokenIndex>,
    },

    /// Function call.
    Call {
        /// Called expression.
        callee: NodeIndex,
        /// Argument syntax.
        arguments: NodeIndex,
    },

    /// Method call.
    MethodCall {
        /// Receiver expression.
        receiver: NodeIndex,
        /// `:` token.
        colon: TokenIndex,
        /// Method name.
        method: NodeIndex,
        /// Explicit type arguments.
        instantiation: Option<NodeIndex>,
        /// Argument syntax.
        arguments: NodeIndex,
    },

    /// Named field access.
    Field {
        /// Receiver expression.
        receiver: NodeIndex,
        /// `.` token.
        dot: TokenIndex,
        /// Name node.
        name: NodeIndex,
    },

    /// Indexed access.
    Index {
        /// Receiver expression.
        receiver: NodeIndex,
        /// Opening delimiter token.
        opening: TokenIndex,
        /// Field key.
        key: NodeIndex,
        /// Closing delimiter token.
        closing: Option<TokenIndex>,
    },

    /// Explicit type instantiation.
    Instantiate {
        /// Expression node.
        expression: NodeIndex,
        /// Argument syntax.
        arguments: NodeIndex,
    },

    /// Double-angle type argument wrapper.
    InstantiationArguments {
        /// Opening delimiter token.
        opening: TokenIndex,
        /// Argument syntax.
        arguments: NodeIndex,
        /// Closing delimiter token.
        closing: Option<TokenIndex>,
    },

    /// Type assertion.
    Assertion {
        /// Expression node.
        expression: NodeIndex,
        /// Operator token.
        operator: TokenIndex,
        /// Type annotation.
        annotation: NodeIndex,
    },

    /// If expression.
    Conditional {
        /// Leading keyword token.
        keyword: TokenIndex,
        /// Condition expression or binding.
        condition: NodeIndex,
        /// `then` token.
        then: Option<TokenIndex>,
        /// Value when the condition holds.
        truthy: NodeIndex,
        /// `else` or `elseif` token.
        else_keyword: Option<TokenIndex>,
        /// Value when the condition is false.
        falsy: NodeIndex,
    },

    /// Interpolated string.
    Interpolation {
        /// String segments and expressions in source order.
        segments: NodeList,
    },

    /// Table constructor.
    Table {
        /// Opening delimiter token.
        opening: TokenIndex,
        /// Table fields in source order.
        fields: NodeList,
        /// Closing delimiter token.
        closing: Option<TokenIndex>,
    },

    /// Table constructor field.
    TableField {
        /// Opening delimiter token.
        opening: Option<TokenIndex>,
        /// Field key.
        key: Option<NodeIndex>,
        /// Closing delimiter token.
        closing: Option<TokenIndex>,
        /// `=` token.
        assignment: Option<TokenIndex>,
        /// Value expression.
        value: NodeIndex,
    },

    /// Type reference.
    TypeName {
        /// Type namespace.
        namespace: Option<NodeIndex>,
        /// `.` token.
        dot: Option<TokenIndex>,
        /// Name node.
        name: NodeIndex,
        /// Argument syntax.
        arguments: Option<NodeIndex>,
    },

    /// Table or array type.
    TypeTable {
        /// Opening delimiter token.
        opening: TokenIndex,
        /// `read` or `write` token.
        access: Option<TokenIndex>,
        /// Array element type.
        element: Option<NodeIndex>,
        /// Table fields in source order.
        fields: NodeList,
        /// Closing delimiter token.
        closing: Option<TokenIndex>,
    },

    /// Named table type field.
    TypeField {
        /// `read` or `write` token.
        access: Option<TokenIndex>,
        /// Opening delimiter token.
        opening: Option<TokenIndex>,
        /// Field key.
        key: NodeIndex,
        /// Closing delimiter token.
        closing: Option<TokenIndex>,
        /// `:` token.
        colon: Option<TokenIndex>,
        /// Type annotation.
        annotation: NodeIndex,
    },

    /// Table type indexer.
    TypeIndexer {
        /// `read` or `write` token.
        access: Option<TokenIndex>,
        /// Opening delimiter token.
        opening: TokenIndex,
        /// Field key.
        key: NodeIndex,
        /// Closing delimiter token.
        closing: Option<TokenIndex>,
        /// `:` token.
        colon: Option<TokenIndex>,
        /// Type annotation.
        annotation: NodeIndex,
    },

    /// Function type.
    TypeFunction {
        /// Attributes in source order.
        attributes: Option<NodeIndex>,
        /// Generic parameter list.
        generics: Option<NodeIndex>,
        /// Function parameters.
        parameters: NodeIndex,
        /// `->` token.
        arrow: Option<TokenIndex>,
        /// Return type syntax.
        returns: NodeIndex,
    },

    /// Parenthesized type.
    TypeGroup {
        /// Opening delimiter token.
        opening: TokenIndex,
        /// Type annotation.
        annotation: NodeIndex,
        /// Closing delimiter token.
        closing: Option<TokenIndex>,
    },

    /// Type pack.
    TypePack {
        /// Opening delimiter token.
        opening: Option<TokenIndex>,
        /// Types in source order.
        types: NodeList,
        /// Closing delimiter token.
        closing: Option<TokenIndex>,
    },

    /// Named generic type pack.
    GenericPack {
        /// Name node.
        name: NodeIndex,
        /// `...` token.
        ellipsis: Option<TokenIndex>,
    },

    /// Variadic type pack.
    VariadicType {
        /// `...` token.
        ellipsis: TokenIndex,
        /// Type annotation.
        annotation: NodeIndex,
    },

    /// Named function type parameter.
    TypeParameter {
        /// Name node.
        name: NodeIndex,
        /// `:` token.
        colon: TokenIndex,
        /// Type annotation.
        annotation: NodeIndex,
    },

    /// Type argument list.
    TypeArguments {
        /// Opening delimiter token.
        opening: TokenIndex,
        /// Type arguments in source order.
        arguments: NodeList,
        /// Closing delimiter token.
        closing: Option<TokenIndex>,
    },

    /// Union type.
    TypeUnion {
        /// Left operand.
        left: Option<NodeIndex>,
        /// Operator token.
        operator: TokenIndex,
        /// Right operand.
        right: NodeIndex,
    },

    /// Intersection type.
    TypeIntersection {
        /// Left operand.
        left: Option<NodeIndex>,
        /// Operator token.
        operator: TokenIndex,
        /// Right operand.
        right: NodeIndex,
    },

    /// Optional type.
    TypeOptional {
        /// Type annotation.
        annotation: NodeIndex,
        /// `?` token.
        question_mark: TokenIndex,
    },

    /// Type of an expression.
    TypeOf {
        /// Leading keyword token.
        keyword: TokenIndex,
        /// Opening delimiter token.
        opening: Option<TokenIndex>,
        /// Expression node.
        expression: NodeIndex,
        /// Closing delimiter token.
        closing: Option<TokenIndex>,
    },
}
