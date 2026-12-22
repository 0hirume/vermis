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
