use crate::{
    Accidental, KeyMode, Keyword, LexError, Pitch, Punctuation, Span, Token, TokenKind, Unit,
};

/// O(source bytes) time and space. Comments and newlines retain their own spans.
pub fn lex(source: &str) -> Result<Vec<Token<'_>>, LexError> {
    if source.len() > crate::MAX_SOURCE_BYTES {
        return Err(LexError {
            span: Span {
                start: 0,
                end: source.len(),
            },
            message: "script exceeds source limit",
        });
    }
    let mut lexer = Lexer { source, next: 0 };
    let mut tokens = Vec::new();
    while let Some(ch) = lexer.peek() {
        let start = lexer.next;
        let kind = match ch {
            '\n' | '\r' => {
                lexer.bump();
                if ch == '\r' {
                    lexer.eat('\n');
                }
                TokenKind::Newline
            }
            ch if ch.is_whitespace() => {
                lexer.bump();
                continue;
            }
            '#' => {
                lexer.bump();
                let content = lexer.next;
                lexer.take_while(|c| !matches!(c, '\r' | '\n'));
                TokenKind::Comment(&source[content..lexer.next])
            }
            '"' => lexer.string(start)?,
            '0'..='9' => lexer.number(start)?,
            '.' if starts_number(&lexer.source[start..]) => lexer.number(start)?,
            ch if ch == '_' || ch.is_alphabetic() => lexer.word(start)?,
            _ => lexer.punctuation(start)?,
        };
        if tokens.len() >= crate::parser::MAX_TOKENS - 1 {
            return Err(lexer.error(start, "script exceeds lexer token limit"));
        }
        tokens.push(Token {
            kind,
            span: Span {
                start,
                end: lexer.next,
            },
        });
    }
    tokens.push(Token {
        kind: TokenKind::End,
        span: Span {
            start: source.len(),
            end: source.len(),
        },
    });
    Ok(tokens)
}

struct Lexer<'a> {
    source: &'a str,
    next: usize,
}

impl<'a> Lexer<'a> {
    fn peek(&self) -> Option<char> {
        self.source[self.next..].chars().next()
    }

    fn after_char(&self) -> Option<char> {
        self.source[self.next..].chars().nth(1)
    }

    fn bump(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.next += ch.len_utf8();
        Some(ch)
    }

    fn eat(&mut self, c: char) -> bool {
        if self.peek() != Some(c) {
            return false;
        }
        self.bump();
        true
    }

    fn take_while(&mut self, predicate: impl Fn(char) -> bool) {
        while self.peek().is_some_and(&predicate) {
            self.bump();
        }
    }

    fn error(&self, start: usize, message: &'static str) -> LexError {
        LexError {
            span: Span {
                start,
                end: self.next,
            },
            message,
        }
    }

    fn string(&mut self, start: usize) -> Result<TokenKind<'a>, LexError> {
        self.bump();
        let mut value = String::new();
        loop {
            let position = self.next;
            match self.bump() {
                Some('"') => return Ok(TokenKind::String(value)),
                Some('\\') => {
                    value.push(match self.bump() {
                        Some('"') => '"',
                        Some('\\') => '\\',
                        Some('n') => '\n',
                        Some('r') => '\r',
                        Some('t') => '\t',
                        Some(_) => return Err(self.error(position, "unknown string escape")),
                        None => return Err(self.error(position, "unfinished string escape")),
                    });
                }
                Some('\n' | '\r') | None => return Err(self.error(start, "unterminated string")),
                Some(ch) => value.push(ch),
            }
        }
    }

    fn decimal(&mut self, start: usize) -> Result<f64, LexError> {
        let number_start = self.next;
        self.take_while(|c| c.is_ascii_digit());
        if self.peek() == Some('.') && self.after_char().is_some_and(|c| c.is_ascii_digit()) {
            self.bump();
            self.take_while(|c| c.is_ascii_digit());
        }
        if self.eat('e') || self.eat('E') {
            if !self.eat('+') {
                self.eat('-');
            }
            let digits = self.next;
            self.take_while(|c| c.is_ascii_digit());
            if self.next == digits {
                return Err(self.error(start, "expected exponent digits"));
            }
        }
        self.source[number_start..self.next]
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite())
            .ok_or_else(|| self.error(start, "expected a finite number"))
    }

    fn number(&mut self, start: usize) -> Result<TokenKind<'a>, LexError> {
        let value = self.decimal(start)?;
        let number_end = self.next;
        if match self.peek() {
            Some(':') => starts_number(&self.source[self.next + 1..]),
            Some('/') => self.after_char().is_some_and(|c| c.is_ascii_digit()),
            _ => false,
        } {
            let delimiter = self.bump();
            let right_start = self.next;
            let right = self.decimal(start)?;
            if self.peek().is_some_and(is_word) || self.peek() == Some('%') {
                self.take_while(is_word);
                self.eat('%');
                return Err(self.error(start, "unexpected suffix on fraction or ratio"));
            }
            if delimiter == Some(':') {
                if value <= 0.0
                    || right <= 0.0
                    || !(value / right).is_finite()
                    || value / right == 0.0
                {
                    return Err(self.error(start, "expected a positive finite ratio"));
                }
                return Ok(TokenKind::Ratio {
                    numerator: value,
                    denominator: right,
                });
            }
            let numerator = self.source[start..number_end].parse::<u32>();
            let denominator = self.source[right_start..self.next].parse::<u32>();
            return match (numerator, denominator) {
                (Ok(numerator), Ok(denominator @ 1..)) => Ok(TokenKind::Duration {
                    numerator,
                    denominator,
                }),
                _ => Err(self.error(
                    start,
                    "compact fractions require integer terms and a positive denominator",
                )),
            };
        }
        if self.eat('%') {
            return Ok(TokenKind::UnitNumber(value, Unit::Percent));
        }
        self.take_while(is_word);
        if self.next == number_end {
            return Ok(TokenKind::Number(value));
        }
        let unit = match self.source[number_end..self.next]
            .to_ascii_lowercase()
            .as_str()
        {
            "db" => Unit::Decibels,
            "hz" => Unit::Hertz,
            "khz" => Unit::Kilohertz,
            "ms" => Unit::Milliseconds,
            "s" => Unit::Seconds,
            "st" => Unit::Semitones,
            "bars" => Unit::Bars,
            "beats" => Unit::Beats,
            "samples" => Unit::Samples,
            _ => return Err(self.error(number_end, "unknown unit suffix")),
        };
        Ok(TokenKind::UnitNumber(value, unit))
    }

    fn word(&mut self, start: usize) -> Result<TokenKind<'a>, LexError> {
        let first = self.bump().expect("word has a first character");
        if matches!(first, 'A'..='G') {
            let accidental = if self.eat('#') {
                Accidental::Sharp
            } else if self.eat('b') {
                Accidental::Flat
            } else {
                Accidental::Natural
            };
            let tail = self.next;
            if self.peek() == Some('-') && self.after_char().is_some_and(|c| c.is_ascii_digit()) {
                self.bump();
            }
            self.take_while(is_word);
            let pitch = Pitch {
                letter: first,
                accidental,
            };
            let ending = &self.source[tail..self.next];
            if let Some(mode) = match ending {
                "major" => Some(KeyMode::Major),
                "minor" => Some(KeyMode::Minor),
                _ => None,
            } {
                return Ok(TokenKind::Key { pitch, mode });
            }
            let digits = ending.strip_prefix('-').unwrap_or(ending);
            let decimal_subtraction = ending.starts_with('-')
                && self.peek() == Some('.')
                && starts_number(&self.source[self.next..]);
            if !decimal_subtraction
                && !digits.is_empty()
                && digits.bytes().all(|b| b.is_ascii_digit())
            {
                let octave = ending
                    .parse::<i16>()
                    .map_err(|_| self.error(start, "note octave out of range"))?;
                return Ok(TokenKind::Note { pitch, octave });
            }
            if accidental == Accidental::Sharp {
                return Err(self.error(start, "expected a note octave or key mode after sharp"));
            }
            // An unsuccessful note lookahead must not swallow a subtraction.
            if ending.starts_with('-') {
                self.next = tail;
            }
        } else {
            self.take_while(is_word);
        }
        let word = &self.source[start..self.next];
        let kind = match word {
            "let" => TokenKind::Keyword(Keyword::Let),
            "for" => TokenKind::Keyword(Keyword::For),
            "in" => TokenKind::Keyword(Keyword::In),
            "if" => TokenKind::Keyword(Keyword::If),
            "else" => TokenKind::Keyword(Keyword::Else),
            "fn" | "function" => TokenKind::Keyword(Keyword::Fn),
            "return" => TokenKind::Keyword(Keyword::Return),
            "true" => TokenKind::Bool(true),
            "false" => TokenKind::Bool(false),
            word if ["nan", "inf", "infinity"]
                .iter()
                .any(|name| word.eq_ignore_ascii_case(name)) =>
            {
                return Err(self.error(start, "non-finite numeric literal"));
            }
            word => TokenKind::Identifier(word),
        };
        Ok(kind)
    }

    fn punctuation(&mut self, start: usize) -> Result<TokenKind<'a>, LexError> {
        use Punctuation::*;
        let token = match self.bump() {
            Some('.') => Dot,
            Some(',') => Comma,
            Some(':') => Colon,
            Some(';') => Semicolon,
            Some('(') => LeftParen,
            Some(')') => RightParen,
            Some('[') => LeftBracket,
            Some(']') => RightBracket,
            Some('{') => LeftBrace,
            Some('}') => RightBrace,
            Some('+') if self.eat('=') => AddAssign,
            Some('+') => Plus,
            Some('-') if self.eat('=') => SubtractAssign,
            Some('-') => Minus,
            Some('*') => Star,
            Some('/') => Slash,
            Some('%') => Percent,
            Some('=') if self.eat('=') => Equal,
            Some('=') => Assign,
            Some('!') if self.eat('=') => NotEqual,
            Some('!') => Bang,
            Some('<') if self.eat('=') => LessEqual,
            Some('<') => Less,
            Some('>') if self.eat('=') => GreaterEqual,
            Some('>') => Greater,
            Some('&') if self.eat('&') => And,
            Some('|') if self.eat('|') => Or,
            _ => return Err(self.error(start, "unexpected character")),
        };
        Ok(TokenKind::Punctuation(token))
    }
}

fn is_word(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}

fn starts_number(source: &str) -> bool {
    matches!(
        source.as_bytes(),
        [b'0'..=b'9', ..] | [b'.', b'0'..=b'9', ..]
    )
}
