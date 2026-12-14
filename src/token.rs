use std::str::{self, Utf8Error};

/// Reserved Luau keywords.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum Keyword {
    /// `and`.
    And,

    /// `break`.
    Break,

    /// `do`.
    Do,

    /// `else`.
    Else,

    /// `elseif`.
    ElseIf,

    /// `end`.
    End,

    /// `false`.
    False,

    /// `for`.
    For,

    /// `function`.
    Function,

    /// `if`.
    If,

    /// `in`.
    In,

    /// `local`.
    Local,

    /// `nil`.
    Nil,

    /// `not`.
    Not,

    /// `or`.
    Or,

    /// `repeat`.
    Repeat,

    /// `return`.
    Return,

    /// `then`.
    Then,

    /// `true`.
    True,

    /// `until`.
    Until,

    /// `while`.
    While,
}

impl Keyword {
    /// Returns the keyword's Luau spelling.
    #[must_use]
    pub fn bytes(self) -> &'static [u8] {
        match self {
            Self::And => b"and",
            Self::Break => b"break",
            Self::Do => b"do",
            Self::Else => b"else",
            Self::ElseIf => b"elseif",
            Self::End => b"end",
            Self::False => b"false",
            Self::For => b"for",
            Self::Function => b"function",
            Self::If => b"if",
            Self::In => b"in",
            Self::Local => b"local",
            Self::Nil => b"nil",
            Self::Not => b"not",
            Self::Or => b"or",
            Self::Repeat => b"repeat",
            Self::Return => b"return",
            Self::Then => b"then",
            Self::True => b"true",
            Self::Until => b"until",
            Self::While => b"while",
        }
    }

    /// Returns the keyword spelled by `bytes`, if any.
    #[must_use]
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        Some(match bytes {
            b"and" => Self::And,
            b"break" => Self::Break,
            b"do" => Self::Do,
            b"else" => Self::Else,
            b"elseif" => Self::ElseIf,
            b"end" => Self::End,
            b"false" => Self::False,
            b"for" => Self::For,
            b"function" => Self::Function,
            b"if" => Self::If,
            b"in" => Self::In,
            b"local" => Self::Local,
            b"nil" => Self::Nil,
            b"not" => Self::Not,
            b"or" => Self::Or,
            b"repeat" => Self::Repeat,
            b"return" => Self::Return,
            b"then" => Self::Then,
            b"true" => Self::True,
            b"until" => Self::Until,
            b"while" => Self::While,
            _ => return None,
        })
    }
}

/// Luau punctuation and operators.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum Symbol {
    /// `(`.
    LeftParenthesis,

    /// `)`.
    RightParenthesis,

    /// `{`.
    LeftBrace,

    /// `}`.
    RightBrace,

    /// `[`.
    LeftBracket,

    /// `]`.
    RightBracket,

    /// `,`.
    Comma,

    /// `;`.
    Semicolon,

    /// `:`.
    Colon,

    /// `::`.
    DoubleColon,

    /// `.`.
    Dot,

    /// `+`.
    Add,

    /// `-`.
    Subtract,

    /// `*`.
    Multiply,

    /// `/`.
    Divide,

    /// `//`.
    FloorDivide,

    /// `%`.
    Modulo,

    /// `^`.
    Power,

    /// `#`.
    Length,

    /// `..`.
    Concatenate,

    /// `...`.
    Ellipsis,

    /// `=`.
    Assignment,

    /// `==`.
    Equal,

    /// `~=`.
    NotEqual,

    /// `<`.
    LessThan,

    /// `<=`.
    LessThanOrEqual,

    /// `>`.
    GreaterThan,

    /// `>=`.
    GreaterThanOrEqual,

    /// `+=`.
    AddAssignment,

    /// `-=`.
    SubtractAssignment,

    /// `*=`.
    MultiplyAssignment,

    /// `/=`.
    DivideAssignment,

    /// `//=`.
    FloorDivideAssignment,

    /// `%=`.
    ModuloAssignment,

    /// `^=`.
    PowerAssignment,

    /// `..=`.
    ConcatenateAssignment,

    /// `->`.
    Arrow,

    /// `?`.
    QuestionMark,

    /// `&`.
    Ampersand,

    /// `|`.
    Pipe,

    /// `@`.
    AtSign,

    /// `@[`.
    AttributeOpen,

    /// `~`.
    Tilde,
}

impl Symbol {
    /// Returns the symbol's Luau spelling.
    #[must_use]
    pub fn bytes(self) -> &'static [u8] {
        match self {
            Self::LeftParenthesis => b"(",
            Self::RightParenthesis => b")",
            Self::LeftBrace => b"{",
            Self::RightBrace => b"}",
            Self::LeftBracket => b"[",
            Self::RightBracket => b"]",
            Self::Comma => b",",
            Self::Semicolon => b";",
            Self::Colon => b":",
            Self::DoubleColon => b"::",
            Self::Dot => b".",
            Self::Add => b"+",
            Self::Subtract => b"-",
            Self::Multiply => b"*",
            Self::Divide => b"/",
            Self::FloorDivide => b"//",
            Self::Modulo => b"%",
            Self::Power => b"^",
            Self::Length => b"#",
            Self::Concatenate => b"..",
            Self::Ellipsis => b"...",
            Self::Assignment => b"=",
            Self::Equal => b"==",
            Self::NotEqual => b"~=",
            Self::LessThan => b"<",
            Self::LessThanOrEqual => b"<=",
            Self::GreaterThan => b">",
            Self::GreaterThanOrEqual => b">=",
            Self::AddAssignment => b"+=",
            Self::SubtractAssignment => b"-=",
            Self::MultiplyAssignment => b"*=",
            Self::DivideAssignment => b"/=",
            Self::FloorDivideAssignment => b"//=",
            Self::ModuloAssignment => b"%=",
            Self::PowerAssignment => b"^=",
            Self::ConcatenateAssignment => b"..=",
            Self::Arrow => b"->",
            Self::QuestionMark => b"?",
            Self::Ampersand => b"&",
            Self::Pipe => b"|",
            Self::AtSign => b"@",
            Self::AttributeOpen => b"@[",
            Self::Tilde => b"~",
        }
    }
}

/// Lexical token categories.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum TokenKind {
    /// End of input.
    EndOfFile,

    /// Whitespace bytes.
    Whitespace,

    /// Line comment.
    Comment,

    /// Long bracket comment.
    BlockComment,

    /// Identifier or contextual keyword.
    Name,

    /// Numeric literal.
    Number,

    /// Long bracket string.
    RawString,

    /// Single- or double-quoted string.
    QuotedString,

    /// Interpolation text before the first expression.
    InterpolatedStringStart,

    /// Interpolation text between expressions.
    InterpolatedStringMiddle,

    /// Interpolation text after the last expression.
    InterpolatedStringEnd,

    /// Backtick string without expressions.
    InterpolatedStringSimple,

    /// Attribute name, including `@`.
    Attribute,

    /// Reserved keyword.
    Keyword(Keyword),

    /// Punctuation or operator.
    Symbol(Symbol),

    /// Unterminated or malformed string.
    MalformedString,

    /// Unterminated long comment.
    MalformedComment,

    /// Non-ASCII input outside a string or comment.
    InvalidUnicode {
        /// Decoded code point, or zero if decoding fails.
        codepoint: u32,
    },

    /// Doubled opening brace in interpolation text.
    InvalidInterpolationDoubleBrace,

    /// Unexpected byte.
    InvalidCharacter {
        /// Unexpected source byte.
        byte: u8,
    },
}

/// Half-open byte range in the source.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct Span {
    /// Inclusive byte offset.
    pub start: usize,

    /// Exclusive byte offset.
    pub end: usize,
}

impl Span {
    /// Whether the range contains no bytes.
    #[must_use]
    pub fn is_empty(self) -> bool {
        self.start == self.end
    }

    /// Returns the source bytes in this range.
    #[must_use]
    pub fn bytes(self, source: &[u8]) -> &[u8] {
        &source[self.start..self.end]
    }
}

/// Token category and source range.
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub struct Token {
    /// Lexical category.
    pub kind: TokenKind,

    /// Source byte range.
    pub span: Span,
}

impl Token {
    /// Returns the token’s source bytes.
    #[must_use]
    pub fn bytes(self, source: &[u8]) -> &[u8] {
        self.span.bytes(source)
    }

    /// Decodes the token’s source bytes as UTF-8.
    ///
    /// # Errors
    /// Returns an error if the token is not valid UTF-8.
    pub fn utf8(self, source: &[u8]) -> Result<&str, Utf8Error> {
        str::from_utf8(self.bytes(source))
    }

    /// Returns the range used when reporting a lexical error.
    #[must_use]
    pub fn diagnostic_span(self) -> Span {
        if self.kind == TokenKind::InvalidInterpolationDoubleBrace {
            Span {
                start: self.span.start,
                end: self.span.end - 2,
            }
        } else {
            self.span
        }
    }
}
