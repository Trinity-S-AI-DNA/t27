#[allow(unused_imports)] // this submodule names nothing from its siblings
use super::*;

// ============================================================================
// Lexer (minimal implementation)
// ============================================================================

#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    /// `?` -- the optional-type marker (`?u64`) and Rust's error-propagation
    /// postfix. The lexer DISCARDED it as an unrecognised character, so `?u64`
    /// reached the backend as `u64`: an optional silently became a
    /// non-optional. 287 occurrences across the corpus, and
    /// `t27_array_type_to_zig` has handled a leading `?` since W561 -- the
    /// character never got there (W581).
    Question,
    /// A string literal that reached end-of-input without a closing quote.
    /// Distinct from `String` so the parser can reject it instead of treating
    /// the rest of the file as its contents (W577).
    UnterminatedString,
    // Keywords
    KwPub,
    KwConst,
    KwFn,
    KwEnum,
    KwStruct,
    KwTest,
    KwInvariant,
    KwBench,
    KwModule,
    KwIf,
    KwElse,
    KwFor,
    KwWhile,
    KwSwitch,
    KwReturn,
    KwVar,
    KwUsing,
    KwVoid,
    KwTrue,
    KwFalse,
    KwUse,
    KwOr,
    KwAnd,
    KwTry,
    KwBreak,
    KwContinue,
    KwIn,
    KwPragma,

    // Literals
    Ident,
    Number,
    String,
    CharLiteral,

    // Operators
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Amp,
    Pipe,
    Caret,
    Tilde,
    Lt,
    Gt,
    Lte,
    Gte,
    Eq,
    Neq,

    // Delimiters
    Colon,
    Comma,
    Equals,
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Dot,
    Bang,

    // Multi-char
    Arrow,
    FatArrow,
    Power,
    DotDot,
    PlusPlus,
    ShiftLeft,
    ShiftRight,
    PlusEquals,
    // Only += existed. -=, *=, |=, &=, ^= lexed as two tokens and the parser died
    // on the bare '='. Among the 348 specs that do not generate, 6 use -=, 4 use *=
    // and 1 uses |= -- including specs/base/types.t27 at pack_trit line 172.
    MinusEquals,
    StarEquals,
    PipeEquals,
    AmpEquals,
    CaretEquals,
    SlashEquals,
    PercentEquals,
    PlusPercent,
    MinusPercent,
    StarPercent,

    // Special
    Semicolon,
    Eof,
}

impl Copy for TokenKind {}

#[derive(Debug, Clone)]
pub struct Token {
    pub kind: TokenKind,
    pub lexeme: String,
    pub line: usize,
    pub col: usize,
}

#[derive(Debug, Clone)]
pub struct Lexer {
    /// Shared, never mutated after construction. This was a `Vec<u8>`, so every
    /// `Parser::save_state` -- which clones the lexer -- copied the ENTIRE
    /// source. Checkpoints were rare enough for that not to show until W568
    /// added one per bracketed expression, at which point parsing the corpus's
    /// 23-million-line benchmark specs went quadratic and timed out. Sharing
    /// the buffer makes a checkpoint a refcount bump.
    pub(crate) source: std::rc::Rc<[u8]>,
    pub(crate) pos: usize,
    pub(crate) line: usize,
    pub(crate) col: usize,
    /// Characters the lexer did not recognise and DISCARDED, with the line each
    /// was on. Recording them changes nothing about lexing; it makes the silent
    /// drop measurable, which W581 needs before deciding whether the right
    /// change is to reject them or to lex them.
    pub dropped: Vec<(char, usize)>,
}

impl Lexer {
    pub fn new(source: &str) -> Self {
        Self {
            source: source.as_bytes().into(),
            pos: 0,
            line: 1,
            col: 1,
            dropped: Vec::new(),
        }
    }

    pub(crate) fn peek(&self) -> u8 {
        if self.pos < self.source.len() {
            self.source[self.pos]
        } else {
            0
        }
    }

    pub(crate) fn peek_offset(&self, offset: usize) -> u8 {
        let new_pos = self.pos + offset;
        if new_pos < self.source.len() {
            self.source[new_pos]
        } else {
            0
        }
    }

    pub(crate) fn advance(&mut self) {
        let ch = self.peek();
        if ch == b'\n' {
            self.line += 1;
            self.col = 1;
        } else {
            self.col += 1;
        }
        self.pos += 1;
    }

    pub(crate) fn skip_whitespace_and_comments(&mut self) {
        loop {
            // Skip whitespace
            while self.pos < self.source.len() {
                let ch = self.peek();
                if ch != b' ' && ch != b'\t' && ch != b'\n' && ch != b'\r' {
                    break;
                }
                self.advance();
            }

            // [BUG 2 FIX] Skip // line comments
            if self.pos + 1 < self.source.len()
                && self.source[self.pos] == b'/'
                && self.source[self.pos + 1] == b'/'
            {
                while self.pos < self.source.len() && self.peek() != b'\n' {
                    self.advance();
                }
                continue; // loop back to skip more whitespace/comments
            }

            // W661: `#` starts a line comment.
            //
            // Specs annotate struct fields with their source-language defaults:
            //
            //     category : ?CommandCategory  # default: null,
            //     search   : ?[]const U8       # default: null,
            //     verbose  : Bool              # default: false,
            //
            // `#` was not a comment, so the field parser read `# default: null,`
            // as a FIELD, and every struct with these annotations grew a phantom
            // `default` member -- one per annotated field, all with the same
            // name. The symptom is three identical declarations in the emitted
            // Verilog and `'helpoptions_default' has already been declared`,
            // which reads as a missing dedup in the emitter. It is not: the
            // emitter is faithfully lowering fields that should never have been
            // parsed.
            //
            // `#` is not a pragma marker here -- `pragma` is a keyword
            // (TokenKind::KwPragma) -- and it carries no other meaning in the
            // language. Measured over the spec tree: 42 occurrences in struct
            // field positions across 8 specs, plus a file with a `.t27`
            // extension whose contents are Markdown headings. Both become
            // comments, which is what they always were in intent.
            //
            // This runs AFTER string and char literals are lexed, so a `#`
            // inside `"# nextpnr-compatible XDC"` or `'#'` is untouched.
            if self.pos < self.source.len() && self.source[self.pos] == b'#' {
                while self.pos < self.source.len() && self.peek() != b'\n' {
                    self.advance();
                }
                continue;
            }

            // Skip /* ... */ block comments
            if self.pos + 1 < self.source.len()
                && self.source[self.pos] == b'/'
                && self.source[self.pos + 1] == b'*'
            {
                self.advance(); // consume /
                self.advance(); // consume *
                let mut depth = 1;
                while depth > 0 && self.pos < self.source.len() {
                    if self.pos + 1 < self.source.len()
                        && self.source[self.pos] == b'*'
                        && self.source[self.pos + 1] == b'/'
                    {
                        self.advance();
                        self.advance();
                        depth -= 1;
                    } else if self.pos + 1 < self.source.len()
                        && self.source[self.pos] == b'/'
                        && self.source[self.pos + 1] == b'*'
                    {
                        self.advance();
                        self.advance();
                        depth += 1;
                    } else {
                        self.advance();
                    }
                }
                continue;
            }

            // Skip ; line comments (old t27 comment style: ; at column 1 followed by space)
            if self.pos < self.source.len() && self.peek() == b';' && self.col == 1 {
                let next = self.peek_offset(1);
                if next == b' ' || next == b'\t' {
                    while self.pos < self.source.len() && self.peek() != b'\n' {
                        self.advance();
                    }
                    continue;
                }
            }

            break;
        }
    }

    pub(crate) fn check_keyword(&self, ident: &str) -> TokenKind {
        match ident {
            "pub" => TokenKind::KwPub,
            "const" => TokenKind::KwConst,
            // #1401: `let` is an accepted synonym for `const` (immutable local
            // binding). Downstream specs (e.g. tri-net) write `let x = ...;`
            // in function bodies; without this alias the lexer emitted a bare
            // Ident, `parse_body_stmt` fell through to expression parsing, and
            // the entire binding was dropped from generated Rust/C/Zig
            // (undeclared-identifier E0425, 2609 sites / 93% of Rust errors).
            // `const` semantics (extra_mutable=false) match the `let` the Rust
            // emitter already produces; `let mut` has no spec-level source form
            // yet (use `var` for a mutable local), so this maps to immutable.
            "let" => TokenKind::KwConst,
            "fn" => TokenKind::KwFn,
            "enum" => TokenKind::KwEnum,
            "struct" => TokenKind::KwStruct,
            "test" => TokenKind::KwTest,
            "invariant" => TokenKind::KwInvariant,
            "bench" => TokenKind::KwBench,
            "module" => TokenKind::KwModule,
            "if" => TokenKind::KwIf,
            "else" => TokenKind::KwElse,
            "for" => TokenKind::KwFor,
            "while" => TokenKind::KwWhile,
            "or" => TokenKind::KwOr,
            "and" => TokenKind::KwAnd,
            "try" => TokenKind::KwTry,
            "switch" => TokenKind::KwSwitch,
            "return" => TokenKind::KwReturn,
            "var" => TokenKind::KwVar,
            "using" => TokenKind::KwUsing,
            "use" => TokenKind::KwUse,
            "pragma" => TokenKind::KwPragma,
            "void" => TokenKind::KwVoid,
            "true" => TokenKind::KwTrue,
            "false" => TokenKind::KwFalse,
            "break" => TokenKind::KwBreak,
            "continue" => TokenKind::KwContinue,
            "in" => TokenKind::KwIn,
            _ => TokenKind::Ident,
        }
    }

    /// The source this lexer is reading. Shared, so this is a refcount bump.
    pub(crate) fn source_bytes(&self) -> std::rc::Rc<[u8]> {
        std::rc::Rc::clone(&self.source)
    }

    pub fn next_token(&mut self) -> Token {
        // [BUG 2 + BUG 9 FIX] Combined whitespace and comment skipping
        self.skip_whitespace_and_comments();

        if self.pos >= self.source.len() {
            return Token {
                kind: TokenKind::Eof,
                lexeme: String::new(),
                line: self.line,
                col: self.col,
            };
        }

        let ch = self.peek();
        let start_line = self.line;
        let start_col = self.col;

        // [BUG 9 FIX] Semicolons are ALWAYS statement terminators — no comment logic
        if ch == b';' {
            self.advance();
            return Token {
                kind: TokenKind::Semicolon,
                lexeme: String::from(";"),
                line: start_line,
                col: start_col,
            };
        }

        // [BUG 3 FIX] String literal "..."
        if ch == b'"' {
            self.advance(); // consume opening "
            let mut s = String::new();
            while self.pos < self.source.len() && self.peek() != b'"' {
                if self.peek() == b'\\' {
                    self.advance(); // skip backslash
                    if self.pos < self.source.len() {
                        let escaped = self.peek();
                        match escaped {
                            b'n' => s.push('\n'),
                            b't' => s.push('\t'),
                            b'\\' => s.push('\\'),
                            b'"' => s.push('"'),
                            _ => {
                                s.push('\\');
                                s.push(escaped as char);
                            }
                        }
                        self.advance();
                    }
                } else {
                    s.push(self.peek() as char);
                    self.advance();
                }
            }
            if self.pos < self.source.len() {
                self.advance(); // consume closing "
            } else {
                // W577: no closing quote. The lexer used to return a String
                // token holding the REST OF THE FILE, so the parser saw one
                // giant literal, reached Eof and reported success -- a
                // truncation the completeness check cannot even see, because
                // the input really was consumed. Mark it so the parser can
                // refuse.
                return Token {
                    kind: TokenKind::UnterminatedString,
                    lexeme: s,
                    line: start_line,
                    col: start_col,
                };
            }
            return Token {
                kind: TokenKind::String,
                lexeme: s,
                line: start_line,
                col: start_col,
            };
        }

        // Single-quoted literal: a character 'c' / '\n', OR a string 'abc'.
        //
        // W604: this used to consume EXACTLY ONE character after the opening
        // quote and then look for a closing one. Given `'{"model": "x"}'` it
        // produced CharLiteral("{") and left the rest -- including the closing
        // brace -- as loose tokens, which ended the enclosing module. That cost
        // 77% of `specs/igla/coder/weights.t27` (1,622 of 2,109 lines) and the
        // corpus contains **120 multi-character single-quoted literals** in 10
        // specs, 85 of them in `dataset.t27` alone. Same class as W575's `1e6`:
        // a mis-lexed VALUE, no error, no diagnostic.
        //
        // Both forms are real -- 69 genuine char literals across 19 specs -- so
        // the fix is to scan to the closing quote and decide by CONTENT, not to
        // pick one meaning. An unterminated quote is an ERROR rather than
        // silent garbage, which is W577's rule applied one layer down.
        if ch == b'\'' {
            self.advance(); // consume opening '
            let mut val = String::new();
            let mut closed = false;
            while self.pos < self.source.len() {
                let c = self.peek();
                if c == b'\n' {
                    break; // a quote never spans a line; report it unterminated
                }
                if c == b'\\' {
                    val.push('\\');
                    self.advance();
                    if self.pos < self.source.len() {
                        val.push(self.peek() as char);
                        self.advance();
                    }
                    continue;
                }
                if c == b'\'' {
                    self.advance();
                    closed = true;
                    break;
                }
                val.push(c as char);
                self.advance();
            }
            let kind = if !closed {
                TokenKind::UnterminatedString
            } else if val.chars().count() == 1 || (val.starts_with('\\') && val.chars().count() == 2)
            {
                TokenKind::CharLiteral
            } else {
                TokenKind::String
            };
            return Token {
                kind,
                lexeme: val,
                line: start_line,
                col: start_col,
            };
        }

        // Multi-char operators
        if self.pos + 1 < self.source.len() {
            let two = [self.source[self.pos], self.source[self.pos + 1]];

            if two == [b'-', b'>'] {
                self.advance();
                self.advance();
                return Token {
                    kind: TokenKind::Arrow,
                    lexeme: String::from("->"),
                    line: start_line,
                    col: start_col,
                };
            }

            if two == [b'=', b'>'] {
                self.advance();
                self.advance();
                return Token {
                    kind: TokenKind::FatArrow,
                    lexeme: String::from("=>"),
                    line: start_line,
                    col: start_col,
                };
            }

            if two == [b'*', b'*'] {
                self.advance();
                self.advance();
                return Token {
                    kind: TokenKind::Power,
                    lexeme: String::from("**"),
                    line: start_line,
                    col: start_col,
                };
            }

            if two == [b'<', b'='] {
                self.advance();
                self.advance();
                return Token {
                    kind: TokenKind::Lte,
                    lexeme: String::from("<="),
                    line: start_line,
                    col: start_col,
                };
            }

            if two == [b'>', b'='] {
                self.advance();
                self.advance();
                return Token {
                    kind: TokenKind::Gte,
                    lexeme: String::from(">="),
                    line: start_line,
                    col: start_col,
                };
            }

            if two == [b'=', b'='] {
                self.advance();
                self.advance();
                return Token {
                    kind: TokenKind::Eq,
                    lexeme: String::from("=="),
                    line: start_line,
                    col: start_col,
                };
            }

            if two == [b'!', b'='] {
                self.advance();
                self.advance();
                return Token {
                    kind: TokenKind::Neq,
                    lexeme: String::from("!="),
                    line: start_line,
                    col: start_col,
                };
            }

            if two == [b'<', b'<'] {
                self.advance();
                self.advance();
                return Token {
                    kind: TokenKind::ShiftLeft,
                    lexeme: String::from("<<"),
                    line: start_line,
                    col: start_col,
                };
            }

            if two == [b'>', b'>'] {
                self.advance();
                self.advance();
                return Token {
                    kind: TokenKind::ShiftRight,
                    lexeme: String::from(">>"),
                    line: start_line,
                    col: start_col,
                };
            }

            if two == [b'+', b'+'] {
                self.advance();
                self.advance();
                return Token {
                    kind: TokenKind::PlusPlus,
                    lexeme: String::from("++"),
                    line: start_line,
                    col: start_col,
                };
            }

            if two == [b'+', b'='] {
                self.advance();
                self.advance();
                return Token {
                    kind: TokenKind::PlusEquals,
                    lexeme: String::from("+="),
                    line: start_line,
                    col: start_col,
                };
            }

            if two == [b'-', b'='] {
                self.advance();
                self.advance();
                return Token {
                    kind: TokenKind::MinusEquals,
                    lexeme: String::from("-="),
                    line: start_line,
                    col: start_col,
                };
            }

            if two == [b'*', b'='] {
                self.advance();
                self.advance();
                return Token {
                    kind: TokenKind::StarEquals,
                    lexeme: String::from("*="),
                    line: start_line,
                    col: start_col,
                };
            }

            if two == [b'/', b'='] {
                self.advance();
                self.advance();
                return Token {
                    kind: TokenKind::SlashEquals,
                    lexeme: String::from("/="),
                    line: start_line,
                    col: start_col,
                };
            }

            if two == [b'|', b'='] {
                self.advance();
                self.advance();
                return Token {
                    kind: TokenKind::PipeEquals,
                    lexeme: String::from("|="),
                    line: start_line,
                    col: start_col,
                };
            }

            if two == [b'%', b'='] {
                self.advance();
                self.advance();
                return Token {
                    kind: TokenKind::PercentEquals,
                    lexeme: String::from("%="),
                    line: start_line,
                    col: start_col,
                };
            }

            if two == [b'&', b'='] {
                self.advance();
                self.advance();
                return Token {
                    kind: TokenKind::AmpEquals,
                    lexeme: String::from("&="),
                    line: start_line,
                    col: start_col,
                };
            }

            if two == [b'^', b'='] {
                self.advance();
                self.advance();
                return Token {
                    kind: TokenKind::CaretEquals,
                    lexeme: String::from("^="),
                    line: start_line,
                    col: start_col,
                };
            }

            if two == [b'+', b'%'] {
                self.advance();
                self.advance();
                return Token {
                    kind: TokenKind::PlusPercent,
                    lexeme: String::from("+%"),
                    line: start_line,
                    col: start_col,
                };
            }

            if two == [b'-', b'%'] {
                self.advance();
                self.advance();
                return Token {
                    kind: TokenKind::MinusPercent,
                    lexeme: String::from("-%"),
                    line: start_line,
                    col: start_col,
                };
            }

            if two == [b'*', b'%'] {
                self.advance();
                self.advance();
                return Token {
                    kind: TokenKind::StarPercent,
                    lexeme: String::from("*%"),
                    line: start_line,
                    col: start_col,
                };
            }

            if two == [b'.', b'.'] {
                self.advance();
                self.advance();
                return Token {
                    kind: TokenKind::DotDot,
                    lexeme: String::from(".."),
                    line: start_line,
                    col: start_col,
                };
            }
        }

        // Identifier or keyword (including @builtins)
        if ch.is_ascii_alphabetic() || ch == b'_' || ch == b'@' {
            let mut ident = String::new();

            while self.pos < self.source.len() {
                let c = self.peek();
                if c.is_ascii_alphanumeric() || c == b'_' || c == b'@' {
                    ident.push(c as char);
                    self.advance();
                } else {
                    break;
                }
            }

            let kind = self.check_keyword(&ident);
            return Token {
                kind,
                lexeme: ident,
                line: start_line,
                col: start_col,
            };
        }

        // [BUG 6 FIX] Number literal with full hex digit support (a-f, A-F)
        if ch.is_ascii_digit() {
            let mut number = String::new();
            let mut is_hex = false;

            while self.pos < self.source.len() {
                let c = self.peek();
                // Don't consume '.' if it's part of a '..' range operator
                let is_dot_not_range = c == b'.'
                    && (self.pos + 1 >= self.source.len() || self.source[self.pos + 1] != b'.');
                if c.is_ascii_digit()
                    || is_dot_not_range
                    || c == b'x'
                    || c == b'X'
                    || c == b'b'
                    || c == b'B'
                    || c == b'_'
                {
                    if c == b'x' || c == b'X' {
                        is_hex = true;
                    }
                    number.push(c as char);
                    self.advance();
                } else if is_hex && ((b'a'..=b'f').contains(&c) || (b'A'..=b'F').contains(&c)) {
                    number.push(c as char);
                    self.advance();
                } else {
                    break;
                }
            }

            // W575: a decimal EXPONENT. `1e6` lexed as the number `1` followed
            // by the identifier `e6`, and `2.5e-3` as `2.5`, `e`, `-`, `3` --
            // so `f(1e6, 2.5e-3)` parsed as a FOUR-argument call. 486
            // occurrences across 62 specs, found by `t27c check-calls`
            // reporting an arity mismatch that turned out to be a lexer bug.
            //
            // Only consumed when a digit actually follows (after an optional
            // sign), so `0x1e` stays hex and an identifier like `e6` on its own
            // is untouched.
            if !is_hex && self.pos < self.source.len() {
                let c = self.peek();
                if c == b'e' || c == b'E' {
                    let mut ahead = self.pos + 1;
                    let signed = ahead < self.source.len()
                        && (self.source[ahead] == b'+' || self.source[ahead] == b'-');
                    if signed {
                        ahead += 1;
                    }
                    if ahead < self.source.len() && self.source[ahead].is_ascii_digit() {
                        number.push(c as char);
                        self.advance();
                        if signed {
                            number.push(self.peek() as char);
                            self.advance();
                        }
                        while self.pos < self.source.len() && self.peek().is_ascii_digit() {
                            number.push(self.peek() as char);
                            self.advance();
                        }
                    }
                }
            }

            let type_suffixes: &[&[u8]] = &[
                b"u8",
                b"u16",
                b"u32",
                b"u64",
                b"usize",
                b"i8",
                b"i16",
                b"i32",
                b"i64",
                b"isize",
                b"f16",
                b"f32",
                b"f64",
                b"comptime_int",
            ];
            for suffix in type_suffixes.iter() {
                let end = self.pos + suffix.len();
                if end <= self.source.len() && &self.source[self.pos..end] == *suffix {
                    let next = if end < self.source.len() {
                        self.source[end]
                    } else {
                        0u8
                    };
                    if !next.is_ascii_alphanumeric() && next != b'_' {
                        // The suffix was consumed and DISCARDED, so `1u64` and
                        // `1` reached the AST identically and the Zig shift
                        // path re-invented a width from the literal's
                        // magnitude: `(1u64 << mant_bits)` became
                        // `(@as(u32, 1) << ...)`. Kept in the lexeme here and
                        // split back off at the two ExprLiteral sites, so
                        // `value` is unchanged and only `extra_type` is new.
                        number.push_str(std::str::from_utf8(suffix).unwrap_or(""));
                        self.pos = end;
                        self.col += suffix.len();
                    }
                    break;
                }
            }

            return Token {
                kind: TokenKind::Number,
                lexeme: number,
                line: start_line,
                col: start_col,
            };
        }

        // Multi-char tokens.
        //
        // W65 R-CODEGEN-EMIT (issue #937) fix: `self.peek()` returns the
        // byte at `self.pos`, which here still points at the FIRST `&` /
        // `|` (the lookahead character is at `self.pos + 1`). The old
        // condition `ch == b'&' && self.peek() == b'&'` was therefore
        // tautologically true for any single `&` and produced a bogus
        // `&&` token (lexeme "&&") for plain bitwise AND. That made the
        // parser route every `&` into `parse_expr_and` (logical AND with
        // `extra_op = "and"`), and the Verilog/C/Rust backends then
        // emitted `&&` -- a 1-bit logical AND -- where the source wrote
        // a bitwise mask. Same root cause for `||`. Use `peek_offset(1)`
        // for true lookahead.
        if ch == b'&' && self.peek_offset(1) == b'&' {
            self.advance();
            self.advance();
            return Token {
                kind: TokenKind::Amp,
                lexeme: "&&".to_string(),
                line: start_line,
                col: start_col,
            };
        }
        if ch == b'|' && self.peek_offset(1) == b'|' {
            self.advance();
            self.advance();
            return Token {
                kind: TokenKind::Pipe,
                lexeme: "||".to_string(),
                line: start_line,
                col: start_col,
            };
        }

        // Single char tokens
        let kind = match ch {
            b':' => TokenKind::Colon,
            b',' => TokenKind::Comma,
            b'=' => TokenKind::Equals,
            b'(' => TokenKind::LParen,
            b')' => TokenKind::RParen,
            b'{' => TokenKind::LBrace,
            b'}' => TokenKind::RBrace,
            b'[' => TokenKind::LBracket,
            b']' => TokenKind::RBracket,
            b'.' => TokenKind::Dot,
            b'!' => TokenKind::Bang,
            b'+' => TokenKind::Plus,
            b'-' => TokenKind::Minus,
            b'*' => TokenKind::Star,
            b'/' => TokenKind::Slash,
            b'%' => TokenKind::Percent,
            b'&' => TokenKind::Amp,
            b'|' => TokenKind::Pipe,
            b'^' => TokenKind::Caret,
            b'~' => TokenKind::Tilde,
            b'<' => TokenKind::Lt,
            b'>' => TokenKind::Gt,
            b'?' => TokenKind::Question,
            _ => {
                // Unknown character -- skip and recurse. Recorded so the drop
                // can be counted (W581); the behaviour is unchanged.
                self.dropped.push((ch as char, self.line));
                self.advance();
                return self.next_token();
            }
        };

        self.advance();

        Token {
            kind,
            lexeme: String::from_utf8_lossy(&[ch]).to_string(),
            line: start_line,
            col: start_col,
        }
    }

    #[allow(dead_code)]
    pub fn tokenize(&mut self) -> Vec<Token> {
        let mut tokens = Vec::new();
        loop {
            let tok = self.next_token();
            if tok.kind == TokenKind::Eof {
                break;
            }
            tokens.push(tok);
        }
        tokens
    }
}
