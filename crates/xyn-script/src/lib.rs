//! Lexer and parser for XynScript. Spans index UTF-8 bytes in the original source.

mod ast;
pub use ast::*;
mod parser;
pub use parser::{MAX_SOURCE_BYTES, ParseError, parse};
mod lexer;
mod lowering;
pub use lexer::*;
pub use lowering::{Bindings, LowerError, PluginBinding, lower};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Token<'a> {
    pub kind: TokenKind<'a>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind<'a> {
    Identifier(&'a str),
    Keyword(Keyword),
    Bool(bool),
    String(String),
    Comment(&'a str),
    Number(f64),
    UnitNumber(f64, Unit),
    Ratio {
        numerator: f64,
        denominator: f64,
    },
    /// Compact integer fraction. Its musical or arithmetic meaning is contextual.
    Duration {
        numerator: u32,
        denominator: u32,
    },
    Note {
        pitch: Pitch,
        octave: i16,
    },
    Key {
        pitch: Pitch,
        mode: KeyMode,
    },
    Punctuation(Punctuation),
    Newline,
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keyword {
    Let,
    For,
    In,
    If,
    Else,
    Fn,
    Return,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    Decibels,
    Hertz,
    Kilohertz,
    Milliseconds,
    Seconds,
    Semitones,
    Percent,
    Bars,
    Beats,
    Samples,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pitch {
    pub letter: char,
    pub accidental: Accidental,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Accidental {
    Natural,
    Sharp,
    Flat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyMode {
    Major,
    Minor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Punctuation {
    Dot,
    Comma,
    Colon,
    Semicolon,
    LeftParen,
    RightParen,
    LeftBracket,
    RightBracket,
    LeftBrace,
    RightBrace,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Assign,
    AddAssign,
    SubtractAssign,
    Equal,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    Bang,
    And,
    Or,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LexError {
    pub span: Span,
    pub message: &'static str,
}

impl std::fmt::Display for LexError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} at bytes {}–{}",
            self.message, self.span.start, self.span.end
        )
    }
}

impl std::error::Error for LexError {}
