use xyn_script::{Accidental, KeyMode, Keyword, Pitch, Punctuation, Span, TokenKind, Unit, lex};

#[test]
fn golden_musical_literals_and_keyword_spans() {
    use TokenKind::*;
    let tokens =
        lex("let 音 = -24db\r\n# kick\n5:1 1/16 F#2 Abminor Cmajor Bb-1 true false").unwrap();
    assert_eq!(
        tokens
            .into_iter()
            .map(|token| (token.kind, token.span.start, token.span.end))
            .collect::<Vec<_>>(),
        [
            (Keyword(xyn_script::Keyword::Let), 0, 3),
            (Identifier("音"), 4, 7),
            (Punctuation(xyn_script::Punctuation::Assign), 8, 9),
            (Punctuation(xyn_script::Punctuation::Minus), 10, 11),
            (UnitNumber(24.0, Unit::Decibels), 11, 15),
            (Newline, 15, 17),
            (Comment(" kick"), 17, 23),
            (Newline, 23, 24),
            (
                Ratio {
                    numerator: 5.0,
                    denominator: 1.0
                },
                24,
                27
            ),
            (
                Duration {
                    numerator: 1,
                    denominator: 16
                },
                28,
                32
            ),
            (
                Note {
                    pitch: Pitch {
                        letter: 'F',
                        accidental: Accidental::Sharp
                    },
                    octave: 2
                },
                33,
                36
            ),
            (
                Key {
                    pitch: Pitch {
                        letter: 'A',
                        accidental: Accidental::Flat
                    },
                    mode: KeyMode::Minor
                },
                37,
                44
            ),
            (
                Key {
                    pitch: Pitch {
                        letter: 'C',
                        accidental: Accidental::Natural
                    },
                    mode: KeyMode::Major
                },
                45,
                51
            ),
            (
                Note {
                    pitch: Pitch {
                        letter: 'B',
                        accidental: Accidental::Flat
                    },
                    octave: -1
                },
                52,
                56
            ),
            (Bool(true), 57, 61),
            (Bool(false), 62, 67),
            (End, 67, 67),
        ]
    );
}

#[test]
fn golden_unit_spellings_strings_and_punctuation() {
    let kinds = |source| {
        lex(source)
            .unwrap()
            .into_iter()
            .map(|token| token.kind)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        kinds("1db 2Hz 3kHz 4ms .5s 6st 7% 8bars 9beats 10samples 1e2"),
        [
            TokenKind::UnitNumber(1.0, Unit::Decibels),
            TokenKind::UnitNumber(2.0, Unit::Hertz),
            TokenKind::UnitNumber(3.0, Unit::Kilohertz),
            TokenKind::UnitNumber(4.0, Unit::Milliseconds),
            TokenKind::UnitNumber(0.5, Unit::Seconds),
            TokenKind::UnitNumber(6.0, Unit::Semitones),
            TokenKind::UnitNumber(7.0, Unit::Percent),
            TokenKind::UnitNumber(8.0, Unit::Bars),
            TokenKind::UnitNumber(9.0, Unit::Beats),
            TokenKind::UnitNumber(10.0, Unit::Samples),
            TokenKind::Number(100.0),
            TokenKind::End,
        ]
    );
    assert_eq!(
        kinds(r#""音\n\t\r\"\\""#),
        [TokenKind::String("音\n\t\r\"\\".into()), TokenKind::End]
    );
    use Punctuation::*;
    let symbols = [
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
    ];
    let expected = symbols
        .into_iter()
        .map(TokenKind::Punctuation)
        .chain([TokenKind::End])
        .collect::<Vec<_>>();
    assert_eq!(
        kinds(". , : ; ( ) [ ] { } + - * / % = += -= == != < <= > >= ! && ||"),
        expected
    );
    let keywords = [
        Keyword::For,
        Keyword::In,
        Keyword::If,
        Keyword::Else,
        Keyword::Fn,
        Keyword::Return,
    ];
    let expected = keywords
        .into_iter()
        .map(TokenKind::Keyword)
        .chain([TokenKind::End])
        .collect::<Vec<_>>();
    assert_eq!(kinds("for in if else fn return"), expected);
    assert_eq!(
        kinds("1 / 16"),
        [
            TokenKind::Number(1.0),
            TokenKind::Punctuation(Slash),
            TokenKind::Number(16.0),
            TokenKind::End
        ]
    );
}

#[test]
fn malformed_literals_report_precise_utf8_byte_spans() {
    for (source, start, end, message) in [
        ("音 NaN", 4, 7, "non-finite"),
        ("Inf", 0, 3, "non-finite"),
        ("1e999", 0, 5, "finite"),
        ("2e+", 0, 3, "exponent"),
        ("24watts", 2, 7, "unit suffix"),
        ("5:0", 0, 3, "positive finite ratio"),
        ("1/0", 0, 3, "positive denominator"),
        ("1/2.5", 0, 5, "integer terms"),
        ("F#nope", 0, 6, "octave or key mode"),
        ("\"音\\q\"", 4, 6, "unknown string escape"),
        ("\"oops", 0, 5, "unterminated string"),
        ("@", 0, 1, "unexpected character"),
    ] {
        let error = lex(source).unwrap_err();
        assert_eq!(error.span, Span { start, end }, "{source:?}");
        assert!(error.message.contains(message), "{error}");
    }
}

#[test]
fn ratio_can_start_denominator_with_decimal_point() {
    let tokens = lex("5:.5").unwrap();
    assert_eq!(
        tokens[0].kind,
        TokenKind::Ratio {
            numerator: 5.0,
            denominator: 0.5
        }
    );
    assert_eq!(tokens[0].span, Span { start: 0, end: 4 });
}

#[test]
fn negative_note_octave_does_not_consume_decimal_subtraction() {
    let tokens = lex("A-1.5 Bb-1.foo").unwrap();
    assert_eq!(tokens[0].kind, TokenKind::Identifier("A"));
    assert_eq!(tokens[1].kind, TokenKind::Punctuation(Punctuation::Minus));
    assert_eq!(tokens[2].kind, TokenKind::Number(1.5));
    assert!(matches!(tokens[3].kind, TokenKind::Note { octave: -1, .. }));
    assert_eq!(tokens[4].kind, TokenKind::Punctuation(Punctuation::Dot));
}
