use super::*;

// ============================================================================
// Parser (recursive descent, minimal)
// ============================================================================

pub struct Parser {
    pub(crate) lexer: Lexer,
    pub(crate) current: Token,
    pub(crate) peek: Token,
    pub(crate) pending_pragma: String,
    /// While parsing a PARENTHESIS-LESS `if`/`while` condition, `Name {` opens
    /// the branch body, not a struct literal. Rust has the same ambiguity and
    /// resolves it the same way (W578).
    pub(crate) no_struct_literal: u32,
    /// Suppress `..` as a binary operator while a RANGE BOUND is being parsed.
    ///
    /// `parse_for_range` parses its start bound with the full expression
    /// grammar, and that grammar carries `..` in the comparison chain (for
    /// slices). So `for i in 0..8` came back as ONE ExprBinary, the
    /// `current.kind != DotDot` test below it never fired, and every range
    /// loop was built as the COLLECTION form. `StmtForRange` was unreachable:
    /// 0 nodes across 746 tracked specs against 383 `StmtFor`, and with it
    /// `gen_c_for_range_stmt` and `gen_verilog_for_range_stmt` were dead code.
    pub(crate) no_range: u32,
    /// W633: tokens DISCARDED by top-level drop-recovery. The parser resyncs
    /// past an unrecognised declaration and reaches EOF, so
    /// `parse_ast_strict`'s "did we reach EOF?" check reports "consumed all"
    /// -- for input that was consumed AND THROWN AWAY. Counting them is what
    /// makes that population visible. See T42.
    pub(crate) dropped_top_level_tokens: usize,
    // W883 prototype: nested `fn` declarations, hoisted to module level.
    pub(crate) hoisted_fns: Vec<Node>,
    // W898 (0005): inside a braceless-clause VALUE, an `and` that opens the next
    // clause must terminate the expression instead of becoming a logical AND.
    pub(crate) in_bdd_clause_value: bool,
    pub(crate) last_line: usize,
    pub(crate) bdd_last_was_assertion: bool,
    pub(crate) bdd_role_preset: bool,
    pub(crate) bdd_first_col_preset: Option<usize>,
    /// W634: WHERE they were dropped -- `(line, lexeme)` per token. Counting
    /// told us 55,563 tokens vanish; only reading them can say whether any of
    /// it is content a theorem depends on. See T43.
    pub(crate) dropped_spans: Vec<(u32, String)>,
    /// W699: WHICH recovery threw each token away, parallel to `dropped_spans`.
    ///
    /// The head token of a dropped run says what the parser stopped ON. It does
    /// not say which of the four recovery channels did the dropping, and the two
    /// are different questions: `given` is the fourth-largest head in the corpus
    /// and only 43 of its 2 453 tokens came from the fn arm that names it.
    pub(crate) dropped_channels: Vec<&'static str>,
    /// Set by `restore_bdd_fallback` for the duration of its resync, so the
    /// tokens a WHOLE-BLOCK fallback discards are distinguishable from an
    /// ordinary top-level resync. Both call the same function.
    pub(crate) in_bdd_fallback: bool,
    /// W699 rung 9: WHY the last whole-block fallback fired, and on WHICH clause.
    ///
    /// The channel says a braceless block gave up -- 93% of everything the
    /// parser discards. It does not say which of the eight `restore_bdd_fallback`
    /// call sites fired, and those are eight different defects sharing one name.
    /// Set immediately before each call; read inside it.
    pub(crate) bdd_fail_why: &'static str,
    pub(crate) bdd_fail_clause: String,
    /// One record per whole-block fallback: `(line, why, clause)`. Far smaller
    /// than the token log -- 1 484 events against 30 408 tokens -- so no cap.
    pub(crate) bdd_fallbacks: Vec<(u32, &'static str, String)>,
}

#[derive(Clone)]
pub(crate) struct ParserCheckpoint {
    pub(crate) lexer: Lexer,
    pub(crate) current: Token,
    pub(crate) peek: Token,
    pub(crate) pending_pragma: String,
}

/// Identifiers a nested fn uses that are neither its parameters nor its own
/// locals. Builtin scalar type names are excluded: `@as(f32, ..)` carries `f32`
/// as a bare identifier argument.
pub(crate) fn free_idents_of(decl: &Node) -> Vec<String> {
    const BUILTIN_TYPES: &[&str] = &[
        "f32", "f64", "u8", "u16", "u32", "u64", "usize", "i8", "i16", "i32",
        "i64", "isize", "bool", "void", "true", "false",
    ];
    let mut bound: Vec<String> = decl.params.iter().map(|p| p.0.clone()).collect();
    let mut free: Vec<String> = Vec::new();
    fn walk(n: &Node, bound: &mut Vec<String>, free: &mut Vec<String>) {
        if n.kind == NodeKind::StmtLocal && !n.name.is_empty() {
            bound.push(n.name.clone());
        }
        if n.kind == NodeKind::ExprIdentifier
            && !n.name.is_empty()
            && !n.name.starts_with('@')
            && !bound.iter().any(|b| b == &n.name)
            && !free.iter().any(|f| f == &n.name)
        {
            free.push(n.name.clone());
        }
        for c in &n.children {
            walk(c, bound, free);
        }
    }
    for c in &decl.children {
        walk(c, &mut bound, &mut free);
    }
    free.retain(|f| !BUILTIN_TYPES.contains(&f.as_str()));
    free
}

impl Parser {
    pub fn new(mut lexer: Lexer) -> Self {
        let first = lexer.next_token();
        let second = lexer.next_token();
        Self {
            lexer,
            current: first,
            peek: second,
            pending_pragma: String::new(),
            no_struct_literal: 0,
            no_range: 0,
            dropped_top_level_tokens: 0,
            hoisted_fns: Vec::new(),
            in_bdd_clause_value: false,
            last_line: 0,
            bdd_last_was_assertion: false,
            bdd_role_preset: false,
            bdd_first_col_preset: None,
            dropped_spans: Vec::new(),
            dropped_channels: Vec::new(),
            in_bdd_fallback: false,
            bdd_fail_why: "unset",
            bdd_fail_clause: String::new(),
            bdd_fallbacks: Vec::new(),
        }
    }

    /// Save the current parser state so it can be restored later. Used for
    /// lookahead that needs to inspect more than one token ahead.
    /// Is every line strictly between `from` and `to` a comment?
    ///
    /// The braceless-block boundary asks whether a statement is ADJACENT to the
    /// previous one, and asked it as `line <= last_line + 1`. A comment line
    /// therefore read as a gap and the whole body went to the top-level
    /// discard, silently. It reproduces in nine lines:
    ///
    ///     invariant has_comment
    ///         // a comment between the header and the body
    ///         const a = f(1);          <- discarded
    ///
    /// The rule this expresses is about a BLANK line -- the comment beside it
    /// says "a blank line before the const meant module scope to every reader"
    /// -- and a comment is not blank. A reader sees it as part of the block.
    pub(crate) fn only_comment_lines_between(&self, from: usize, to: usize) -> bool {
        if to <= from + 1 {
            return true;
        }
        let src = self.lexer.source_bytes();
        let text = String::from_utf8_lossy(&src);
        let lines: Vec<&str> = text.lines().collect();
        for i in from..(to - 1) {
            match lines.get(i).map(|l| l.trim()) {
                Some(l) if !l.is_empty() && l.starts_with("//") => {}
                // A blank line, or a line this cannot read, keeps the old
                // boundary: not adjacent.
                _ => return false,
            }
        }
        true
    }

    pub(crate) fn save_state(&self) -> ParserCheckpoint {
        ParserCheckpoint {
            lexer: self.lexer.clone(),
            current: self.current.clone(),
            peek: self.peek.clone(),
            pending_pragma: self.pending_pragma.clone(),
        }
    }

    pub(crate) fn restore_state(&mut self, checkpoint: ParserCheckpoint) {
        self.lexer = checkpoint.lexer;
        self.current = checkpoint.current;
        self.peek = checkpoint.peek;
        self.pending_pragma = checkpoint.pending_pragma;
    }

    pub(crate) fn advance(&mut self) {
        self.last_line = self.current.line;
        self.current = self.peek.clone();
        self.peek = self.lexer.next_token();
    }

    /// With `current` on a `(`, advance past its matching `)`. False if the
    /// input ends first. Only for lookahead: callers restore a checkpoint.
    pub(crate) fn skip_balanced_parens(&mut self) -> bool {
        let mut depth = 0usize;
        loop {
            match self.current.kind {
                TokenKind::LParen => depth += 1,
                TokenKind::RParen => depth -= 1,
                TokenKind::Eof => return false,
                _ => {}
            }
            self.advance();
            if depth == 0 {
                return true;
            }
        }
    }

    /// Tokens that continue an expression as an infix operator.
    pub(crate) fn is_binary_op(kind: TokenKind) -> bool {
        matches!(
            kind,
            TokenKind::Plus
                | TokenKind::Minus
                | TokenKind::Star
                | TokenKind::Slash
                | TokenKind::Percent
                | TokenKind::Amp
                | TokenKind::Pipe
                | TokenKind::Caret
                | TokenKind::Lt
                | TokenKind::Gt
                | TokenKind::Lte
                | TokenKind::Gte
                | TokenKind::Eq
                | TokenKind::Neq
                | TokenKind::ShiftLeft
                | TokenKind::ShiftRight
                | TokenKind::Power
                | TokenKind::KwOr
                | TokenKind::KwAnd
                | TokenKind::PlusPercent
                | TokenKind::MinusPercent
                | TokenKind::StarPercent
        )
    }

    pub(crate) fn check(&self, kind: TokenKind) -> bool {
        self.current.kind == kind
    }

    #[allow(dead_code)]
    pub(crate) fn check_peek(&self, kind: TokenKind) -> bool {
        self.peek.kind == kind
    }

    pub(crate) fn expect(&mut self, kind: TokenKind) -> Result<(), String> {
        if !self.check(kind) {
            return Err(format!(
                "Expected {:?}, got {:?} ('{}') at line {}:{}",
                kind, self.current.kind, self.current.lexeme, self.current.line, self.current.col
            ));
        }
        self.advance();
        Ok(())
    }

    // [BUG 7 FIX] Brace-skip: count { } nesting to skip over body contents
    pub(crate) fn skip_brace_body(&mut self) -> Result<(), String> {
        // current token should be AFTER the opening LBrace was consumed
        let mut depth: i32 = 1;
        while depth > 0 {
            if self.current.kind == TokenKind::Eof {
                return Err("Unexpected EOF inside brace body".to_string());
            }
            if self.current.kind == TokenKind::LBrace {
                depth += 1;
            } else if self.current.kind == TokenKind::RBrace {
                depth -= 1;
                if depth == 0 {
                    // Don't advance past the closing brace — caller expects current == RBrace
                    return Ok(());
                }
            }
            // W646: this body is being SKIPPED, so every token in it is
            // discarded. T42's counter lived only in `skip_to_next_top_level`,
            // making 55,563 a lower bound over one of four discard channels.
            // See T56.
            // W899: the counter incremented here but the SPAN was never
            // recorded, so `parse-complete --show` printed "nothing discarded"
            // for a file the corpus mode charged 2,438 tokens. Both accounts
            // must see every channel.
            self.dropped_top_level_tokens += 1;
            if self.dropped_spans.len() < 20000 {
                self.dropped_spans
                    .push((self.current.line as u32, self.current.lexeme.clone()));
                // W699 rung 8: a braced statement INSIDE a braceless block that
                // fell back is not an independent finding -- it is the same
                // event, reached through a second function. Measured before
                // splitting them: 4 514 of 4 602 `brace-body` tokens sit in
                // specs that also have a fallback, and reading the channel as a
                // defect class of its own sent me looking for work that is
                // already counted once.
                self.dropped_channels.push(if self.in_bdd_fallback {
                    "brace-body/in-fallback"
                } else {
                    "brace-body"
                });
            }
            self.advance();
        }
        Ok(())
    }

    // Skip everything to the next semicolon, handling nested braces, brackets, and parens
    pub(crate) fn skip_to_semicolon(&mut self) -> Result<(), String> {
        let mut bracket_depth: i32 = 0;
        let mut paren_depth: i32 = 0;
        while self.current.kind != TokenKind::Eof {
            // Only treat ; as terminator when not inside brackets or parens
            if self.current.kind == TokenKind::Semicolon && bracket_depth == 0 && paren_depth == 0 {
                self.advance();
                return Ok(());
            }
            // W902 (0008): a LINE-LEADING const/var at depth 0 is the next
            // declaration, not expression tail. is_top_level_start excludes
            // const/var on purpose (they appear inside keyword blocks), so a
            // semicolon-less `const A = 10` followed by `const B = 5` sent this
            // loop through B, the next fn, and everything to EOF -- the corpus's
            // single largest discard (2,438 tokens) traced here. Same-line
            // `[]const u8` shapes stay intact (W568): the line test spares them.
            // W903 panel: the stop's first version fired on var, on INDENTED
            // const inside keyword-test bodies (hoisting a test-local binding
            // to module scope), and on the wrapped tail of a pointer type
            // (`const P = *` newline `const u8;` minted a module const named
            // u8). v2 narrows it to what the corpus shape actually is: a
            // COLUMN-1 `const` opening a real declaration head
            // (`const Ident :` or `const Ident =`). Everything else keeps the
            // old swallow -- now COUNTED, which is the honesty that matters.
            if bracket_depth == 0
                && paren_depth == 0
                && self.current.line > self.last_line
            {
                // W903 v3: a line-leading TOP-LEVEL opener (test/fn/...) ends
                // the skip -- without this, the skip after a bad const ran
                // THROUGH `test t` into its body and the recovery minted
                // module consts from test-local bindings. And a line-leading
                // const/var counts only with a DECLARATION HEAD after it
                // (`Ident :` / `Ident =`): the wrapped pointer type
                // `const P = *` newline `const u8;` has no head and stays
                // swallowed instead of minting a module const named u8.
                if self.is_top_level_start() {
                    return Ok(());
                }
                if self.current.kind == TokenKind::KwConst
                    || self.current.kind == TokenKind::KwVar
                {
                    let look = self.save_state();
                    self.advance();
                    let head = self.current.kind == TokenKind::Ident && {
                        self.advance();
                        matches!(self.current.kind, TokenKind::Colon | TokenKind::Equals)
                    };
                    self.restore_state(look);
                    if head {
                        return Ok(());
                    }
                }
            }
            // W902: this loop was the FOURTH discard channel T56 counted --
            // and the only one still invisible to both accounts. Record.
            self.dropped_top_level_tokens += 1;
            if self.dropped_spans.len() < 20000 {
                self.dropped_spans
                    .push((self.current.line as u32, self.current.lexeme.clone()));
                self.dropped_channels.push("clause-junk");
            }
            if self.current.kind == TokenKind::LBrace {
                self.advance();
                self.skip_brace_body()?;
                if self.current.kind == TokenKind::RBrace {
                    self.advance();
                }
            } else if self.current.kind == TokenKind::LBracket {
                bracket_depth += 1;
                self.advance();
            } else if self.current.kind == TokenKind::RBracket {
                bracket_depth -= 1;
                self.advance();
            } else if self.current.kind == TokenKind::LParen {
                paren_depth += 1;
                self.advance();
            } else if self.current.kind == TokenKind::RParen {
                paren_depth -= 1;
                self.advance();
            } else {
                self.advance();
            }
        }
        Ok(())
    }

    // Check if the current token starts a new top-level declaration.
    // This is conservative: we only include keywords that unambiguously start
    // a new top-level form, excluding const/var which can appear inside
    // keyword-style test/invariant/bench blocks.
    pub(crate) fn is_top_level_start(&self) -> bool {
        matches!(
            self.current.kind,
            TokenKind::KwPub
                | TokenKind::KwFn
                | TokenKind::KwEnum
                | TokenKind::KwStruct
                | TokenKind::KwTest
                | TokenKind::KwInvariant
                | TokenKind::KwBench
                | TokenKind::KwUse
                | TokenKind::KwUsing
                | TokenKind::KwModule
                | TokenKind::RBrace
                | TokenKind::Eof
        )
    }

    // Skip tokens until we reach a top-level keyword (for keyword-style test/invariant/bench)
    // Handles nested braces, brackets, and parens so we don't stop inside nested groups
    #[allow(dead_code)]
    pub(crate) fn skip_to_next_top_level(&mut self) {
        let mut paren_depth: i32 = 0;
        let mut bracket_depth: i32 = 0;
        loop {
            if self.current.kind == TokenKind::Eof {
                break;
            }
            // Handle brace groups by using skip_brace_body
            if self.current.kind == TokenKind::LBrace {
                self.advance();
                let _ = self.skip_brace_body();
                if self.current.kind == TokenKind::RBrace {
                    self.advance();
                }
                continue;
            }
            if self.current.kind == TokenKind::LParen {
                paren_depth += 1;
                self.advance();
                continue;
            }
            if self.current.kind == TokenKind::RParen {
                paren_depth -= 1;
                self.advance();
                continue;
            }
            if self.current.kind == TokenKind::LBracket {
                bracket_depth += 1;
                self.advance();
                continue;
            }
            if self.current.kind == TokenKind::RBracket {
                bracket_depth -= 1;
                self.advance();
                continue;
            }
            // Only check for top-level start when not inside nested groups
            if paren_depth == 0 && bracket_depth == 0 && self.is_top_level_start() {
                break;
            }
            self.dropped_top_level_tokens += 1;
            if self.dropped_spans.len() < 20000 {
                self.dropped_spans
                    .push((self.current.line as u32, self.current.lexeme.clone()));
                // W699: `restore_bdd_fallback` resyncs through this same
                // function, and "a whole braceless block fell back" is a
                // different finding from "a top-level item was skipped".
                self.dropped_channels.push(if self.in_bdd_fallback {
                    "bdd-block-fallback"
                } else {
                    "top-level-resync"
                });
            }
            self.advance();
        }
    }

    /// W633: how many tokens this parse threw away during top-level recovery.
    pub(crate) fn dropped_top_level_tokens(&self) -> usize {
        self.dropped_top_level_tokens
    }

    /// Refuse an unterminated string wherever it appears. The token carries the
    /// rest of the file as its lexeme, so any construct that accepts it would
    /// silently absorb everything after the opening quote.
    pub(crate) fn reject_unterminated_string(&self) -> Result<(), String> {
        if self.current.kind == TokenKind::UnterminatedString {
            return Err(format!(
                "unterminated string literal opened at line {}:{}",
                self.current.line, self.current.col
            ));
        }
        Ok(())
    }

    pub fn parse(&mut self) -> Result<Node, String> {
        // W577: an unterminated string literal carries the REST OF THE FILE as
        // its lexeme. Every construct that accepts a string then absorbs
        // everything after the opening quote, reaches Eof, and reports success
        // -- a truncation the completeness check cannot see, because the input
        // really was consumed. There are too many places a string can be
        // accepted to guard each one, so the whole token stream is checked once
        // up front. The lexer shares its source buffer, so this clone is a
        // refcount bump (W569).
        for t in [&self.current, &self.peek] {
            if t.kind == TokenKind::UnterminatedString {
                return Err(format!(
                    "unterminated string literal opened at line {}:{}",
                    t.line, t.col
                ));
            }
        }
        {
            let mut scan = self.lexer.clone();
            loop {
                let t = scan.next_token();
                match t.kind {
                    TokenKind::Eof => break,
                    TokenKind::UnterminatedString => {
                        return Err(format!(
                            "unterminated string literal opened at line {}:{}",
                            t.line, t.col
                        ));
                    }
                    _ => {}
                }
            }
        }

        let mut module = Node::new(NodeKind::Module);

        // [BUG 4 FIX] Parse optional module declaration
        //
        // `pub module test;` -- visibility on a module declaration. `pub` is a
        // modifier the declaration parser already reads for fn/struct/const,
        // and a module is the one declaration where it was not accepted, so
        // the file stopped on the `module` keyword itself. A module has no
        // visibility to record here, so the modifier is consumed and dropped;
        // when modules gain visibility this is where it goes.
        if self.current.kind == TokenKind::KwPub && self.peek.kind == TokenKind::KwModule {
            self.advance(); // consume 'pub'
        }
        if self.current.kind == TokenKind::KwModule {
            self.advance(); // consume 'module'
                            // Module name can contain hyphens: e.g. "tritype-base"
            let mut mod_name = String::new();
            if self.current.kind == TokenKind::Ident {
                // A module name is one or more `::`-separated SEGMENTS, each of
                // which may itself be hyphenated: `module tritype-base;`,
                // `module github::issues { }`, `module a::b::c;`.
                //
                // The path form was read up to its first segment and no
                // further, so `module github::auth {` left the parser looking
                // at a colon at module level. Nine specs on master declare a
                // path-qualified module and none of them parsed. The name is a
                // NAME -- the repair is to read all of it, not to give `::` a
                // meaning.
                //
                // BOTH colons are required before either is consumed. A single
                // `:` after a module name is not a path, and swallowing it
                // would turn a real error into a stranger one further down.
                loop {
                    mod_name.push_str(&self.current.lexeme);
                    self.advance();
                    // Consume hyphenated parts: - ident - ident ...
                    while self.current.kind == TokenKind::Minus {
                        mod_name.push('-');
                        self.advance(); // consume -
                        if self.current.kind == TokenKind::Ident
                            || self.current.kind == TokenKind::Number
                        {
                            mod_name.push_str(&self.current.lexeme);
                            self.advance();
                        }
                    }
                    if self.current.kind != TokenKind::Colon
                        || self.peek.kind != TokenKind::Colon
                    {
                        break;
                    }
                    self.advance(); // consume first :
                    self.advance(); // consume second :
                    mod_name.push_str("::");
                    if self.current.kind != TokenKind::Ident {
                        // `module a::` with nothing after it. The name keeps the
                        // separator so the shape is visible rather than tidied
                        // away, and the caller meets the real token next.
                        break;
                    }
                }
            }
            module.name = mod_name;
            if self.current.kind == TokenKind::Semicolon {
                self.advance(); // consume ;
            } else if self.current.kind == TokenKind::LBrace {
                // Brace-style module: module Name { ... }
                self.advance(); // consume {
                self.parse_module_body(&mut module)?;
                self.expect(TokenKind::RBrace)?;
                // W577: this used to `return` here, so anything AFTER the
                // closing brace was discarded without a word.
                // `specs/nn/attention.t27` closes `module SacredAttention {` at
                // line 639 and opens `module AttentionQKGainAblation;` at 640,
                // and the parser reported success having read 70 of the file's
                // declarations and none of the remaining 282 lines. Fall
                // through instead: the trailing declarations, including any
                // further module headers, are read by the body loop below.
                self.parse_module_body(&mut module)?;
                if self.current.kind == TokenKind::Ident
                    && self.current.lexeme == "endmodule"
                {
                    self.advance();
                }
                return Ok(module);
            }
        }

        self.parse_module_body(&mut module)?;

        // W458: semicolon-style modules close with `endmodule`; consume it so
        // it is not parsed as a stray top-level expression statement.
        // W577 said a stray `}` here must not look like a clean EOF -- 29 specs
        // were silently truncated that way for years. W914 keeps that promise
        // with ACCOUNTING instead of a hard error: master's brace-closing spec
        // fixes (#2186) leave balancing `}` tokens that our clause lowerings
        // meet at module level in flat files; each is recorded as a dropped
        // token and the body loop CONTINUES, so nothing after it is lost and
        // nothing is silent.
        loop {
            if self.current.kind == TokenKind::Ident && self.current.lexeme == "endmodule" {
                self.advance();
                continue;
            }
            if self.current.kind == TokenKind::RBrace {
                self.dropped_top_level_tokens += 1;
                if self.dropped_spans.len() < 20000 {
                    self.dropped_spans
                        .push((self.current.line as u32, self.current.lexeme.clone()));
                    self.dropped_channels.push("stray-brace");
                }
                self.advance();
                self.parse_module_body(&mut module)?;
                continue;
            }
            break;
        }

        Ok(module)
    }


    pub(crate) fn parse_module_body(&mut self, module: &mut Node) -> Result<(), String> {
        self.reject_unterminated_string()?;
        while self.current.kind != TokenKind::Eof
            && self.current.kind != TokenKind::RBrace
            && !(self.current.kind == TokenKind::Ident
                && self.current.lexeme == "endmodule")
        {
            self.reject_unterminated_string()?;

            // W579: a Rust-style ATTRIBUTE, `#[test]` / `#[derive(...)]`.
            // Three specs carry Rust source verbatim; the attribute parsed as
            // an expression statement and the `fn` after it was then
            // "unexpected token after expression statement: KwFn" -- 825
            // assertion clauses. Skipped bracket-balanced, so a multi-line
            // attribute cannot run away.
            // The lexer drops `#` as an unknown character, so the attribute
            // arrives as a bare bracket group -- which is meaningless at module
            // level and can only be this.
            if self.current.kind == TokenKind::LBracket {
                let mut depth = 0i32;
                loop {
                    match self.current.kind {
                        TokenKind::LBracket => depth += 1,
                        TokenKind::RBracket => depth -= 1,
                        TokenKind::Eof => break,
                        _ => {}
                    }
                    self.advance();
                    if depth == 0 {
                        break;
                    }
                }
                continue;
            }

            // W580: `spec Name { ... }` -- the form SOUL.md documents in
            // section 2.3 and 8 specs use, worth 245 assertion clauses. It was
            // never implemented: `spec` lexes as a plain identifier, so the
            // header parsed as an expression statement and the `{` after it
            // was "unexpected token after expression statement". Treat it as a
            // module body, which is what the document describes.
            if self.current.kind == TokenKind::Ident
                && self.current.lexeme == "spec"
                && self.peek.kind == TokenKind::Ident
            {
                let checkpoint = self.save_state();
                self.advance(); // consume 'spec'
                self.advance(); // consume the name
                if self.current.kind == TokenKind::LBrace {
                    self.advance(); // consume {
                    self.parse_module_body(module)?;
                    if self.current.kind == TokenKind::RBrace {
                        self.advance();
                    }
                    continue;
                }
                self.restore_state(checkpoint);
            }

            // W577: a file may declare SEVERAL modules.
            // `specs/nn/attention.t27` appends
            // `module AttentionQKGainAblation;` at line 640 of 922 -- the
            // parser stopped there and discarded 282 lines while reporting
            // success. Consume the extra header and keep reading; the backends
            // emit one file per spec regardless, so the declarations merge.
            if self.current.kind == TokenKind::KwModule {
                self.advance(); // consume 'module'
                while matches!(
                    self.current.kind,
                    TokenKind::Ident | TokenKind::Minus | TokenKind::Number
                ) {
                    self.advance(); // the (possibly hyphenated) name
                }
                if self.current.kind == TokenKind::Semicolon
                    || self.current.kind == TokenKind::LBrace
                {
                    self.advance();
                }
                continue;
            }

            // Parse use/using statements into UseDecl nodes
            if self.current.kind == TokenKind::KwUse || self.current.kind == TokenKind::KwUsing {
                self.advance(); // consume 'use'/'using'
                                // Collect the full path: e.g. "base::types" or just "datalog_solve"
                let mut full_path = String::new();
                let mut alias_name = String::new();
                if self.current.kind == TokenKind::Ident {
                    let first_ident = self.read_hyphenated_ident();
                    full_path.push_str(&first_ident);

                    // Check for aliased import: using name: @import("path");
                    if self.current.kind == TokenKind::Colon && self.peek.kind != TokenKind::Colon {
                        alias_name = first_ident.clone();
                        self.advance(); // consume :
                                        // Skip @import("path") or any expression until ;
                                        // The value after : can be @import("...") or any expression
                        if self.current.kind == TokenKind::Ident {
                            // Could be @import(...) or a plain identifier
                            self.advance(); // consume @import or ident
                            if self.current.kind == TokenKind::LParen {
                                // Consume (...) call
                                self.advance(); // consume (
                                let mut paren_depth = 1;
                                while paren_depth > 0 && self.current.kind != TokenKind::Eof {
                                    if self.current.kind == TokenKind::LParen {
                                        paren_depth += 1;
                                    }
                                    if self.current.kind == TokenKind::RParen {
                                        paren_depth -= 1;
                                        if paren_depth == 0 {
                                            break;
                                        }
                                    }
                                    self.advance();
                                }
                                if self.current.kind == TokenKind::RParen {
                                    self.advance(); // consume )
                                }
                            }
                        }
                        full_path = alias_name.clone();
                    } else {
                        // Parse :: separated segments
                        loop {
                            if self.current.kind == TokenKind::Colon {
                                self.advance();
                                if self.current.kind == TokenKind::Colon {
                                    self.advance();
                                }
                                full_path.push_str("::");
                            } else {
                                break;
                            }
                            if self.current.kind == TokenKind::Ident {
                                full_path.push_str(&self.read_hyphenated_ident());
                            } else {
                                break;
                            }
                        }
                    }
                }
                // W630: braced import list -- `use a::b::{X, Y, Z};`. The `::`
                // loop above breaks when the token after `::` is not an Ident,
                // so `full_path` ends in `::` and the `{ … };` was left to be
                // parsed as a module-level expression: "Unexpected token in
                // expression: LBrace". It is sugar for N single imports, and
                // that is exactly what it lowers to here -- one UseDecl per
                // name, each with the shared prefix -- so `use_resolve` sees
                // the shape it already understands. See T38.
                if self.current.kind == TokenKind::LBrace && full_path.ends_with("::") {
                    let checkpoint = self.save_state();
                    let prefix = full_path.trim_end_matches("::").to_string();
                    self.advance(); // consume `{`
                    let mut names: Vec<String> = Vec::new();
                    let mut ok = true;
                    loop {
                        if self.current.kind == TokenKind::RBrace {
                            self.advance();
                            break;
                        }
                        if self.current.kind != TokenKind::Ident {
                            ok = false;
                            break;
                        }
                        names.push(self.current.lexeme.clone());
                        self.advance();
                        if self.current.kind == TokenKind::Comma {
                            self.advance();
                        } else if self.current.kind != TokenKind::RBrace {
                            ok = false;
                            break;
                        }
                    }
                    if ok && !names.is_empty() {
                        if self.current.kind == TokenKind::Semicolon {
                            self.advance();
                        }
                        for n in names {
                            let mut node = Node::new(NodeKind::UseDecl);
                            node.value = format!("{}::{}", prefix, n);
                            node.name = n;
                            module.children.push(node);
                        }
                        continue;
                    }
                    // Same safety contract the rest of this parser carries: any
                    // shape this cannot model restores the checkpoint, so a
                    // file that parsed before still parses.
                    self.restore_state(checkpoint);
                }
                if self.current.kind == TokenKind::Semicolon {
                    self.advance();
                }
                // Extract the last segment as the import name
                let import_name = if !alias_name.is_empty() {
                    alias_name
                } else {
                    full_path
                        .rsplit("::")
                        .next()
                        .unwrap_or(&full_path)
                        .to_string()
                };
                let mut use_node = Node::new(NodeKind::UseDecl);
                use_node.name = import_name; // e.g. "types" or alias
                use_node.value = full_path; // e.g. "base::types" or alias
                module.children.push(use_node);
                continue;
            }

            if self.current.kind == TokenKind::KwPragma {
                self.parse_pragma()?;
                continue;
            }

            // W458: allow bare expression / assignment statements at module
            // level so functions with array parameters can be called from the
            // module body (e.g. `read_mem(rom_array, idx);`). These are emitted
            // as Verilog statements inside the module.
            let is_top_level_decl = matches!(
                self.current.kind,
                TokenKind::KwPub
                    | TokenKind::KwConst
                    | TokenKind::KwVar
                    | TokenKind::KwFn
                    | TokenKind::KwEnum
                    | TokenKind::KwStruct
                    | TokenKind::KwTest
                    | TokenKind::KwInvariant
                    | TokenKind::KwBench
            );
            if is_top_level_decl {
                match self.parse_top_level_decl() {
                    Ok(decl) => {
                        module.children.push(decl);
                        // W883: functions hoisted out of the just-parsed item
                        // land beside it at module level.
                        for h in self.hoisted_fns.drain(..) {
                            module.children.push(h);
                        }
                    }
                    Err(e) => {
                        // A malformed declaration is a HARD error: the old
                        // skip-to-next-decl recovery silently DROPPED whole
                        // fns/tests from the module (t27#1940).
                        return Err(e);
                    }
                }
            } else if self.is_top_level_start() {
                // Stray top-level keyword (e.g. `module` inside a module, or an
                // unhandled `use`): the top-level parser produces the error.
                if let Err(e) = self.parse_top_level_decl() {
                    return Err(e);
                }
            } else {
                match self.parse_body_stmt() {
                    Ok(stmt) => {
                        module.children.push(stmt);
                    }
                    Err(e) => {
                        return Err(format!(
                            "parse error at module level near line {}: {}",
                            self.current.line, e
                        ));
                    }
                }
            }
        }

        Ok(())
    }

    /// Parse `pragma name = "value";` at module top level and store it as the
    /// pending pragma to be applied to the next module-level declaration.
    pub(crate) fn parse_pragma(&mut self) -> Result<(), String> {
        self.advance(); // consume 'pragma'

        if self.current.kind != TokenKind::Ident {
            return Err(format!(
                "Expected identifier after 'pragma', got {:?}",
                self.current.kind
            ));
        }
        let pragma_name = self.current.lexeme.clone();
        self.advance();

        if self.current.kind != TokenKind::Equals {
            return Err(format!(
                "Expected '=' after pragma name, got {:?}",
                self.current.kind
            ));
        }
        self.advance();

        if self.current.kind != TokenKind::String {
            return Err(format!(
                "Expected string literal after pragma '=', got {:?}",
                self.current.kind
            ));
        }
        let pragma_value = self.current.lexeme.clone();
        self.advance();

        // W457/W459: ram_style and rom_style are supported; store the full
        // attribute text so codegen can emit it verbatim.
        if pragma_name == "ram_style" {
            self.pending_pragma = format!("ram_style = \"{}\"", pragma_value);
        } else if pragma_name == "rom_style" {
            self.pending_pragma = format!("rom_style = \"{}\"", pragma_value);
        } else {
            return Err(format!(
                "Unknown pragma '{}', expected 'ram_style' or 'rom_style'",
                pragma_name
            ));
        }

        if self.current.kind == TokenKind::Semicolon {
            self.advance();
        }
        Ok(())
    }

    pub(crate) fn parse_top_level_decl(&mut self) -> Result<Node, String> {
        let is_pub = self.current.kind == TokenKind::KwPub;

        if is_pub {
            self.advance(); // consume pub
        }

        match self.current.kind {
            // `const (a, b) = f();` is the tuple-destructure STATEMENT, and the
            // corpus writes it inside test bodies. When a braceless block stops
            // on one, the parser hands it here, where `parse_const_decl`
            // demands a name and dies with "Expected identifier after 'const',
            // got LParen" -- a hard error on a form the statement parser has
            // handled all along. Route it to the parser that knows it.
            TokenKind::KwConst if self.peek.kind == TokenKind::LParen => {
                self.parse_let_destructuring()
            }
            TokenKind::KwConst => self.parse_const_decl(is_pub),
            TokenKind::KwVar => self.parse_var_decl(is_pub),
            TokenKind::KwFn => self.parse_fn_decl(is_pub),
            TokenKind::KwEnum => self.parse_enum_decl(is_pub),
            TokenKind::KwStruct => self.parse_struct_decl(is_pub),
            TokenKind::KwTest => self.parse_test_block(),
            TokenKind::KwInvariant => self.parse_invariant_block(),
            TokenKind::KwBench => self.parse_bench_block(),
            _ => {
                // Skip unknown tokens to be resilient
                let tok = format!("{:?}", self.current.kind);
                let line = self.current.line;
                let col = self.current.col;
                let lexeme = self.current.lexeme.clone();
                self.advance();
                Err(format!(
                    "Unexpected top-level token: {} ('{}') at line {}:{}",
                    tok, lexeme, line, col
                ))
            }
        }
    }

    pub(crate) fn parse_const_decl(&mut self, is_pub: bool) -> Result<Node, String> {
        let mut decl = Node::new(NodeKind::ConstDecl);
        decl.extra_pub = is_pub;
        // W457: apply any pending pragma to this declaration and clear it so it
        // is not accidentally reused for a later declaration.
        if !self.pending_pragma.is_empty() {
            decl.extra_pragma = self.pending_pragma.clone();
            self.pending_pragma.clear();
        }

        self.advance(); // consume 'const'

        // Name
        if self.current.kind == TokenKind::Ident {
            decl.name = self.current.lexeme.clone();
            self.advance();
        } else {
            return Err(format!(
                "Expected identifier after 'const', got {:?}",
                self.current.kind
            ));
        }

        // ADR-008 (#2162): optional generic parameter list, as in
        // `pub const Stack(T) = struct { ... };`. The grammar accepted here is
        // exactly `Ident { "," Ident }` with `struct` on the right-hand side and
        // nothing else, because that is the whole of what the corpus attests:
        // 33 declarations in 28 files, every one of them a struct, parameter
        // lists of one to three bare identifiers. Every rejection below has a
        // negative fixture in tests/fixtures/generic_const/.
        if self.current.kind == TokenKind::LParen {
            self.advance(); // consume (

            if self.current.kind == TokenKind::RParen {
                return Err(format!(
                    "ADR-008: empty generic parameter list in 'const {}()'. An empty \
                     list is ambiguous with a plain type declaration; write \
                     'const {}' without parentheses instead",
                    decl.name, decl.name
                ));
            }

            let mut generic_params: Vec<(String, String)> = Vec::new();
            loop {
                if self.current.kind != TokenKind::Ident {
                    return Err(format!(
                        "ADR-008: generic parameter of 'const {}' must be a bare \
                         identifier, got {:?} ('{}'). Parameters are names being \
                         bound, not types being used",
                        decl.name, self.current.kind, self.current.lexeme
                    ));
                }
                // The second element stays empty on purpose: a generic parameter
                // has no type, it IS a type. No new Node field is introduced.
                generic_params.push((self.current.lexeme.clone(), String::new()));
                self.advance();

                if self.current.kind == TokenKind::Comma {
                    self.advance(); // consume ,
                    if self.current.kind == TokenKind::RParen {
                        return Err(format!(
                            "ADR-008: trailing comma in generic parameter list of \
                             'const {}'. Not attested anywhere in the corpus, so \
                             not accepted",
                            decl.name
                        ));
                    }
                    continue;
                }
                break;
            }

            if self.current.kind != TokenKind::RParen {
                return Err(format!(
                    "ADR-008: expected ')' or ',' after generic parameter of \
                     'const {}', got {:?} ('{}'). Constrained parameters such as \
                     '(T: Ord)' are a language feature, not a parser detail",
                    decl.name, self.current.kind, self.current.lexeme
                ));
            }
            self.advance(); // consume )

            if self.current.kind != TokenKind::Equals {
                return Err(format!(
                    "ADR-008: expected '=' after generic parameter list of 'const \
                     {}', got {:?} ('{}'). A parameterised declaration with no \
                     right-hand side is not a type declaration",
                    decl.name, self.current.kind, self.current.lexeme
                ));
            }
            self.advance(); // consume =

            if self.current.kind != TokenKind::KwStruct {
                return Err(format!(
                    "ADR-008: right-hand side of parameterised 'const {}' must be \
                     'struct', got {:?} ('{}'). All 33 attested declarations are \
                     structs; a parameterised enum or value is a separate decision",
                    decl.name, self.current.kind, self.current.lexeme
                ));
            }
            self.advance(); // consume 'struct'

            // Being parameterised does not change the kind: this is a struct
            // declaration, and a non-empty `params` is what marks it as generic.
            decl.kind = NodeKind::StructDecl;
            decl.params = generic_params;
            self.expect(TokenKind::LBrace)?;
            self.parse_struct_body(&mut decl)?;
            self.expect(TokenKind::RBrace)?;
            // Both ';' and no ';' are accepted, matching the non-parameterised
            // `const Name = struct { ... }` path exactly. No new terminator.
            if self.current.kind == TokenKind::Semicolon {
                self.advance();
            }
            return Ok(decl);
        }

        // Optional type annotation `: Type`
        if self.current.kind == TokenKind::Colon {
            self.advance(); // consume :
            // W528: use the shared type parser so multi-dimensional array
            // annotations like `[2][3]Pt` are preserved correctly.
            decl.extra_type = self.parse_type_annotation();
        }

        // = value
        if self.current.kind == TokenKind::Equals {
            self.advance(); // consume =

            // A TAGGED UNION: `pub const Operand = union(enum) { A: struct {...}, ... };`
            // `union` is not a keyword in this lexer, so it arrives as an
            // identifier and `union(enum)` parsed as a CALL -- whose argument
            // is the keyword `enum`, reported as "Unexpected token in
            // expression: KwEnum" pointing into the middle of a type.
            //
            // Captured verbatim rather than lowered to a struct. Its variants
            // carry payload types (`RegOperand: struct { reg_num: u8 }`) and a
            // union is not a struct: emitting one as the other would give every
            // variant its own storage and silently change the layout. A backend
            // that cannot read this text refuses the declaration, which is the
            // outcome to want.
            if self.current.kind == TokenKind::Ident && self.current.lexeme == "union" {
                let mut text = String::new();
                let mut depth = 0i32;
                let mut seen = false;
                while self.current.kind != TokenKind::Eof {
                    match self.current.kind {
                        TokenKind::LBrace => {
                            depth += 1;
                            seen = true;
                        }
                        TokenKind::RBrace => depth -= 1,
                        _ => {}
                    }
                    if !text.is_empty() {
                        text.push(' ');
                    }
                    text.push_str(&self.current.lexeme);
                    self.advance();
                    if seen && depth == 0 {
                        break;
                    }
                }
                decl.value = text;
                if self.current.kind == TokenKind::Semicolon {
                    self.advance();
                }
                return Ok(decl);
            }

            // [BUG 8 FIX] Check what follows: enum(...), struct { }, [N]T{ }, identifier, number, etc.
            if self.current.kind == TokenKind::KwEnum {
                // pub const Trit = enum(i8) { ... };
                decl.kind = NodeKind::EnumDecl;
                self.advance(); // consume 'enum'
                                // Optional backing type: (i8)
                if self.current.kind == TokenKind::LParen {
                    self.advance(); // consume (
                    if self.current.kind == TokenKind::Ident {
                        decl.extra_type = self.current.lexeme.clone();
                        self.advance();
                    }
                    self.expect(TokenKind::RParen)?; // consume )
                }
                // { ... }
                self.expect(TokenKind::LBrace)?;
                // Parse enum body with brace-skip for safety
                self.parse_enum_body(&mut decl)?;
                self.expect(TokenKind::RBrace)?;
            } else if self.current.kind == TokenKind::Ident
                && self.current.lexeme == "packed"
                && self.peek.kind == TokenKind::KwStruct
            {
                // `pub const Greeting = packed struct { ... };`
                //
                // The bare `struct` case below has been handled since the
                // beginning; `packed struct` had not, and there is no KwPacked
                // in this lexer -- `packed` arrives as an Ident, exactly like
                // `union` above. So this declaration fell through to the
                // generic expression path and became a ConstDecl whose
                // initializer started at the token `packed`.
                //
                // The Verilog backend then rendered it as a scalar parameter:
                //
                //     parameter [31:0] Greeting = packed;
                //
                // `packed` is not a value. That line is what a reader of
                // specs/demos/hello_world.t27 -- the spec the corpus opens on,
                // and the one that claims to show "every part of the language"
                // -- gets under the Verilog tab today.
                //
                // A packed struct is exactly the declaration that matters most
                // to a hardware backend: it IS a bit layout. Losing it to a
                // keyword token is the worst-placed gap in the emitter.
                // Packedness itself is NOT recorded on the node. Nothing
                // downstream reads it today, and inventing a field no emitter
                // consumes would look like support that does not exist. The
                // declaration now reaches the backends as a struct, which is
                // the part that was missing.
                decl.kind = NodeKind::StructDecl;
                self.advance(); // consume 'packed'
                self.advance(); // consume 'struct'
                self.expect(TokenKind::LBrace)?;
                self.parse_struct_body(&mut decl)?;
                self.expect(TokenKind::RBrace)?;
            } else if self.current.kind == TokenKind::KwStruct {
                // pub const Foo = struct { ... };
                decl.kind = NodeKind::StructDecl;
                self.advance(); // consume 'struct'
                self.expect(TokenKind::LBrace)?;
                self.parse_struct_body(&mut decl)?;
                self.expect(TokenKind::RBrace)?;
            } else if self.current.kind == TokenKind::LBracket {
                // pub const TernaryWord = [WORD_BYTES]u8; or [_]u8{...} ** N
                // W383: try to parse the bracket expression as an array literal.
                // If it carries element children (e.g. [4]u16{...}), it is a ROM
                // initializer and should be emitted as a Verilog memory. If it
                // has no children (e.g. [WORD_BYTES]u8), it is a type alias and
                // we restore the parser state and preserve the legacy text form.
                // If parse_array_literal cannot handle the shape (e.g. ['T','R']),
                // fall back to the legacy text collection so old specs keep parsing.
                let save = self.save_state();
                let array_literal_result = self.parse_array_literal();
                let use_literal = match &array_literal_result {
                    Ok(lit) => !lit.children.is_empty(),
                    Err(_) => false,
                };
                if use_literal {
                    decl.children.push(array_literal_result.unwrap());
                } else if let Some(bare) = {
                    self.restore_state(save.clone());
                    self.parse_bare_array_literal()
                } {
                    // W568: a BARE bracketed list -- `const A: [3]u32 = [1, 2, 3]`.
                    // `parse_array_literal` only understands the Zig-ish
                    // `[N]T{ ... }` spelling, so it returned a childless node
                    // here and control fell through to the text collector
                    // below, which runs to the next SEMICOLON. t27 top-level
                    // declarations are newline-terminated, so one such const
                    // swallowed every declaration after it -- an entire spec
                    // collapsed into a single unparsable string.
                    decl.children.push(bare);
                } else {
                    self.restore_state(save);
                    // The collector runs to the next SEMICOLON, and t27's
                    // top-level declarations are newline-terminated, so an
                    // unrecognised bracket value used to consume the rest of
                    // the file. Stop as well at a declaration keyword that
                    // OPENS ITS OWN LINE -- the same-line test is what keeps
                    // `[]const u8` (whose `const` follows `[]` on one line)
                    // intact.
                    let mut val_text = String::new();
                    let mut last_line = self.current.line;
                    while self.current.kind != TokenKind::Semicolon
                        && self.current.kind != TokenKind::Eof
                    {
                        if self.current.line > last_line
                            && Self::opens_declaration(self.current.kind)
                        {
                            break;
                        }
                        last_line = self.current.line;
                        val_text.push_str(&self.current.lexeme);
                        self.advance();
                    }
                    let mut val_node = Node::new(NodeKind::ExprIdentifier);
                    val_node.name = val_text;
                    decl.children.push(val_node);
                }
                if self.current.kind == TokenKind::Semicolon {
                    self.advance();
                }
                return Ok(decl);
            } else if self.current.kind == TokenKind::LParen {
                // W652: a PARENTHESISED initialiser -- `const P : u32 = (A + 1) * 2;`
                // reached none of the branches below and fell through to the
                // trailing default, which pushed no child at all. Verilog then
                // emitted `localparam P = 0` and Zig emitted `const P: u32;`
                // with no initialiser -- not even valid Zig.
                let lit = self.parse_expr()?;
                decl.children.push(lit);
            } else if self.current.kind == TokenKind::Minus {
                // [BUG 10 FIX] Negative number: -1 or expression
                // W652: `-<Number>` with nothing after it keeps the cheap path.
                // Anything else -- `-A`, `-A - 1` -- must go through parse_expr.
                // Previously `-A` consumed the `-`, found no Number, and pushed
                // NOTHING: an initialiser silently vanished.
                let simple_negative_literal = self.peek.kind == TokenKind::Number;
                if simple_negative_literal {
                    let save = self.save_state();
                    self.advance(); // consume -
                    let lexeme = self.current.lexeme.clone();
                    self.advance(); // consume the number
                    if Self::token_continues_expr(self.current.kind) {
                        self.restore_state(save);
                        let lit = self.parse_expr()?;
                        decl.children.push(lit);
                    } else {
                        let mut val_node = Node::new(NodeKind::ExprLiteral);
                        val_node.value = format!("-{}", lexeme);
                        decl.children.push(val_node);
                    }
                } else {
                    let lit = self.parse_expr()?;
                    decl.children.push(lit);
                }
            } else if self.current.kind == TokenKind::Number {
                // W652: `const LIT : u32 = 100 / 7;` used to emit `LIT = 100`.
                if Self::token_continues_expr(self.peek.kind) {
                    let lit = self.parse_expr()?;
                    decl.children.push(lit);
                } else {
                    let mut val_node = Node::new(NodeKind::ExprLiteral);
                    val_node.value = self.current.lexeme.clone();
                    decl.children.push(val_node);
                    self.advance();
                }
            } else if self.current.kind == TokenKind::Ident {
                // W533/W543: a scalar struct literal initializer `const x : T = T{...}`
                // or a function-call initializer `const x : T = make(5)` is parsed as
                // a full expression so the AST preserves arguments and field values.
                // Plain identifiers stay as `ExprIdentifier` for type aliases and
                // cross-const references.
                let name = self.current.lexeme.clone();
                // W651: a QUALIFIED path must go through `parse_expr` too.
                // `parse_expr_primary` concatenates `a::b` into one flat name
                // (compiler.rs ~3620); this branch took only
                // `self.current.lexeme` and advanced ONE token, so
                // `const A : u8 = constants::COMPLEXITY_HIGH;` became
                // `A = constants` -- a silently WRONG VALUE, in all four
                // backends, with no error and no warning. 98 such initialisers
                // across 29 specs.
                //
                // The asymmetry is T60's shape exactly: `constants::make(5)`
                // already worked, because `(` routed it through `parse_expr`.
                // Only the bare-path spelling took the truncating branch.
                //
                // W652: the same hole, one operator wider. `const DIV : u32 =
                // A / B;` emitted `DIV = A` -- the divisor was DISCARDED, in
                // all five backends, silently. `A > 5` emitted `A`; `Cfg.width`
                // emitted `Cfg`. The C backend turned each into a `typedef`,
                // so a constant became a TYPE. `f(A) + 1` was correct all
                // along, because `(` routed it through `parse_expr` -- the
                // delimiter, not the meaning, decided correctness.
                let qualified =
                    self.peek.kind == TokenKind::Colon;
                if self.peek.kind == TokenKind::LBrace
                    || self.peek.kind == TokenKind::LParen
                    || qualified
                    || Self::token_continues_expr(self.peek.kind)
                {
                    let lit = self.parse_expr()?;
                    decl.children.push(lit);
                } else {
                    let mut val_node = Node::new(NodeKind::ExprIdentifier);
                    val_node.name = name;
                    decl.children.push(val_node);
                    self.advance();
                }
            } else if self.current.kind == TokenKind::KwTrue
                || self.current.kind == TokenKind::KwFalse
            {
                let mut val_node = Node::new(NodeKind::ExprLiteral);
                val_node.value = self.current.lexeme.clone();
                decl.children.push(val_node);
                self.advance();
            } else if self.current.kind == TokenKind::String {
                let mut val_node = Node::new(NodeKind::ExprLiteral);
                // W458: mark string literals so the Verilog backend can escape
                // newlines/tabs/quotes before emitting them.
                val_node.value = self.current.lexeme.clone();
                val_node.extra_kind = "string".to_string();
                decl.children.push(val_node);
                self.advance();
            } else if self.current.kind == TokenKind::KwFn {
                // W914: `pub const Middleware = fn(Ctx) bool;` -- a function
                // TYPE alias. The counted skip charged it as a discard; the
                // text collector preserves it as the value, uncounted.
                let mut val_text = String::new();
                while self.current.kind != TokenKind::Semicolon
                    && self.current.kind != TokenKind::Eof
                    && !(self.current.line > self.last_line && self.is_top_level_start())
                {
                    if !val_text.is_empty() {
                        val_text.push(' ');
                    }
                    val_text.push_str(&self.current.lexeme);
                    self.advance();
                }
                let mut val_node = Node::new(NodeKind::ExprIdentifier);
                val_node.name = val_text;
                decl.children.push(val_node);
                if self.current.kind == TokenKind::Semicolon {
                    self.advance();
                }
                return Ok(decl);
            } else {
                // Other RHS (tilde, parens, etc.) — skip to semicolon
                self.skip_to_semicolon()?;
                return Ok(decl);
            }

            // After reading the first value token, skip any remaining expression
            // tokens (operators, more operands) until semicolon
            // But don't skip past module body closing brace or next declaration
            if self.current.kind != TokenKind::Semicolon
                && self.current.kind != TokenKind::RBrace
                && !self.is_top_level_start()
                && self.current.kind != TokenKind::Eof
            {
                self.skip_to_semicolon()?;
            }
            // Consume trailing semicolon so the module-body loop is not left
            // pointing at a stray ';' (which would error and skip subsequent
            // const/var declarations via skip_to_next_top_level).
            if self.current.kind == TokenKind::Semicolon {
                self.advance();
            }
            return Ok(decl);
        }

        // Consume trailing semicolon
        if self.current.kind == TokenKind::Semicolon {
            self.advance();
        }
        Ok(decl)
    }

    pub(crate) fn parse_var_decl(&mut self, is_pub: bool) -> Result<Node, String> {
        let mut decl = Node::new(NodeKind::ConstDecl);
        decl.extra_pub = is_pub;
        decl.extra_mutable = true;

        if !self.pending_pragma.is_empty() {
            decl.extra_pragma = self.pending_pragma.clone();
            self.pending_pragma.clear();
        }

        self.advance(); // consume 'var'

        // Name
        if self.current.kind == TokenKind::Ident {
            decl.name = self.current.lexeme.clone();
            self.advance();
        }

        // Type annotation: : Type
        if self.current.kind == TokenKind::Colon {
            self.advance(); // consume :
            decl.extra_type = self.parse_type_annotation();
        }

        // Initial value: = expr
        if self.current.kind == TokenKind::Equals {
            self.advance(); // consume =
            let val_node = self.parse_expr()?;
            decl.children.push(val_node);
        }

        // W903 (0008 v3): var had NO tail-skip, so junk after a recovered
        // `var` (`then v == 2` at module level) hard-errored the whole module
        // where const's tail swallowed it. Mirror const's tail exactly.
        if self.current.kind != TokenKind::Semicolon
            && self.current.kind != TokenKind::RBrace
            && !self.is_top_level_start()
            && self.current.kind != TokenKind::Eof
        {
            self.skip_to_semicolon()?;
        }
        if self.current.kind == TokenKind::Semicolon {
            self.advance();
        }
        Ok(decl)
    }

    pub(crate) fn parse_enum_body(&mut self, decl: &mut Node) -> Result<(), String> {
        // We are inside { ... } of an enum. Parse variant = value pairs.
        while self.current.kind != TokenKind::RBrace && self.current.kind != TokenKind::Eof {
            // A variant whose name is a KEYWORD: `then`, `and`, `assert`,
            // `expect` are all real members of ClauseKind in
            // contrib/backend/zig/legacy/main_zig_handwritten.t27. Requiring
            // Ident dropped them, the loop fell through to the skip below, and
            // the enum's own `}` ended something else -- reported 60 lines on
            // as "Unexpected token in expression: Semicolon".
            //
            // Same predicate the struct-literal parser uses for a keyword field
            // label and the `.Variant` shorthand uses for a keyword value: in a
            // position where only a name can appear, any word-shaped token is a
            // name. A language whose own token names are keywords will keep
            // producing this.
            let word_shaped = !self.current.lexeme.is_empty()
                && self
                    .current
                    .lexeme
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_');
            if self.current.kind == TokenKind::Ident || word_shaped {
                let name = self.current.lexeme.clone();
                self.advance();

                let mut value_str = String::new();
                if self.current.kind == TokenKind::Equals {
                    self.advance(); // consume =
                                    // [BUG 10] Handle negative enum values
                    if self.current.kind == TokenKind::Minus {
                        value_str.push('-');
                        self.advance();
                    }
                    if self.current.kind == TokenKind::Number {
                        value_str.push_str(&self.current.lexeme);
                        self.advance();
                    } else if self.current.kind == TokenKind::Ident {
                        value_str.push_str(&self.current.lexeme);
                        self.advance();
                    }
                }

                let mut variant = Node::new(NodeKind::EnumVariant);
                variant.name = name;
                variant.value = value_str;
                decl.children.push(variant);

                if self.current.kind == TokenKind::Comma {
                    self.advance();
                }
            } else {
                // Skip unexpected tokens inside enum
                self.advance();
            }
        }
        Ok(())
    }

    pub(crate) fn parse_struct_body(&mut self, decl: &mut Node) -> Result<(), String> {
        // We are inside { ... } of a struct. Parse field: Type pairs.
        while self.current.kind != TokenKind::RBrace && self.current.kind != TokenKind::Eof {
            // W657 (T104): a field may carry `pub`. The loop tested only for
            // `Ident`, and `pub` lexes as `KwPub`, so `pub struct P { pub a: u64 }`
            // parsed to a StructDecl with NO CHILDREN. `struct_decls` then held an
            // empty field list, `packed_width` fell through to its 32-bit default,
            // the lowerable-scalar-struct predicate failed, and every `p.a` was
            // emitted as the flattened `p_a` -- a name declared nowhere.
            //
            //   pub struct P { a: u64, ... }      -> input [128:0] p;  p[0 +: 64]
            //   pub struct P { pub a: u64, ... }  -> input  [31:0] p;  p_a
            //
            // Same shape as T60: the obligation met on the spelling without the
            // modifier and missed on the one with it.
            if self.current.kind == TokenKind::KwPub {
                self.advance();
            }
            // A NESTED TYPE declaration: `const Kind = enum { ... };` inside a
            // struct body. Nothing here consumed it, so the walk reached the
            // ENUM's closing brace -- and this loop stops at any RBrace, so the
            // struct ended there. The module then ended at the struct's own
            // brace and the error surfaced sixty lines later on a `;`.
            //
            // Third appearance of one shape: a nested brace group ending the
            // construct that contains it (W577 for methods, gap 5 for an
            // anonymous return type, this for a nested type). Consumed
            // brace-balanced; the members are not lowered, and the point is
            // only that the struct still ends where it should.
            if self.current.kind == TokenKind::KwConst || self.current.kind == TokenKind::KwVar {
                let mut d = 0i32;
                let mut seen = false;
                while self.current.kind != TokenKind::Eof {
                    match self.current.kind {
                        TokenKind::LBrace => {
                            d += 1;
                            seen = true;
                        }
                        TokenKind::RBrace => d -= 1,
                        TokenKind::Semicolon if !seen => {
                            // A plain `const N = 3;` with no brace group.
                            self.advance();
                            break;
                        }
                        _ => {}
                    }
                    self.advance();
                    if seen && d == 0 {
                        if self.current.kind == TokenKind::Semicolon {
                            self.advance();
                        }
                        break;
                    }
                }
                continue;
            }
            if self.current.kind == TokenKind::Ident {
                let field_name = self.current.lexeme.clone();
                self.advance();

                let mut type_str = String::new();
                let mut field_default: Option<Node> = None;
                if self.current.kind == TokenKind::Colon {
                    self.advance(); // consume :

                    // Struct field types were joined LEXEME BY LEXEME with no
                    // separator, so `[]const u8` became `[]constu8` -- "use of
                    // undeclared identifier 'constu8'" in 11 specs (W568). The
                    // parameter side has always used the real type grammar;
                    // only this path did not.
                    //
                    // Prefer `parse_type_annotation`, which keeps the space
                    // after `const`, keeps `(A, B)` from truncating at its
                    // comma, and understands dotted paths. Shapes it cannot
                    // model (generics `Map<K, V>`, field defaults `= 5`) leave
                    // the parser somewhere other than a field boundary; those
                    // restore the checkpoint and use the original token join,
                    // so nothing that parsed before can stop parsing.
                    // The field's type must also END ON ITS OWN LINE. Three
                    // specs in the corpus contain a malformed field whose type
                    // opens a string literal (`tag : [[]Const u8",`); the
                    // bracket loop happily consumes that string across the rest
                    // of the file, and the struct then never finds its closing
                    // brace. The raw join stopped at the first comma, so the
                    // damage stayed inside one field. Requiring the terminator
                    // on the starting line restores that containment.
                    let start_line = self.current.line;
                    let checkpoint = self.save_state();
                    let parsed = self.parse_type_annotation();
                    let type_ends_on_its_own_line = self.current.line == start_line;

                    // A field DEFAULT (`data : [256]u8 = [0, 0, ...]`) used to
                    // be swallowed into the type string, giving Zig
                    // `data: [256]u8=[0,` -- the "expected ']', found ','"
                    // class. Parse it as an expression instead and keep it as
                    // the field's child; the default may legitimately span
                    // lines, so only the TYPE carries the same-line rule.
                    let mut default_value: Option<Node> = None;
                    if !parsed.is_empty()
                        && type_ends_on_its_own_line
                        && self.current.kind == TokenKind::Equals
                    {
                        self.advance(); // consume =
                        default_value = self.parse_expr().ok();
                    }

                    let at_field_boundary = type_ends_on_its_own_line
                        && matches!(
                            self.current.kind,
                            TokenKind::Comma
                                | TokenKind::Semicolon
                                | TokenKind::RBrace
                                | TokenKind::Eof
                                | TokenKind::Ident
                        );
                    if !parsed.is_empty() && at_field_boundary {
                        type_str = parsed;
                        if let Some(v) = default_value {
                            field_default = Some(v);
                        }
                    } else {
                        self.restore_state(checkpoint);
                        // W699 (#2127, third attempt). Collect raw type lexemes, but let
                        // NESTING decide only the SEPARATOR, never the BLOCK TERMINATOR.
                        //
                        // The two reverted attempts both failed the same way: they allowed a
                        // depth counter to suppress `RBrace`/`Eof`, so an unbalanced type ate
                        // the struct's closing brace (attempt a) or spun forever at Eof, where
                        // the lexer yields `Eof` indefinitely (attempt b).
                        //
                        // Invariant enforced here:
                        //   RBrace, Semicolon and Eof terminate UNCONDITIONALLY at any depth;
                        //   only Comma consults `depth`.
                        // Termination therefore does not depend on the input being well-formed:
                        // every iteration consumes exactly one token and Eof always exits.
                        let mut depth: i32 = 0;
                        let mut prev_was_ident = false;
                        loop {
                            let k = self.current.kind.clone();
                            // Unconditional terminators — never gated by depth.
                            if k == TokenKind::RBrace
                                || k == TokenKind::Semicolon
                                || k == TokenKind::Eof
                            {
                                break;
                            }
                            if k == TokenKind::Comma && depth <= 0 {
                                break;
                            }
                            match k {
                                TokenKind::LParen | TokenKind::LBracket => depth += 1,
                                TokenKind::RParen | TokenKind::RBracket => {
                                    if depth > 0 {
                                        depth -= 1;
                                    }
                                }
                                // `<` opens a generic argument list only directly after an
                                // identifier (`Map<`); as an operator it must not open depth.
                                TokenKind::Lt if prev_was_ident => depth += 1,
                                TokenKind::Gt => {
                                    if depth > 0 {
                                        depth -= 1;
                                    }
                                }
                                TokenKind::ShiftRight => {
                                    // `>>` closes two generic levels (`Vec<Vec<u8>>`).
                                    depth = if depth >= 2 { depth - 2 } else { 0 };
                                }
                                _ => {}
                            }
                            prev_was_ident = k == TokenKind::Ident;
                            type_str.push_str(&self.current.lexeme);
                            self.advance();
                        }
                    }
                }

                let mut field = Node::new(NodeKind::ExprIdentifier);
                field.name = field_name;
                field.extra_type = type_str;
                if let Some(v) = field_default {
                    field.children.push(v);
                }
                decl.children.push(field);

                if self.current.kind == TokenKind::Comma
                    || self.current.kind == TokenKind::Semicolon
                {
                    self.advance();
                }
            } else if self.current.kind == TokenKind::KwFn
                || self.current.kind == TokenKind::KwPub
            {
                // W577: a METHOD inside a struct body. The skip below consumed
                // tokens one at a time without tracking braces, so the method's
                // closing `}` ended the struct body and the struct's own `}`
                // then ended the module -- `specs/jit/jit.t27` lost 797 of its
                // 875 lines that way, and `specs/ternary/bigint.t27` 1,359 of
                // 1,445, both while reporting success.
                //
                // The method is skipped, not lowered: struct methods are not
                // part of what the backends emit today. What matters is that
                // the skip is BRACE-BALANCED so the struct still ends where it
                // should.
                // Scan to the method's BODY brace. An anonymous struct type in
                // return position -- `fn f(...) struct { u64, []const u8 } {`
                // -- puts a brace in front of it, and stopping at that one made
                // the balanced skip below close on the TYPE. The struct then
                // ended at its first such method and the module ended at the
                // struct's own `}`: exactly the W577 failure this comment block
                // records, recurring on a construct it did not anticipate. It
                // cost compiler/parser/lexer.t27 everything after line 362
                // while reporting a parse error 144 lines further on.
                loop {
                    if matches!(
                        self.current.kind,
                        TokenKind::Eof | TokenKind::RBrace | TokenKind::LBrace
                    ) {
                        break;
                    }
                    if matches!(self.current.kind, TokenKind::KwStruct | TokenKind::KwEnum) {
                        // Consume the whole type, braces included, so the scan
                        // resumes looking for the body.
                        let mut d = 0i32;
                        let mut seen = false;
                        while self.current.kind != TokenKind::Eof {
                            match self.current.kind {
                                TokenKind::LBrace => {
                                    d += 1;
                                    seen = true;
                                }
                                TokenKind::RBrace => d -= 1,
                                _ => {}
                            }
                            self.advance();
                            if seen && d == 0 {
                                break;
                            }
                        }
                        continue;
                    }
                    self.advance();
                }
                if self.current.kind == TokenKind::LBrace {
                    let mut depth = 0i32;
                    loop {
                        match self.current.kind {
                            TokenKind::LBrace => depth += 1,
                            TokenKind::RBrace => depth -= 1,
                            TokenKind::Eof => break,
                            _ => {}
                        }
                        self.advance();
                        if depth == 0 {
                            break;
                        }
                    }
                }
            } else {
                // Skip unexpected tokens inside struct
                self.advance();
            }
        }
        Ok(())
    }

    /// Parse a type annotation like `Trit`, `*Trit`, `[]u8`, `[N]u8`, `[]const u8`, `anytype`
    pub(crate) fn parse_type_annotation(&mut self) -> String {
        let mut ty = String::new();

        // A leading `&` (Rust-style borrow spelling, used by 103 specs as
        // `&str`) was not consumed here, so parse_type_annotation returned an
        // EMPTY type and the parameter loop then read the type name as the next
        // parameter: `fn g(name: &str)` produced params ["name: ", "str: "] and
        // emitted `fn g(name: , str: )`. t27 has no reference types, so the
        // borrow marker is accepted and dropped -- the Zig/Rust mappers already
        // strip it.
        if self.current.kind == TokenKind::Amp {
            self.advance();
        }

        // Optional type: `?u64`, `?[]const u8`. The mapper downstream expects
        // the `?` to be part of the type text.
        if self.current.kind == TokenKind::Question {
            self.advance();
            let inner = self.parse_type_annotation();
            return if inner.is_empty() {
                String::new()
            } else {
                format!("?{}", inner)
            };
        }

        // Machine-generated specs QUOTE the type in a declaration:
        // `head : "usize"`, `allocator : "std.mem.Allocator"`. A string token
        // is not an identifier, so the type parser returned empty and the raw
        // fallback carried the quotes into the backend. Take the string's
        // contents as the type name.
        if self.current.kind == TokenKind::String {
            let quoted = self.current.lexeme.trim_matches('"').to_string();
            self.advance();
            return quoted;
        }

        // Handle tuple type: (T1, T2, ...). Keep the raw textual form so that
        // named tuples like (a: T, b: T) do not hang the parser and are stored
        // as-is for backends that do not need to unpack them.
        if self.current.kind == TokenKind::LParen {
            ty.push('(');
            self.advance(); // consume (
            while self.current.kind != TokenKind::RParen
                && self.current.kind != TokenKind::Eof
            {
                let before = self.current.kind;
                let elem = self.parse_type_annotation();
                ty.push_str(&elem);
                if self.current.kind == TokenKind::Comma {
                    // Canonical spelling is `(T1, T2)` with a space: the rest of
                    // the codebase and every backend test matches on that form.
                    ty.push_str(", ");
                    self.advance();
                } else if self.current.kind != TokenKind::RParen {
                    // Not a clean tuple-type element (e.g. named-field syntax);
                    // consume the raw token so we cannot spin forever.
                    if self.current.kind == before && elem.is_empty() {
                        ty.push_str(&self.current.lexeme);
                        self.advance();
                    }
                }
            }
            if self.current.kind == TokenKind::RParen {
                ty.push(')');
                self.advance();
            }
            return ty;
        }

        // Handle pointer prefix: *Type or *const Type. Parse the pointee through
        // this same type grammar: `*Name(T)` is a pointer to the application
        // `Name(T)`, not an attempt to apply `T` to a pointer.
        if self.current.kind == TokenKind::Star {
            ty.push('*');
            self.advance();
            if self.current.kind == TokenKind::KwConst {
                ty.push_str("const ");
                self.advance();
            }
            ty.push_str(&self.parse_type_annotation());
            return ty;
        }

        // Handle slice/array prefix: []Type, [N]Type, [[f64; 8]; 8], []const Type
        while self.current.kind == TokenKind::LBracket {
            ty.push('[');
            self.advance(); // consume [
            let mut depth: usize = 1;
            while depth > 0 && self.current.kind != TokenKind::Eof {
                match self.current.kind {
                    TokenKind::LBracket => {
                        depth += 1;
                        ty.push('[');
                        self.advance();
                    }
                    TokenKind::RBracket => {
                        depth -= 1;
                        ty.push(']');
                        self.advance();
                    }
                    _ => {
                        ty.push_str(&self.current.lexeme);
                        self.advance();
                    }
                }
            }
        }

        // Handle 'const' qualifier: []const u8
        if self.current.kind == TokenKind::KwConst {
            if !ty.is_empty() {
                ty.push_str("const ");
            } else {
                ty.push_str("const ");
            }
            self.advance();
        }

        // Handle pointer after brackets
        if self.current.kind == TokenKind::Star {
            ty.push('*');
            self.advance();
            if self.current.kind == TokenKind::KwConst {
                ty.push_str("const ");
                self.advance();
            }
        }

        // Main type identifier with namespace support (lexer::Lexer, base::types)
        if self.current.kind == TokenKind::Ident {
            ty.push_str(&self.current.lexeme);
            self.advance();

            // Handle :: namespace separators
            while self.current.kind == TokenKind::Colon {
                // Check for :: (two colons)
                if self.peek.kind == TokenKind::Colon {
                    ty.push_str("::");
                    self.advance(); // consume first :
                    self.advance(); // consume second :
                    if self.current.kind == TokenKind::Ident {
                        ty.push_str(&self.current.lexeme);
                        self.advance();
                    }
                } else {
                    break;
                }
            }

            // Dotted namespace paths (`std.mem.Allocator`, `base.types.Trit`).
            // Only `::` was handled, so `fn init(allocator: std.mem.Allocator)`
            // returned the type `std` and left `.mem.Allocator` for the
            // parameter loop, which read it as two further parameters and
            // emitted `fn init(allocator: Std, mem: , Allocator: )`. That is
            // the whole "expected type expression, found ','" class measured in
            // W568 (28 of 183 compile failures); 40 specs use dotted types.
            //
            // A dot is only consumed when an identifier actually follows, so a
            // shape this cannot model leaves the parser exactly where it was.
            while self.current.kind == TokenKind::Dot && self.peek.kind == TokenKind::Ident {
                ty.push('.');
                self.advance(); // consume .
                ty.push_str(&self.current.lexeme);
                self.advance(); // consume the segment
            }

            // #2164: `Name(T)` is a type application when the parser has
            // already entered a type position. It is deliberately parsed here,
            // rather than in expression parsing, because the same tokens in an
            // expression position continue to mean a function call.
            self.parse_type_application_args(&mut ty);
        } else if self.current.kind == TokenKind::KwVoid {
            ty.push_str("void");
            self.advance();
        }

        ty
    }

    /// Append one parenthesised type-argument list to a type name.
    ///
    /// The parser reaches this helper only after consuming the base type name.
    /// Thus `Name(T)` in an annotation is an application, whereas `Name(T)` in
    /// an expression remains the expression parser's call syntax. Numeric
    /// arguments are retained verbatim because existing `P(2)`, `Z(1)`, and
    /// `N(0)` applications are part of the accepted type surface.
    pub(crate) fn parse_type_application_args(&mut self, ty: &mut String) {
        if self.current.kind != TokenKind::LParen {
            return;
        }

        ty.push('(');
        self.advance(); // consume (
        let mut first = true;
        while self.current.kind != TokenKind::RParen && self.current.kind != TokenKind::Eof {
            if !first {
                if self.current.kind != TokenKind::Comma {
                    // Keep an unfamiliar shape for the caller's existing
                    // recovery rather than consuming a token without progress.
                    break;
                }
                ty.push_str(", ");
                self.advance(); // consume ,
                if self.current.kind == TokenKind::RParen {
                    break;
                }
            }

            let before = self.current.kind;
            if self.current.kind == TokenKind::Number {
                ty.push_str(&self.current.lexeme);
                self.advance();
            } else {
                let arg = self.parse_type_annotation();
                if arg.is_empty() && self.current.kind == before {
                    // Do not loop forever on a token outside the type grammar.
                    break;
                }
                ty.push_str(&arg);
            }
            first = false;
        }
        if self.current.kind == TokenKind::RParen {
            ty.push(')');
            self.advance(); // consume )
        }
    }

    pub(crate) fn parse_fn_decl(&mut self, is_pub: bool) -> Result<Node, String> {
        let mut decl = Node::new(NodeKind::FnDecl);
        decl.extra_pub = is_pub;
        decl.line = self.current.line as u32;

        self.advance(); // consume 'fn'

        if self.current.kind == TokenKind::Ident {
            decl.name = self.current.lexeme.clone();
            self.advance();
            // Handle dotted names like Parser.new
            while self.current.kind == TokenKind::Dot {
                decl.name.push('.');
                self.advance(); // consume .
                if self.current.kind == TokenKind::Ident {
                    decl.name.push_str(&self.current.lexeme);
                    self.advance();
                }
            }
        }

        // Parse parameter list
        self.expect(TokenKind::LParen)?;
        while self.current.kind != TokenKind::RParen && self.current.kind != TokenKind::Eof {
            // Parse param name.
            //
            // A KEYWORD HERE IS A NAME. The skip below was written as error recovery and
            // behaved as a silent miscompiler: `module`, `use` and `fn` lex as KwModule /
            // KwUse / KwFn, not Ident, so `fn f(a: str, module: str, b: bool)` dropped
            // `module`, then dropped the colon on the next turn of the loop, then took the
            // TYPE `str` as the next parameter's name and found no colon after it, leaving
            // that parameter with an empty type. The emitted signature was
            //
            //     pub fn f(a: &'static str, str: , b: bool)      // Rust
            //     bool f(const char* a,  str, bool b)            // C
            //
            // in every backend, at exit 0. The corpus uses keywords as parameter names in
            // 22 places (`fn` 9, `module` 7, `type` 5, `impl` 1).
            //
            // A keyword followed by a colon is being used as an identifier and nothing
            // else. When it is NOT followed by a colon the old recovery path is taken
            // unchanged: one token consumed, loop continues.
            let param_name = if self.current.kind == TokenKind::Ident {
                let n = self.current.lexeme.clone();
                self.advance();
                n
            } else {
                let n = self.current.lexeme.clone();
                self.advance();
                if self.current.kind != TokenKind::Colon {
                    continue;
                }
                n
            };

            // Expect colon
            if self.current.kind == TokenKind::Colon {
                self.advance(); // consume :
            }

            // Parse param type
            let param_type = self.parse_type_annotation();

            decl.params.push((param_name, param_type));

            // Consume comma between params
            if self.current.kind == TokenKind::Comma {
                self.advance();
            }
        }
        self.expect(TokenKind::RParen)?;

        // BDD-style fn: `fn name() given ... then ...` -- a keyword-style test
        // spelled as a fn (linker.t27). Detect BEFORE return-type parsing,
        // which would otherwise consume `given` as an identifier return type.
        if self.current.kind == TokenKind::Ident && self.current.lexeme == "given" {
            // W699 rung 5: this arm RECOGNISED the shape by name and then threw
            // it away. `skip_to_next_top_level()` discarded every clause under
            // such a fn -- 2 453 tokens across 19 specs, and `given` is the
            // fourth-largest head token in the whole corpus discard.
            //
            // The shared clause parser already serves `test`, `invariant` and
            // `bench`; a fn spelled as a test is the same body. Detection is
            // unchanged -- same token, same lexeme -- only the action is.
            //
            // The column anchor is what the bench path (W905) had to set for the
            // same reason: continuation statements need an anchor that the head
            // never established, and without it the statement arms stay dark.
            // ... and it is lowered as a TEST, not as a function.
            //
            // The first attempt kept the FnDecl and filled its body. Every
            // backend then treated it as a real function: `gen-verilog` emits
            // synthesizable RTL for functions and deliberately does NOT lower
            // tests, so the recovered clauses became `\assert (...)` inside a
            // task -- "Enable of unknown task ``assert''" -- and the elaboration
            // ratchet caught it, linker 4 -> 6. Correctly: a task body cannot
            // assert, and a test body must not become one.
            //
            // `fn name() given ... then ...` IS a test. Emitting a TestBlock
            // teaches no backend anything new: each already knows whether it
            // lowers tests, and each now does the right thing with this one.
            let mut block = Node::new(NodeKind::TestBlock);
            block.name = decl.name.clone();
            self.bdd_first_col_preset = Some(self.current.col);
            self.parse_bdd_clauses(&mut block);
            return Ok(block);
        }

        // Optional arrow for return type: -> Type
        if self.current.kind == TokenKind::Arrow {
            self.advance(); // consume ->
        }

        // Handle error union prefix: !Type or !void
        let has_error_union = self.current.kind == TokenKind::Bang;
        if has_error_union {
            self.advance(); // consume !
        }

        // Reference types are transparent at the spec level: `&str` / `&T`
        // parse as their referent (t27#1960 fallout -- the old recovery
        // silently dropped whole fns over the `&`).
        if self.current.kind == TokenKind::Amp {
            self.advance(); // consume &
        }

        // Return type (identifier, tuple, or []T / [N]T / [][]const u8 slice/array types, or void)
        // W581: an OPTIONAL return type, `-> ?u32`. The shared type parser
        // handles the `?`; this header has its own paths and needed telling.
        if self.current.kind == TokenKind::KwStruct {
            // An ANONYMOUS STRUCT TYPE in return position: Zig's tuple type,
            // `fn f(...) struct { u64, []const u8 } { ... }`. The dispatch
            // below knows `?`, `(`, an identifier and the slice forms, and
            // nothing else, so `struct` fell through to the body and the
            // header died on "Expected LBrace, got KwStruct" -- which is
            // exactly where compiler/parser/lexer.t27 stopped once the
            // anonymous braced LITERAL was understood. Captured verbatim, the
            // way a local `const T = struct {...}` already is: the backends
            // that can lower it read the text, and the ones that cannot refuse
            // on a type they can see rather than on a header they could not
            // parse.
            let mut text = String::new();
            let mut depth: i32 = 0;
            let mut seen = false;
            loop {
                if self.current.kind == TokenKind::Eof {
                    break;
                }
                match self.current.kind {
                    TokenKind::LBrace => {
                        depth += 1;
                        seen = true;
                    }
                    TokenKind::RBrace => depth -= 1,
                    _ => {}
                }
                if !text.is_empty() {
                    text.push(' ');
                }
                text.push_str(&self.current.lexeme);
                self.advance();
                if seen && depth == 0 {
                    break;
                }
            }
            decl.extra_return_type = text;
        } else if self.current.kind == TokenKind::Question {
            decl.extra_return_type = self.parse_type_annotation();
        } else if self.current.kind == TokenKind::LParen {
            // Tuple return type: (u32, u32)
            decl.extra_return_type = self.parse_type_annotation();
        } else if self.current.kind == TokenKind::Ident {
            let mut rt_name = self.current.lexeme.clone();
            self.advance();
            // W579: a SCOPED return type. This branch read one identifier and
            // stopped, so `-> gf16::GF16` left the `::` behind and the fn
            // header failed with "Expected LBrace, got Colon" -- 899 assertion
            // clauses across 9 specs. The parameter side has handled `::` and
            // `.` since W568.
            loop {
                if self.current.kind == TokenKind::Colon && self.peek.kind == TokenKind::Colon {
                    rt_name.push_str("::");
                    self.advance();
                    self.advance();
                } else if self.current.kind == TokenKind::Dot
                    && self.peek.kind == TokenKind::Ident
                {
                    rt_name.push('.');
                    self.advance();
                } else {
                    break;
                }
                if self.current.kind == TokenKind::Ident {
                    rt_name.push_str(&self.current.lexeme);
                    self.advance();
                } else {
                    break;
                }
            }
            decl.extra_return_type = rt_name;
            self.parse_type_application_args(&mut decl.extra_return_type);
            // Handle generic return types like Option<Foo>
            if self.current.kind == TokenKind::Lt {
                let mut gt_depth = 1;
                self.advance(); // consume <
                while gt_depth > 0 && self.current.kind != TokenKind::Eof {
                    if self.current.kind == TokenKind::Lt {
                        gt_depth += 1;
                    } else if self.current.kind == TokenKind::Gt {
                        gt_depth -= 1;
                        if gt_depth == 0 {
                            break;
                        }
                    }
                    self.advance();
                }
                if self.current.kind == TokenKind::Gt {
                    self.advance(); // consume >
                }
            }
        } else if self.current.kind == TokenKind::LBracket {
            // Handle one or more bracket levels: []Type, [][]const u8, [N]Type, [[f64; 8]; 8]
            let mut rt = String::new();
            while self.current.kind == TokenKind::LBracket {
                rt.push('[');
                self.advance(); // consume [
                let mut depth: usize = 1;
                while depth > 0 && self.current.kind != TokenKind::Eof {
                    match self.current.kind {
                        TokenKind::LBracket => {
                            depth += 1;
                            rt.push('[');
                            self.advance();
                        }
                        TokenKind::RBracket => {
                            depth -= 1;
                            rt.push(']');
                            self.advance();
                        }
                        _ => {
                            rt.push_str(&self.current.lexeme);
                            self.advance();
                        }
                    }
                }
            }
            // Handle 'const' qualifier in return type: []const u8
            if self.current.kind == TokenKind::KwConst {
                rt.push_str("const ");
                self.advance();
            }
            // Handle pointer prefix: *Type
            if self.current.kind == TokenKind::Star {
                rt.push('*');
                self.advance();
            }
            if self.current.kind == TokenKind::Ident {
                rt.push_str(&self.current.lexeme);
                self.advance();
                // W579: a SCOPED return type. This bespoke tail read one
                // identifier and stopped, so `-> gf16::GF16` left the `::`
                // behind and the fn header failed with "Expected LBrace, got
                // Colon" -- 899 assertion clauses across 9 specs. The parameter
                // side has handled `::` and `.` since W568.
                loop {
                    if self.current.kind == TokenKind::Colon
                        && self.peek.kind == TokenKind::Colon
                    {
                        rt.push_str("::");
                        self.advance();
                        self.advance();
                    } else if self.current.kind == TokenKind::Dot
                        && self.peek.kind == TokenKind::Ident
                    {
                        rt.push('.');
                        self.advance();
                    } else {
                        break;
                    }
                    if self.current.kind == TokenKind::Ident {
                        rt.push_str(&self.current.lexeme);
                        self.advance();
                    } else {
                        break;
                    }
                }
            }
            decl.extra_return_type = rt;
        } else if self.current.kind == TokenKind::KwVoid {
            decl.extra_return_type = "void".to_string();
            self.advance();
        } else if self.current.kind == TokenKind::Star {
            // Pointer return type: *Type
            self.advance(); // consume *
            if self.current.kind == TokenKind::KwConst {
                self.advance(); // consume const
            }
            if self.current.kind == TokenKind::Ident {
                decl.extra_return_type = format!("*{}", self.current.lexeme);
                self.advance();
            }
        } else if self.current.kind == TokenKind::LParen {
            // Tuple return type: `(T, U, ...)`. Previously unhandled: the parser
            // fell through, desynced on `(` and silently dropped the whole
            // function. Capture it as a canonical `(T, U)` string so the
            // function survives and backends can lower it.
            let mut rt = String::from("(");
            self.advance(); // consume (
            while self.current.kind != TokenKind::RParen && self.current.kind != TokenKind::Eof {
                if self.current.kind == TokenKind::Comma {
                    rt.push_str(", ");
                } else {
                    rt.push_str(&self.current.lexeme);
                }
                self.advance();
            }
            if self.current.kind == TokenKind::RParen {
                self.advance(); // consume )
            }
            rt.push(')');
            decl.extra_return_type = rt;
        }

        // Skip optional 'const' qualifier before the body
        if self.current.kind == TokenKind::KwConst {
            self.advance();
        }

        // Parse body: real expressions
        self.expect(TokenKind::LBrace)?;
        self.parse_fn_body(&mut decl)?;
        self.expect(TokenKind::RBrace)?;
        Ok(decl)
    }

    /// Parse function body statements until closing brace
    pub(crate) fn parse_fn_body(&mut self, decl: &mut Node) -> Result<(), String> {
        while self.current.kind != TokenKind::RBrace && self.current.kind != TokenKind::Eof {
            // W883 prototype: a NESTED fn is parsed with the ordinary fn parser
            // and HOISTED to module level -- no statement node is produced, so
            // no backend needs a no-op. Sound only when the nested fn captures
            // nothing beyond its own parameters and module-level names; the
            // one corpus instance (gf16's phi_dist) satisfies that, and the
            // proposal text records the capture question as OPEN.
            if self.current.kind == TokenKind::KwFn {
                let nested = self.parse_fn_decl(false)?;
                // CAPTURE CHECK, at the only scope that matters. Hoisting moves
                // the nested fn OUT of the enclosing body, so the one thing it
                // must not reach is the enclosing fn's own bindings -- its
                // parameters and the locals declared before this point. A free
                // name that is NOT such a binding resolves identically before
                // and after hoisting (module scope either way), so external
                // names like an imported PHI_INV are none of this check's
                // business. The first version asked \"is it module-level?\" and
                // rejected gf16 for an IMPORTED constant -- the wrong question.
                let free = free_idents_of(&nested);
                let mut enclosing: Vec<&str> =
                    decl.params.iter().map(|p| p.0.as_str()).collect();
                for c in &decl.children {
                    if c.kind == NodeKind::StmtLocal && !c.name.is_empty() {
                        enclosing.push(c.name.as_str());
                    }
                }
                let captured: Vec<String> = free
                    .into_iter()
                    .filter(|f| enclosing.iter().any(|e| e == f))
                    .collect();
                if !captured.is_empty() {
                    return Err(format!(
                        "nested fn '{}' inside '{}' captures enclosing locals {:?} -- \
                         hoisting would unbind them; lift them to parameters or module consts",
                        nested.name, decl.name, captured
                    ));
                }
                self.hoisted_fns.push(nested);
                continue;
            }
            match self.parse_body_stmt() {
                Ok(stmt) => decl.children.push(stmt),
                Err(e) => {
                    // A malformed statement is a HARD error. The old
                    // statement-level recovery silently DROPPED it and left
                    // the body unimplemented -- three tri-net specs shipped
                    // wrong generated code with no diagnostic (t27#1940).
                    return Err(format!(
                        "parse error in fn '{}' near line {}: {}",
                        decl.name, self.current.line, e
                    ));
                }
            }
        }
        Ok(())
    }

    /// Skip tokens to recover to next statement boundary (semicolon or closing brace)
    #[allow(dead_code)]
    pub(crate) fn recover_to_stmt_boundary(&mut self) {
        let mut brace_depth: i32 = 0;
        loop {
            // W646: statement-level recovery is the second discard channel.
            // Everything it walks past is a statement the AST never sees.
            // W899: record the span too -- see the note in skip_brace_body.
            if self.current.kind != TokenKind::Eof {
                self.dropped_top_level_tokens += 1;
                if self.dropped_spans.len() < 20000 {
                    self.dropped_spans
                        .push((self.current.line as u32, self.current.lexeme.clone()));
                    self.dropped_channels.push("stmt-recovery");
                }
            }
            match self.current.kind {
                TokenKind::Eof => break,
                TokenKind::Semicolon if brace_depth == 0 => {
                    self.advance();
                    break;
                }
                TokenKind::RBrace if brace_depth == 0 => break,
                TokenKind::LBrace => {
                    brace_depth += 1;
                    self.advance();
                }
                TokenKind::RBrace => {
                    brace_depth -= 1;
                    self.advance();
                }
                _ => {
                    self.advance();
                }
            }
        }
    }

    /// Parse a single statement inside a function body
    pub(crate) fn parse_body_stmt(&mut self) -> Result<Node, String> {
        // `defer <stmt>;` / `errdefer <stmt>;` -- Zig's scope-exit hook. Not
        // keywords in this lexer, so the statement parsed as the expression
        // `defer` and whatever followed became "unexpected token after
        // expression statement".
        //
        // ATTACHED, not skipped -- unlike `inline` below. `inline` is a hint a
        // non-unrolling parser can ignore with nothing lost; a dropped `defer`
        // silently removes a release, a close or a free. The distinction is the
        // same one the `while` continue expression got: skip what carries no
        // meaning, keep what does, and let a backend refuse a marker it does
        // not know rather than emit code missing a step.
        if self.current.kind == TokenKind::Ident
            && (self.current.lexeme == "defer" || self.current.lexeme == "errdefer")
        {
            let name = self.current.lexeme.clone();
            let line = self.current.line as u32;
            self.advance();
            let inner = self.parse_body_stmt()?;
            let mut node = Node::new(NodeKind::StmtExpr);
            node.name = name;
            node.extra_op = "scope_exit".to_string();
            node.line = line;
            node.children.push(inner);
            return Ok(node);
        }

        // `inline for (...)` / `inline while (...)` -- Zig's unroll hint. It is
        // not a keyword in this lexer, so it arrived as an identifier, the
        // statement was parsed as the expression `inline`, and the loop keyword
        // behind it became "unexpected token after expression statement".
        //
        // Skipped, not recorded: `inline` asks the compiler to unroll, and a
        // parser that does not unroll loses nothing by ignoring it. The loop
        // itself is parsed normally, which is the part that carries meaning.
        if self.current.kind == TokenKind::Ident
            && self.current.lexeme == "inline"
            && matches!(self.peek.kind, TokenKind::KwFor | TokenKind::KwWhile)
        {
            self.advance();
        }

        // W914: a Rust-dialect `match` block. The grammar has no match; the
        // frozen parser ATE it through an uncounted channel and called the fn
        // parsed, and this parser hard-errored -- both wrong. Capture the
        // whole block verbatim (brace-aware) into a named statement: read,
        // counted as nothing, executed as nothing.
        if self.current.kind == TokenKind::Ident
            && self.current.lexeme == "match"
            && self.peek.kind != TokenKind::Equals
            && self.peek.kind != TokenKind::Dot
            && self.peek.kind != TokenKind::LParen
        {
            let mut text = String::new();
            let mut depth: i32 = 0;
            let mut seen = false;
            loop {
                if self.current.kind == TokenKind::Eof {
                    break;
                }
                match self.current.kind {
                    TokenKind::LBrace => {
                        depth += 1;
                        seen = true;
                    }
                    TokenKind::RBrace => depth -= 1,
                    _ => {}
                }
                if !text.is_empty() {
                    text.push(' ');
                }
                text.push_str(&self.current.lexeme);
                let done = seen && depth == 0;
                self.advance();
                if done {
                    break;
                }
            }
            let mut stmt = Node::new(NodeKind::StmtExpr);
            stmt.name = "match".to_string();
            stmt.value = text;
            return Ok(stmt);
        }
        // W914: `pub const X = ...` inside a body -- Zig-style local pub decl.
        // `pub` is meaningless at statement scope; eat it and parse what it
        // modifies.
        if self.current.kind == TokenKind::KwPub
            && matches!(self.peek.kind, TokenKind::KwConst | TokenKind::KwVar)
        {
            self.advance();
        }
        // const / var declaration
        if self.current.kind == TokenKind::KwConst || self.current.kind == TokenKind::KwVar {
            // `let (a, b) = expr` is handled by parse_local_decl, which stores the
            // comma-joined pattern in extra_field -- the shape every backend
            // (Zig/C/Verilog/Rust) already lowers. The batch merge of w420-w459
            // routed it to parse_let_destructuring instead, which emits a
            // StmtAssign+ExprArrayLiteral form only the Verilog backend reads,
            // silently breaking tuple destructuring in the other three.
            return self.parse_local_decl();
        }

        // return statement
        if self.current.kind == TokenKind::KwReturn {
            return self.parse_return_statement();
        }

        // if statement
        if self.current.kind == TokenKind::KwIf {
            return self.parse_if_stmt();
        }

        // while statement
        if self.current.kind == TokenKind::KwWhile {
            return self.parse_while_stmt();
        }

        // for statement
        if self.current.kind == TokenKind::KwFor {
            return self.parse_for_stmt();
        }

        // break statement
        if self.current.kind == TokenKind::KwBreak {
            self.advance();
            if self.current.kind == TokenKind::Semicolon {
                self.advance();
            }
            return Ok(Node::new(NodeKind::StmtBreak));
        }

        // continue statement
        if self.current.kind == TokenKind::KwContinue {
            self.advance();
            if self.current.kind == TokenKind::Semicolon {
                self.advance();
            }
            return Ok(Node::new(NodeKind::StmtContinue));
        }

        // W569: `assert <expr>` WITHOUT parentheses, as a statement.
        //
        // The braceless clause form (`then x == 1` / `assert x == 1`) has
        // lowered to `assert(expr)` since W559, but inside a brace body the
        // same spelling was a parse error: `assert` parsed as a bare
        // identifier expression and the following token was left dangling
        // ("unexpected token after expression statement: KwTrue").
        //
        // It appears **3,682 times** across the corpus, and it is why 28 specs
        // -- every IGLA CODER and IGLA RACE spec among them -- carried a stray
        // `}` that truncated them: the brace made the parser stop before
        // reaching the unparsable tail, so the file "parsed" and 16,792 lines
        // were silently discarded.
        // W629: `invariant <expr>;` in STATEMENT position, i.e. inside a
        // `test { ... }` or `fn { ... }` body. `invariant` lexes as a keyword
        // and was only handled at module level (`parse_invariant_block`), so
        // the body form failed with "Unexpected token in expression:
        // KwInvariant" -- 30 of the 182 corpus parse failures, the single
        // largest class.
        //
        // This is not an optional nicety: L4 (TESTABILITY) requires every spec
        // to carry `test`/`invariant`/`bench`, so the constitution mandates a
        // form the parser rejected. Semantically an `invariant` inside a body
        // is an assertion, so it lowers to exactly what `assert <expr>` does
        // below. Same safety contract: any shape this cannot model restores
        // the checkpoint, so a spec that parsed before still parses. See T36.
        if self.current.kind == TokenKind::KwInvariant
            && self.peek.kind != TokenKind::LBrace
            && self.peek.kind != TokenKind::Semicolon
            && self.peek.kind != TokenKind::RBrace
            && self.peek.kind != TokenKind::Eof
        {
            let line = self.current.line as u32;
            let checkpoint = self.save_state();
            self.advance(); // consume `invariant`
            // `invariant name: expr` and `invariant name { ... }` are the
            // module-level block forms; only the bare-expression form belongs
            // here, so a following `:` or `{` means we guessed wrong.
            let named = self.current.kind == TokenKind::Ident
                && (self.peek.kind == TokenKind::Colon || self.peek.kind == TokenKind::LBrace);
            if !named {
                match self.parse_expr() {
                    Ok(cond) => {
                        if self.current.kind == TokenKind::Semicolon {
                            self.advance();
                        }
                        let mut call = Node::new(NodeKind::ExprCall);
                        call.name = "assert".to_string();
                        call.line = line;
                        call.children.push(cond);
                        let mut stmt = Node::new(NodeKind::StmtExpr);
                        stmt.line = line;
                        stmt.children.push(call);
                        return Ok(stmt);
                    }
                    Err(_) => self.restore_state(checkpoint),
                }
            } else {
                self.restore_state(checkpoint);
            }
        }

        // `assert (a & b) == c` -- the bare form whose condition opens with a
        // parenthesis. The guard below sends every `assert (` to the call path,
        // which parsed this as `assert(a & b)` and then `== c`: the condition
        // became the call's argument and the comparison its operand, typecheck
        // said ok, and the Zig backend emitted `if (!(a & b)) @panic(..) == c`.
        // Only when a binary operator follows the matching `)` on the same line
        // is it the bare form; `assert(x);` and `assert(x, "msg")` are untouched.
        if self.current.kind == TokenKind::Ident
            && self.current.lexeme == "assert"
            && self.peek.kind == TokenKind::LParen
        {
            let line = self.current.line as u32;
            let last_line = self.last_line;
            let checkpoint = self.save_state();
            self.advance(); // consume `assert`
            let paren_follows_binary_op = self.skip_balanced_parens()
                && self.current.line == self.last_line
                && Self::is_binary_op(self.current.kind);
            self.restore_state(checkpoint.clone());
            self.last_line = last_line;
            if paren_follows_binary_op {
                self.advance(); // consume `assert`
                match self.parse_expr() {
                    Ok(cond) if cond.kind != NodeKind::ExprTuple => {
                        if self.current.kind == TokenKind::Semicolon {
                            self.advance();
                        }
                        let mut call = Node::new(NodeKind::ExprCall);
                        call.name = "assert".to_string();
                        call.line = line;
                        call.children.push(cond);
                        let mut stmt = Node::new(NodeKind::StmtExpr);
                        stmt.line = line;
                        stmt.children.push(call);
                        return Ok(stmt);
                    }
                    _ => {
                        self.restore_state(checkpoint);
                        self.last_line = last_line;
                    }
                }
            }
        }

        if self.current.kind == TokenKind::Ident
            && self.current.lexeme == "assert"
            && self.peek.kind != TokenKind::LParen
            && self.peek.kind != TokenKind::Semicolon
            && self.peek.kind != TokenKind::RBrace
            && self.peek.kind != TokenKind::Eof
            && self.peek.kind != TokenKind::Equals
        {
            let line = self.current.line as u32;
            let checkpoint = self.save_state();
            self.advance(); // consume `assert`
            match self.parse_expr() {
                Ok(cond) => {
                    if self.current.kind == TokenKind::Semicolon {
                        self.advance();
                    }
                    let mut call = Node::new(NodeKind::ExprCall);
                    call.name = "assert".to_string();
                    call.line = line;
                    call.children.push(cond);
                    let mut stmt = Node::new(NodeKind::StmtExpr);
                    stmt.line = line;
                    stmt.children.push(call);
                    return Ok(stmt);
                }
                // Anything this cannot model falls back to the original path,
                // so a spec that parsed before still parses.
                Err(_) => self.restore_state(checkpoint),
            }
        }

        // Expression or assignment
        let expr = self.parse_expr()?;

        // Check for assignment: expr = rhs;
        if self.current.kind == TokenKind::Equals {
            self.advance(); // consume =
            let rhs = self.parse_expr()?;
            if self.current.kind == TokenKind::Semicolon {
                self.advance();
            }
            let mut assign = Node::new(NodeKind::StmtAssign);
            assign.line = self.current.line as u32;
            assign.children.push(expr);
            assign.children.push(rhs);
            return Ok(assign);
        }

        // Check for += assignment
        let compound_op = match self.current.kind {
            TokenKind::PlusEquals => Some("+="),
            TokenKind::MinusEquals => Some("-="),
            TokenKind::StarEquals => Some("*="),
            TokenKind::SlashEquals => Some("/="),
            TokenKind::PercentEquals => Some("%="),
            TokenKind::PipeEquals => Some("|="),
            TokenKind::AmpEquals => Some("&="),
            TokenKind::CaretEquals => Some("^="),
            _ => None,
        };
        if let Some(cop) = compound_op {
            self.advance(); // consume the compound operator
            let rhs = self.parse_expr()?;
            if self.current.kind == TokenKind::Semicolon {
                self.advance();
            }
            let mut assign = Node::new(NodeKind::StmtAssign);
            assign.line = self.current.line as u32;
            assign.extra_op = cop.to_string();
            assign.children.push(expr);
            assign.children.push(rhs);
            return Ok(assign);
        }

        // Bare expression statement. A well-formed bare expression is
        // terminated by a semicolon, or sits as the final expression directly
        // before the block's closing brace (or EOF). Any OTHER token here means
        // the statement did not end where it should -- e.g. `frobnicate x`,
        // where `frobnicate` parses as a bare ident expression and the stray
        // `x` is left dangling. Previously such a leftover token was silently
        // ignored and the bare expression accepted, letting malformed input
        // leak into codegen (the #1110 known-gap characterization). Treat the
        // dangling token as a syntax error so the caller's statement-level
        // recovery (`recover_to_stmt_boundary`) drops the malformed statement,
        // consistent with how other malformed statements are handled.
        match self.current.kind {
            TokenKind::Semicolon => {
                self.advance();
            }
            TokenKind::RBrace | TokenKind::Eof => {
                // Final expression of a block, or end of input: no terminator
                // required.
            }
            _ => {
                return Err(format!(
                    "unexpected token after expression statement: {:?}",
                    self.current.kind
                ));
            }
        }
        let mut stmt = Node::new(NodeKind::StmtExpr);
        stmt.children.push(expr);
        Ok(stmt)
    }

    /// Parse local const/var declaration
    pub(crate) fn parse_local_decl(&mut self) -> Result<Node, String> {
        let mut decl = Node::new(NodeKind::StmtLocal);
        decl.line = self.current.line as u32;
        decl.extra_mutable = self.current.kind == TokenKind::KwVar;
        self.advance(); // consume const/var
        // W914: Rust spelling `let mut name` -- the modifier made the NAME
        // "mut" and the real name junk. Consume it as mutability.
        if self.current.kind == TokenKind::Ident
            && self.current.lexeme == "mut"
            && self.peek.kind == TokenKind::Ident
        {
            decl.extra_mutable = true;
            self.advance();
        }

        // Name, or a tuple-destructuring pattern `(a, b, ...)`.
        // W914: `let var = ...` -- a keyword as the bound NAME (the corpus
        // writes it; `var` is the fifth member of the collision family).
        if self.current.kind == TokenKind::Ident
            || (self.current.kind != TokenKind::LParen
                && !self.current.lexeme.is_empty()
                && self
                    .current
                    .lexeme
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_')
                && matches!(self.peek.kind, TokenKind::Equals | TokenKind::Colon))
        {
            decl.name = self.current.lexeme.clone();
            self.advance();
        } else if self.current.kind == TokenKind::LParen {
            // `let (a, b) = expr` — store the comma-joined pattern in
            // extra_field; name stays empty. Previously `(` was not consumed
            // here, so the binding desynced and emitted `let ;`.
            self.advance(); // consume (
            let mut pat = String::new();
            while self.current.kind != TokenKind::RParen && self.current.kind != TokenKind::Eof {
                match self.current.kind {
                    TokenKind::Comma => pat.push_str(", "),
                    TokenKind::Ident => pat.push_str(&self.current.lexeme),
                    _ => {}
                }
                self.advance();
            }
            if self.current.kind == TokenKind::RParen {
                self.advance(); // consume )
            }
            decl.extra_field = pat; // e.g. "a, b"
        }

        // Optional type annotation: : Type
        if self.current.kind == TokenKind::Colon {
            self.advance(); // consume :
            decl.extra_type = self.parse_type_annotation();
        }

        // = initializer
        if self.current.kind == TokenKind::Equals {
            self.advance(); // consume =
            if matches!(self.current.kind, TokenKind::KwStruct | TokenKind::KwEnum) {
                // W914: a LOCAL type definition -- `pub const T = struct {...}`
                // inside a fn (Zig style). Captured verbatim as the value.
                let mut text = String::new();
                let mut depth: i32 = 0;
                let mut seen = false;
                loop {
                    if self.current.kind == TokenKind::Eof { break; }
                    match self.current.kind {
                        TokenKind::LBrace => { depth += 1; seen = true; }
                        TokenKind::RBrace => depth -= 1,
                        _ => {}
                    }
                    if !text.is_empty() { text.push(' '); }
                    text.push_str(&self.current.lexeme);
                    let done = seen && depth == 0;
                    self.advance();
                    if done { break; }
                }
                let mut init = Node::new(NodeKind::ExprIdentifier);
                init.name = text;
                decl.children.push(init);
            } else {
                let init = self.parse_expr()?;
                decl.children.push(init);
            }
        }

        if self.current.kind == TokenKind::Semicolon {
            self.advance();
        }
        Ok(decl)
    }

    /// Parse `let (a, b, c) = expr;` destructuring.
    /// `let` is lexed as KwConst, so this is reached from `parse_body_stmt` when
    /// KwConst is followed by '('. The result is a StmtAssign whose LHS is an
    /// ExprArrayLiteral marker node (extra_kind == "tuple") containing the
    /// bound identifiers, and whose RHS is the initializer expression.
    pub(crate) fn parse_let_destructuring(&mut self) -> Result<Node, String> {
        let mut assign = Node::new(NodeKind::StmtAssign);
        assign.line = self.current.line as u32;
        self.advance(); // consume let/const

        self.expect(TokenKind::LParen)?;

        let mut lhs = Node::new(NodeKind::ExprArrayLiteral);
        lhs.extra_kind = "tuple".to_string();

        while self.current.kind != TokenKind::RParen
            && self.current.kind != TokenKind::Eof
        {
            if self.current.kind == TokenKind::Ident {
                let mut ident = Node::new(NodeKind::ExprIdentifier);
                ident.name = self.current.lexeme.clone();
                lhs.children.push(ident);
                self.advance();
            } else if self.current.kind == TokenKind::Comma {
                self.advance();
            } else {
                break;
            }
        }
        self.expect(TokenKind::RParen)?;

        self.expect(TokenKind::Equals)?;
        let rhs = self.parse_expr()?;
        if self.current.kind == TokenKind::Semicolon {
            self.advance();
        }

        assign.children.push(lhs);
        assign.children.push(rhs);
        Ok(assign)
    }

    /// Parse return statement
    pub(crate) fn parse_return_statement(&mut self) -> Result<Node, String> {
        let mut stmt = Node::new(NodeKind::ExprReturn);
        // The node carried no line, so every diagnostic about a return printed
        // `:?`. Eleven narrowing warnings landed that way and none of them
        // could be looked up. Captured before `advance()`, which is where the
        // `return` keyword still is.
        stmt.line = self.current.line as u32;
        self.advance(); // consume 'return'

        // Optional return value
        if self.current.kind != TokenKind::Semicolon && self.current.kind != TokenKind::RBrace {
            let expr = self.parse_expr()?;
            stmt.children.push(expr);
        }

        if self.current.kind == TokenKind::Semicolon {
            self.advance();
        }
        Ok(stmt)
    }

    /// Parse if / else if / else statement
    /// The condition of an `if`, a `while`, or an `if` expression.
    ///
    /// `body_follows` says whether a `{` block must come next. It is false for
    /// the `if` EXPRESSION, whose then-branch is an expression: `if (c) a else
    /// b` is legitimate and the paren really does close the condition there.
    /// Rewinding in that context re-read `(c) a` as one expression and killed
    /// six specs -- ops, ternary_add, types, gf16, gfternary, tf3 -- which a
    /// before/after parse of the whole corpus caught and the green test did
    /// not.
    ///
    /// Three byte-identical copies of this stood in the parser and all three
    /// carried the same defect, so the fix lives in one place.
    ///
    /// A leading `(` is NOT proof of the parenthesised form: it may be the
    /// first factor of a bare condition, as in `if (i >> j) & 1 == 1 {`
    /// (specs/ar/asp_solver.t27:154). Reading `(i >> j)` as the whole
    /// condition leaves `& 1 == 1` sitting where the body belongs, and the
    /// enclosing function dies at the brace -- which is how one real spec
    /// stopped parsing while a Lean theorem went on asserting it lowerable.
    ///
    /// The two forms are told apart by what FOLLOWS the closing paren: the
    /// body `{`, or a payload capture `|x|`. Anything else means the
    /// condition continued, so the checkpoint rewinds and the bare path
    /// re-reads it whole. Without parentheses, `Name {` would open the BODY,
    /// so struct-literal parsing is suppressed there.
    pub(crate) fn parse_condition(&mut self, body_follows: bool) -> Result<Node, String> {
        if self.current.kind == TokenKind::LParen {
            let checkpoint = self.save_state();
            self.advance();
            let c = self.parse_expr()?;
            self.expect(TokenKind::RParen)?;
            if !body_follows
                || self.current.kind == TokenKind::LBrace
                || self.current.kind == TokenKind::Pipe
            {
                return Ok(c);
            }
            self.restore_state(checkpoint);
        }
        self.no_struct_literal += 1;
        let c = self.parse_expr();
        self.no_struct_literal -= 1;
        c
    }

    pub(crate) fn parse_if_stmt(&mut self) -> Result<Node, String> {
        let mut if_node = Node::new(NodeKind::StmtIf);
        self.advance(); // consume 'if'

        // Condition, with or without parentheses. 46 specs write the Rust form
        // `if cond { ... }` and it was "Expected LParen, got Ident" -- 1,002
        // assertion clauses (W578). Without parentheses, `Name {` opens the
        // BODY, so struct-literal parsing is suppressed for the condition.
        let cond = self.parse_condition(true)?;
        if_node.children.push(cond);

        // PAYLOAD CAPTURE: `if (opt) |value| { ... }` -- Zig's optional
        // unwrap. The for-loop parser has handled `|x|` since W-something;
        // `if` never learned it, so the `|` was read as bitwise-or, its right
        // operand demanded, and the body brace arrived instead. Stored the
        // same way `for` stores its capture -- in params, not lowered -- so
        // this changes what PARSES and nothing about what is emitted.
        if self.current.kind == TokenKind::Pipe {
            self.advance(); // consume |
            while self.current.kind != TokenKind::Pipe && self.current.kind != TokenKind::Eof {
                if self.current.kind == TokenKind::Star {
                    self.advance(); // pointer capture |*x|
                }
                if self.current.kind == TokenKind::Ident {
                    if_node
                        .params
                        .push((self.current.lexeme.clone(), String::new()));
                }
                self.advance();
            }
            if self.current.kind == TokenKind::Pipe {
                self.advance(); // consume closing |
            }
        }

        // Then branch: { ... }
        if self.current.kind == TokenKind::LBrace {
            self.advance(); // consume {
            let mut then_block = Node::new(NodeKind::Module); // reuse Module as block container
            then_block.name = "then".to_string();
            while self.current.kind != TokenKind::RBrace && self.current.kind != TokenKind::Eof {
                match self.parse_body_stmt() {
                    Ok(s) => then_block.children.push(s),
                    Err(e) => {
                        return Err(format!(
                            "parse error near line {}: {}",
                            self.current.line, e
                        ))
                    }
                }
            }
            self.expect(TokenKind::RBrace)?;
            if_node.children.push(then_block);
        } else {
            // single statement: if (cond) return expr;
            let stmt = self.parse_body_stmt()?;
            let mut then_block = Node::new(NodeKind::Module);
            then_block.name = "then".to_string();
            then_block.children.push(stmt);
            if_node.children.push(then_block);
        }

        // else / else if
        if self.current.kind == TokenKind::KwElse {
            self.advance(); // consume 'else'
            if self.current.kind == TokenKind::KwIf {
                // else if -> recurse
                let else_if = self.parse_if_stmt()?;
                let mut else_block = Node::new(NodeKind::Module);
                else_block.name = "else".to_string();
                else_block.children.push(else_if);
                if_node.children.push(else_block);
            } else if self.current.kind == TokenKind::LBrace {
                self.advance(); // consume {
                let mut else_block = Node::new(NodeKind::Module);
                else_block.name = "else".to_string();
                while self.current.kind != TokenKind::RBrace && self.current.kind != TokenKind::Eof
                {
                    match self.parse_body_stmt() {
                        Ok(s) => else_block.children.push(s),
                        Err(e) => {
                            return Err(format!(
                                "parse error near line {}: {}",
                                self.current.line, e
                            ))
                        }
                    }
                }
                self.expect(TokenKind::RBrace)?;
                if_node.children.push(else_block);
            } else {
                // A BRACELESS else body: `} else` newline `x = 2;`.
                //
                // There was no arm here, so the function consumed `else` and
                // returned. The body was then parsed as the next statement of
                // the ENCLOSING block and ran unconditionally: the emitted
                // output was byte-identical to the same spec with the `else`
                // keyword deleted, in all four backends, and different from
                // the braced form. `pick(20)` returned 2 where the spec says 1.
                //
                // Nothing reported it. `parse-complete`, this project's own
                // silent-truncation detector, prints "nothing discarded" for a
                // file whose `else` has vanished.
                //
                // The then-branch has had this arm all along, twenty lines
                // above -- `// single statement: if (cond) return expr;`. Only
                // the else-branch was missing it.
                let stmt = self.parse_body_stmt()?;
                let mut else_block = Node::new(NodeKind::Module);
                else_block.name = "else".to_string();
                else_block.children.push(stmt);
                if_node.children.push(else_block);
            }
        }

        Ok(if_node)
    }

    /// Parse while statement
    pub(crate) fn parse_while_stmt(&mut self) -> Result<Node, String> {
        let mut while_node = Node::new(NodeKind::StmtWhile);
        self.advance(); // consume 'while'

        // W579: the condition may be parenthesised or not, exactly as for `if`
        // (W578). `while e > 0 {` is the Rust form and 22 specs use it. Without
        // parentheses a `Name {` opens the BODY, so struct-literal parsing is
        // suppressed while reading the condition.
        let cond = self.parse_condition(true)?;
        while_node.children.push(cond);

        // Zig's CONTINUE EXPRESSION: `while (i < n) : (i += 1) { ... }`, the
        // step that runs after every iteration. Without it the `:` arrived
        // where the body brace was expected and the fn died on "Expected
        // LBrace, got Colon".
        //
        // Parsed and attached, not discarded: dropping it would leave a loop
        // whose counter never advances, which is a WORSE outcome than refusing
        // the file -- an infinite loop that compiles is the kind of silence
        // this project keeps finding. Backends that do not know the marker
        // refuse the node; they do not quietly emit a loop missing its step.
        if self.current.kind == TokenKind::Colon {
            self.advance(); // consume :
            let step = if self.current.kind == TokenKind::LParen {
                self.advance();
                let e = self.parse_body_stmt()?;
                if self.current.kind == TokenKind::RParen {
                    self.advance();
                }
                e
            } else {
                self.parse_body_stmt()?
            };
            let mut cont = Node::new(NodeKind::Module);
            cont.name = "continue_expr".to_string();
            cont.children.push(step);
            while_node.children.push(cont);
        }

        // Body: { ... }
        self.expect(TokenKind::LBrace)?;
        let mut body_block = Node::new(NodeKind::Module);
        body_block.name = "body".to_string();
        while self.current.kind != TokenKind::RBrace && self.current.kind != TokenKind::Eof {
            match self.parse_body_stmt() {
                Ok(s) => body_block.children.push(s),
                Err(e) => {
                    return Err(format!(
                        "parse error near line {}: {}",
                        self.current.line, e
                    ))
                }
            }
        }
        self.expect(TokenKind::RBrace)?;
        while_node.children.push(body_block);

        Ok(while_node)
    }

    /// Parse for statement: for (iterable) |capture| { body }
    /// Also: for i in start..end { body }  (range for)
    /// Read an identifier that may carry hyphens: `tritype-base`.
    ///
    /// Module NAMES have accepted this since the module-declaration parser was
    /// written; `use` paths never did. `use tritype-base::Trit;` therefore read
    /// the import as `tritype`, left `-base::Trit` behind as a module-level
    /// expression statement, and that phantom reached gen-verilog as
    /// `-base_Trit;` -- a line the simulator rejects and that no diagnostic
    /// mentions, because from the parser's side nothing went wrong.
    ///
    /// Assumes `self.current` is the leading Ident and consumes it.
    pub(crate) fn read_hyphenated_ident(&mut self) -> String {
        let mut name = String::new();
        if self.current.kind != TokenKind::Ident {
            return name;
        }
        name.push_str(&self.current.lexeme);
        self.advance();
        while self.current.kind == TokenKind::Minus
            && matches!(self.peek.kind, TokenKind::Ident | TokenKind::Number)
        {
            name.push('-');
            self.advance(); // consume '-'
            name.push_str(&self.current.lexeme);
            self.advance();
        }
        name
    }

    pub(crate) fn parse_for_stmt(&mut self) -> Result<Node, String> {
        self.advance(); // consume 'for'

        // Range for: for IDENT in expr..expr { body }
        if self.current.kind == TokenKind::Ident && self.peek.kind == TokenKind::KwIn {
            let ident = self.current.lexeme.clone();
            self.advance(); // consume ident
            self.advance(); // consume 'in'
            return self.parse_for_range(ident, false);
        }

        // PARENTHESISED range for: `for (i in a..b) { body }`. `if (...)` and
        // `while (...)` both accept the parenthesised form; `for` did not, and
        // the diagnostic landed on the `(` as "Expected LBrace, got LParen" --
        // which reads as a missing body rather than a rejected spelling.
        //
        // Checkpointed rather than looked ahead: the parser holds only
        // `current` and `peek`, and Zig's capture form `for (xs) |x| { }`
        // opens with the same `(`. On anything but IDENT + `in` the state is
        // restored and that branch runs unchanged.
        if self.current.kind == TokenKind::LParen {
            let checkpoint = self.save_state();
            self.advance(); // consume '('
            if self.current.kind == TokenKind::Ident && self.peek.kind == TokenKind::KwIn {
                let ident = self.current.lexeme.clone();
                self.advance(); // consume ident
                self.advance(); // consume 'in'
                return self.parse_for_range(ident, true);
            }
            self.restore_state(checkpoint);
        }

        let mut for_node = Node::new(NodeKind::StmtFor);

        // Iterable(s) in parentheses
        self.expect(TokenKind::LParen)?;
        // Parse comma-separated iterables
        while self.current.kind != TokenKind::RParen && self.current.kind != TokenKind::Eof {
            let iter_expr = self.parse_expr()?;
            for_node.children.push(iter_expr);
            if self.current.kind == TokenKind::Comma {
                self.advance();
            }
        }
        self.expect(TokenKind::RParen)?;

        // Capture variables: |x| or |x, y| or |*x| (pointer capture)
        if self.current.kind == TokenKind::Pipe {
            self.advance(); // consume |
            while self.current.kind != TokenKind::Pipe && self.current.kind != TokenKind::Eof {
                // Skip pointer prefix *
                if self.current.kind == TokenKind::Star {
                    self.advance();
                }
                if self.current.kind == TokenKind::Ident {
                    for_node
                        .params
                        .push((self.current.lexeme.clone(), String::new()));
                    self.advance();
                } else if self.current.kind == TokenKind::Comma {
                    self.advance();
                } else {
                    // Skip unknown tokens to prevent infinite loop
                    self.advance();
                }
            }
            self.expect(TokenKind::Pipe)?;
        }

        // Body: { ... }
        self.expect(TokenKind::LBrace)?;
        let mut body_block = Node::new(NodeKind::Module);
        body_block.name = "body".to_string();
        while self.current.kind != TokenKind::RBrace && self.current.kind != TokenKind::Eof {
            match self.parse_body_stmt() {
                Ok(s) => body_block.children.push(s),
                Err(e) => {
                    return Err(format!(
                        "parse error near line {}: {}",
                        self.current.line, e
                    ))
                }
            }
        }
        self.expect(TokenKind::RBrace)?;
        for_node.children.push(body_block);

        Ok(for_node)
    }

    /// Parse range for body: start_expr .. end_expr { body }
    /// `paren` -- the caller consumed a `(` before the loop variable, so the
    /// matching `)` sits immediately before the body brace and must be eaten
    /// on BOTH paths out of this function.
    pub(crate) fn parse_for_range(&mut self, var_name: String, paren: bool) -> Result<Node, String> {
        let mut node = Node::new(NodeKind::StmtForRange);
        node.name = var_name;

        // W734: a range BOUND is not a general expression -- `parse_range_bound`
        // stops at `db` in `db.facts` and the error lands on the dot. A
        // collection needs the full expression grammar, and `..` terminates an
        // expression, so parsing an expression first serves both forms.
        // W914: the loop BODY brace is not a struct literal --
        // `for i in 0..max_iterations {` ate the body as a literal and the
        // whole fn fell. Same suppression as if/while conditions.
        self.no_struct_literal += 1;
        self.no_range += 1;
        let start = self.parse_expr();
        self.no_range -= 1;
        self.no_struct_literal -= 1;
        let start = start?;

        // W733/W734: `for x in a..b` is a RANGE; `for fact in db.facts` is a
        // loop over a COLLECTION, which five specs use and the parser answered
        // with "Expected DotDot, got Dot". The grammar simply lagged its own
        // corpus. When no `..` follows, the bound just parsed IS the iterable,
        // and the node becomes the same StmtFor the parenthesised form builds --
        // one iterable, one capture -- so no backend needs a new shape.
        if self.current.kind != TokenKind::DotDot {
            let mut coll = Node::new(NodeKind::StmtFor);
            coll.children.push(start);
            coll.name = node.name.clone();
            // Captures live in `params`, exactly as the parenthesised
            // `for (xs) |x| { ... }` form stores them.
            coll.params.push((node.name.clone(), String::new()));
            if paren {
                self.expect(TokenKind::RParen)?;
            }
            self.expect(TokenKind::LBrace)?;
            let mut body_block = Node::new(NodeKind::Module);
            body_block.name = "body".to_string();
            while self.current.kind != TokenKind::RBrace && self.current.kind != TokenKind::Eof {
                match self.parse_body_stmt() {
                    Ok(st) => body_block.children.push(st),
                    Err(e) => {
                        return Err(format!(
                            "parse error near line {}: {}",
                            self.current.line, e
                        ))
                    }
                }
            }
            self.expect(TokenKind::RBrace)?;
            coll.children.push(body_block);
            return Ok(coll);
        }

        node.children.push(start);

        self.expect(TokenKind::DotDot)?;

        // `for i in a..=b`. With `no_range` active the chain no longer eats the
        // `..`, so the inclusive `=` arrives here. Lowered to the exclusive
        // range over `b + 1`: every backend lowers `..` already and none would
        // know `..=`.
        let inclusive = self.current.kind == TokenKind::Equals;
        if inclusive {
            self.advance();
        }
        // The END bound is a full expression: `for i in 0..len(s)` is real and
        // `parse_range_bound` is deliberately restricted (it stops at `db` in
        // `db.facts`). Both suppressions apply -- `no_range` so a following
        // `..` is left alone, `no_struct_literal` because the `{` after the
        // bound opens the loop BODY, not a struct literal.
        self.no_struct_literal += 1;
        self.no_range += 1;
        let end = self.parse_expr();
        self.no_range -= 1;
        self.no_struct_literal -= 1;
        let end = end?;
        let end = if inclusive {
            let mut plus = Node::new(NodeKind::ExprBinary);
            plus.extra_op = "+".to_string();
            plus.children.push(end);
            let mut one = Node::new(NodeKind::ExprLiteral);
            one.value = "1".to_string();
            plus.children.push(one);
            plus
        } else {
            end
        };
        node.children.push(end);

        if paren {
            self.expect(TokenKind::RParen)?;
        }
        self.expect(TokenKind::LBrace)?;
        let mut body_block = Node::new(NodeKind::Module);
        body_block.name = "body".to_string();
        while self.current.kind != TokenKind::RBrace && self.current.kind != TokenKind::Eof {
            match self.parse_body_stmt() {
                Ok(s) => body_block.children.push(s),
                Err(e) => {
                    return Err(format!(
                        "parse error near line {}: {}",
                        self.current.line, e
                    ))
                }
            }
        }
        self.expect(TokenKind::RBrace)?;
        node.children.push(body_block);

        Ok(node)
    }

    pub(crate) fn parse_range_bound(&mut self) -> Result<Node, String> {
        match self.current.kind {
            TokenKind::Number => {
                let (val, num_suffix) = split_number_suffix(&self.current.lexeme);
                self.advance();
                Ok(Node {
                    kind: NodeKind::ExprLiteral,
                    value: val,
                    extra_type: num_suffix,
                    ..Default::default()
                })
            }
            TokenKind::Ident => {
                let name = self.current.lexeme.clone();
                self.advance();
                Ok(Node {
                    kind: NodeKind::ExprIdentifier,
                    name,
                    ..Default::default()
                })
            }
            _ => self.parse_expr_additive(),
        }
    }

    // ========================================================================
    // Expression parser (Pratt-style, operates on current token)
    // ========================================================================

    /// Parse a full expression
    pub(crate) fn parse_expr(&mut self) -> Result<Node, String> {
        self.parse_expr_or()
    }

    /// Parse `or` expressions
    pub(crate) fn parse_expr_or(&mut self) -> Result<Node, String> {
        let mut left = self.parse_expr_and()?;
        while self.current.kind == TokenKind::KwOr
            || (self.current.kind == TokenKind::Pipe && self.current.lexeme == "||")
        {
            self.advance();
            let right = self.parse_expr_and()?;
            left = Node {
                kind: NodeKind::ExprBinary,
                extra_op: "or".to_string(),
                children: vec![left, right],
                ..Default::default()
            };
        }
        Ok(left)
    }

    /// Parse `and` expressions
    pub(crate) fn parse_expr_and(&mut self) -> Result<Node, String> {
        let mut left = self.parse_expr_comparison()?;
        while self.current.kind == TokenKind::KwAnd
            || (self.current.kind == TokenKind::Amp && self.current.lexeme == "&&")
        {
            // W898 (0005): `given c = 1` newline `and x = f(c)` -- the greedy
            // and-loop consumed the NEXT CLAUSE as a conjunction, stopped on its
            // `=`, and the whole block fell back. Every mid-block `and` clause in
            // the corpus died this way. In clause-value mode, an `and` followed
            // by `ident =` is the next clause, not an operand: probe ahead with
            // save/restore, which the parser already uses for exactly such looks.
            if self.in_bdd_clause_value && self.current.kind == TokenKind::KwAnd {
                // W901 (0007 v2): the panel folded `given f(0x55)` +
                // `and g(0x66)` into ONE conjunction statement -- the `ident =`
                // look below only catches and-BINDINGS. In the BDD layout a
                // line-leading `and` IS a clause; a genuine operator lives on
                // the line it operates on. Break on newline-`and` too.
                if self.current.line > self.last_line {
                    break;
                }
                let look = self.save_state();
                self.advance();
                let is_clause = self.current.kind == TokenKind::Ident && {
                    let name_ok = true;
                    self.advance();
                    name_ok && self.current.kind == TokenKind::Equals
                };
                self.restore_state(look);
                if is_clause {
                    break;
                }
            }
            self.advance();
            let right = self.parse_expr_comparison()?;
            left = Node {
                kind: NodeKind::ExprBinary,
                extra_op: "and".to_string(),
                children: vec![left, right],
                ..Default::default()
            };
        }
        Ok(left)
    }

    /// Parse comparison expressions (==, !=, <, >, <=, >=)
    pub(crate) fn parse_expr_comparison(&mut self) -> Result<Node, String> {
        let mut left = self.parse_expr_bitor()?;
        // W903: `value in [-1, 0, 1]` / `x in {0, 1, 2}` -- list/set membership.
        // KwIn only ever appeared in for-loop headers, so the clause forms that
        // used it as an OPERATOR dropped their blocks. Same-line only: a `for
        // .. in` never reaches expression position, and a line-leading `in`
        // does not exist in the corpus. The brace-set RHS is parsed here
        // directly ({ is otherwise W578 territory).
        while self.in_bdd_clause_value
            && self.current.kind == TokenKind::KwIn
            && self.current.line == self.last_line
        {
            self.advance();
            let right = if self.current.kind == TokenKind::LBrace {
                let mut set = Node::new(NodeKind::ExprArrayLiteral);
                set.extra_kind = "set".to_string();
                self.advance();
                if self.current.kind != TokenKind::RBrace {
                    set.children.push(self.parse_expr_bitor()?);
                    while self.current.kind == TokenKind::Comma {
                        self.advance();
                        if self.current.kind == TokenKind::RBrace {
                            break;
                        }
                        set.children.push(self.parse_expr_bitor()?);
                    }
                }
                self.expect(TokenKind::RBrace)?;
                set
            } else {
                self.parse_expr_bitor()?
            };
            left = Node {
                kind: NodeKind::ExprBinary,
                extra_op: "in".to_string(),
                children: vec![left, right],
                ..Default::default()
            };
        }
        while matches!(
            self.current.kind,
            TokenKind::Eq
                | TokenKind::Neq
                | TokenKind::Lt
                | TokenKind::Gt
                | TokenKind::Lte
                | TokenKind::Gte
                | TokenKind::DotDot
        ) {
            // `..` is in this chain as a range operator, which makes the
            // OPEN-ENDED slice `x[a..]` unparseable: the operator is consumed,
            // a right operand is demanded, and the `]` arrives instead --
            // reported as "Unexpected token in expression: RBracket" pointing
            // at a bracket that is exactly where it belongs. Leave the `..` for
            // the slice parser when nothing can follow it.
            if self.current.kind == TokenKind::DotDot
                && matches!(self.peek.kind, TokenKind::RBracket | TokenKind::RParen)
            {
                break;
            }
            // A range BOUND must not swallow its own `..`; see `no_range`.
            if self.current.kind == TokenKind::DotDot && self.no_range > 0 {
                break;
            }
            let op = self.current.lexeme.clone();
            self.advance();
            // `a..=b` -- the INCLUSIVE range. The lexer emits `..` and then a
            // separate `=`, so the right operand parser met `=b` and answered
            // "Unexpected token in expression: Equals". 12 specs write this
            // form, one of them specs/math/constants.t27, which 259 of 746
            // specs import.
            //
            // Lowered to the EXCLUSIVE range over `b + 1` rather than carried
            // as a new operator: every backend already lowers `..`, and none
            // would know `..=`. For the integer loops this grammar has the two
            // are the same range, and the alternative is a fifth spelling that
            // four emitters must each be taught.
            let inclusive = op == ".." && self.current.kind == TokenKind::Equals;
            if inclusive {
                self.advance();
            }
            let right = self.parse_expr_bitor()?;
            let right = if inclusive {
                let mut plus = Node::new(NodeKind::ExprBinary);
                plus.extra_op = "+".to_string();
                plus.children.push(right);
                let mut one = Node::new(NodeKind::ExprLiteral);
                one.value = "1".to_string();
                plus.children.push(one);
                plus
            } else {
                right
            };
            left = Node {
                kind: NodeKind::ExprBinary,
                extra_op: op,
                children: vec![left, right],
                ..Default::default()
            };
        }
        Ok(left)
    }

    /// Parse bitwise or (|)
    pub(crate) fn parse_expr_bitor(&mut self) -> Result<Node, String> {
        let mut left = self.parse_expr_bitxor()?;
        while self.current.kind == TokenKind::Pipe && self.current.lexeme == "|" {
            let op = self.current.lexeme.clone();
            self.advance();
            let right = self.parse_expr_bitxor()?;
            left = Node {
                kind: NodeKind::ExprBinary,
                extra_op: op,
                children: vec![left, right],
                ..Default::default()
            };
        }
        Ok(left)
    }

    /// Parse bitwise xor (^)
    pub(crate) fn parse_expr_bitxor(&mut self) -> Result<Node, String> {
        let mut left = self.parse_expr_bitand()?;
        while self.current.kind == TokenKind::Caret {
            let op = self.current.lexeme.clone();
            self.advance();
            let right = self.parse_expr_bitand()?;
            left = Node {
                kind: NodeKind::ExprBinary,
                extra_op: op,
                children: vec![left, right],
                ..Default::default()
            };
        }
        Ok(left)
    }

    /// Parse bitwise and (&)
    pub(crate) fn parse_expr_bitand(&mut self) -> Result<Node, String> {
        let mut left = self.parse_expr_shift()?;
        while self.current.kind == TokenKind::Amp && self.current.lexeme == "&" {
            let op = self.current.lexeme.clone();
            self.advance();
            let right = self.parse_expr_shift()?;
            left = Node {
                kind: NodeKind::ExprBinary,
                extra_op: op,
                children: vec![left, right],
                ..Default::default()
            };
        }
        Ok(left)
    }

    /// Parse shift expressions (<<, >>)
    pub(crate) fn parse_expr_shift(&mut self) -> Result<Node, String> {
        let mut left = self.parse_expr_additive()?;
        while matches!(
            self.current.kind,
            TokenKind::ShiftLeft | TokenKind::ShiftRight
        ) {
            let op = self.current.lexeme.clone();
            self.advance();
            let right = self.parse_expr_additive()?;
            left = Node {
                kind: NodeKind::ExprBinary,
                extra_op: op,
                children: vec![left, right],
                ..Default::default()
            };
        }
        Ok(left)
    }

    /// Parse additive expressions (+, -, +%)
    pub(crate) fn parse_expr_additive(&mut self) -> Result<Node, String> {
        let mut left = self.parse_expr_multiplicative()?;
        while matches!(
            self.current.kind,
            TokenKind::Plus
                | TokenKind::Minus
                | TokenKind::PlusPercent
                | TokenKind::MinusPercent
                // W580: `++` is CONCATENATION here, not increment --
                // `return "SOP(" ++ truth_table ++ ")";`. It lexed as a token
                // and had no grammar rule, so the expression died with
                // "Unexpected token in expression: PlusPlus" (682 assertion
                // clauses across 5 specs). Zig spells concatenation `++` too,
                // so it emits unchanged.
                | TokenKind::PlusPlus
        ) {
            let op = self.current.lexeme.clone();
            self.advance();
            let right = self.parse_expr_multiplicative()?;
            left = Node {
                kind: NodeKind::ExprBinary,
                extra_op: op,
                children: vec![left, right],
                ..Default::default()
            };
        }
        Ok(left)
    }

    /// Parse multiplicative expressions (*, /, %, **, *%)
    pub(crate) fn parse_expr_multiplicative(&mut self) -> Result<Node, String> {
        let mut left = self.parse_expr_unary()?;
        while matches!(
            self.current.kind,
            TokenKind::Star
                | TokenKind::Slash
                | TokenKind::Percent
                | TokenKind::Power
                | TokenKind::StarPercent
        ) {
            let op = self.current.lexeme.clone();
            self.advance();
            let right = self.parse_expr_unary()?;
            left = Node {
                kind: NodeKind::ExprBinary,
                extra_op: op,
                children: vec![left, right],
                ..Default::default()
            };
        }
        Ok(left)
    }

    /// Parse unary expressions (-x, !x, ~x, &x)
    pub(crate) fn parse_expr_unary(&mut self) -> Result<Node, String> {
        if matches!(
            self.current.kind,
            TokenKind::Minus | TokenKind::Bang | TokenKind::Tilde | TokenKind::Amp
        ) {
            let op = self.current.lexeme.clone();
            self.advance();
            let operand = self.parse_expr_unary()?;
            return Ok(Node {
                kind: NodeKind::ExprUnary,
                extra_op: op,
                children: vec![operand],
                ..Default::default()
            });
        }
        let mut expr = self.parse_expr_postfix()?;
        // Cast operator `expr as Type`. `as` is lexed as an identifier (it is not
        // a reserved keyword), so we match on the lexeme. The target type is
        // recorded for diagnostics but the lowering keeps only the inner operand
        // (Verilog/C/Rust backends rely on width inference, not on a textual
        // cast token). Casts left-associate and bind looser than unary/postfix.
        while self.current.kind == TokenKind::Ident && self.current.lexeme == "as" {
            self.advance(); // consume `as`
            let target_type = self.parse_cast_target_type()?;
            let mut cast = Node::new(NodeKind::ExprCast);
            cast.extra_type = target_type;
            cast.children.push(expr);
            expr = cast;
        }
        Ok(expr)
    }

    /// Consume the type that follows an `as` cast, e.g. `u32`, `i8`, or an
    /// array form like `u8[4]`. Returns the textual type for diagnostics.
    /// The base type name is validated against the known scalar type set so
    /// that a typo like `x as u3` or `x as banana` is rejected at parse time
    /// instead of silently lowering to a 32-bit default.
    pub(crate) fn parse_cast_target_type(&mut self) -> Result<String, String> {
        if self.current.kind != TokenKind::Ident {
            return Err(format!(
                "expected a type after `as`, found {:?}",
                self.current.kind
            ));
        }
        let base = self.current.lexeme.clone();
        // f32/f64 are first-class elsewhere in the compiler -- TypeInfo::F32
        // exists, they are accepted as parameter and return types, and the
        // Zig/Rust/C emitters handle them -- but they were missing from this
        // cast whitelist, so `x as f32` was a parse error while `fn f(x: f32)`
        // was fine. That inconsistency blocked three IGLA specs at the parser.
        // W915 MERGE-SEMANTICS NOTE, flagged in docs/NOW.md for the owner:
        // master refuses f32/f64 casts with a truthful message (its C backend
        // emits the literal token); this branch accepted them at W830 and 38
        // corpus specs parse through them. The merge keeps the branch's
        // acceptance (removing it fails 39 specs) and DROPS W914's untracked
        // `float`/`int` aliases; master's refusal branch below stays as the
        // documented owner position for the day a backend decision lands.
        const VALID_CAST_TYPES: &[&str] = &[
            "bool", "u8", "i8", "u16", "i16", "u32", "i32", "u64", "i64", "usize",
            "f32", "f64",
        ];
        if !VALID_CAST_TYPES.contains(&base.as_str()) {
            // f32/f64 parse in DECLARATIONS, so "unknown type" would be a lie here.
            // The truth is narrower: no backend lowers float arithmetic -- the C
            // generator emits the literal token `f32`, which is not a C type, and
            // Verilog treats it as 32 plain bits. A cast that parses and then
            // produces uncompilable C would be worse than this error, which is why
            // f32/f64 are named here rather than added to the list.
            if matches!(base.as_str(), "f32" | "f64") {
                return Err(format!(
                    "cast to `{}` is not supported: the language accepts float \
                     declarations, but no backend lowers float arithmetic (the C \
                     generator emits `{}` verbatim, which is not a C type). This spec \
                     assumes a float-capable target that does not exist yet.",
                    base, base
                ));
            }
            return Err(format!(
                "unknown cast target type `{}`; expected one of {:?}",
                base, VALID_CAST_TYPES
            ));
        }
        let mut ty = base;
        self.advance();
        // Optional array suffix: `[N]`.
        if self.current.kind == TokenKind::LBracket {
            ty.push('[');
            self.advance();
            while self.current.kind != TokenKind::RBracket
                && self.current.kind != TokenKind::Eof
            {
                ty.push_str(&self.current.lexeme);
                self.advance();
            }
            if self.current.kind == TokenKind::RBracket {
                ty.push(']');
                self.advance();
            }
        }
        Ok(ty)
    }

    /// Parse postfix expressions: field access (.field), deref (.*), indexing ([i]), call (f(args))
    pub(crate) fn parse_expr_postfix(&mut self) -> Result<Node, String> {
        let mut expr = self.parse_expr_primary()?;

        loop {
            if self.current.kind == TokenKind::Dot {
                self.advance(); // consume .
                if self.current.kind == TokenKind::Star {
                    // Dereference: expr.*
                    self.advance(); // consume *
                    let mut deref = Node::new(NodeKind::ExprFieldAccess);
                    deref.name = "*".to_string();
                    deref.children.push(expr);
                    expr = deref;
                } else if self.current.kind == TokenKind::Question {
                    // W581: `expr.?` -- Zig's optional unwrap. Now that `?` is
                    // a real token it reaches here; before W581 the lexer
                    // dropped it and `x.?` silently became a field access to
                    // nothing.
                    self.advance(); // consume ?
                    let mut unwrap = Node::new(NodeKind::ExprFieldAccess);
                    unwrap.name = "?".to_string();
                    unwrap.children.push(expr);
                    expr = unwrap;
                } else if self.current.kind == TokenKind::Number {
                    // Tuple index access: expr.0 / expr.1 -- previously the dot
                    // was consumed and the index token silently DROPPED, so
                    // `two().0` parsed as `two()` (wrong value, no diagnostic).
                    let mut fa = Node::new(NodeKind::ExprFieldAccess);
                    fa.name = self.current.lexeme.clone();
                    self.advance();
                    fa.children.push(expr);
                    expr = fa;
                } else if self.current.kind == TokenKind::Ident
                    || Self::is_identifier_like(&self.current)
                {
                    // W580: a KEYWORD used as a field name. `contract.invariant`
                    // lexes `invariant` as KwInvariant, so the postfix loop saw
                    // no identifier and the expression died with "Unexpected
                    // token in expression: KwInvariant" -- 307 assertion
                    // clauses across 31 specs. After a `.` the token is a field
                    // name whatever else it might mean; the backends already
                    // escape a field that collides with a target keyword.
                    let field = self.current.lexeme.clone();
                    self.advance();
                    // Check if this is a method/field call: expr.field(args)
                    if self.current.kind == TokenKind::LParen {
                        // Method-style call: expr.field(args).
                        //
                        // The name-flattening path walks a chain of identifiers
                        // and field accesses. When the receiver is something
                        // else -- a CALL or an INDEX -- it used to stop and
                        // SILENTLY DROP it, so
                        // `ternary_gemm(a, w).len()` parsed as `len()`: no
                        // receiver, no diagnostic. 198 no-argument method calls
                        // and ~40 with arguments sit on such receivers in this
                        // corpus. Keep the receiver as a child instead.
                        if Self::is_flattenable_receiver(&expr) {
                            let full_name = Self::flatten_field_access_name(&expr, &field);
                            let call = self.parse_call_args(full_name)?;
                            expr = call;
                        } else {
                            let mut call = self.parse_call_args(field)?;
                            call.extra_kind = "method".to_string();
                            call.children.insert(0, expr);
                            expr = call;
                        }
                    } else {
                        let mut fa = Node::new(NodeKind::ExprFieldAccess);
                        fa.name = field;
                        fa.children.push(expr);
                        expr = fa;
                    }
                } else {
                    break;
                }
            } else if self.current.kind == TokenKind::Question {
                // Rust's error-propagation postfix, `f()?`. Zig spells the same
                // thing `try f()`, and the parser already has that node shape.
                self.advance();
                let mut t = Node::new(NodeKind::ExprUnary);
                t.extra_op = "try ".to_string();
                t.children.push(expr);
                expr = t;
            } else if self.current.kind == TokenKind::LBracket {
                self.advance(); // consume [
                let index = self.parse_expr()?;
                // W605: `x[a:b]` -- a slice. 33 sites in code across five
                // specs, every one of them in IGLA CODER, and it is what
                // `eval.t27` fails on at line 1394 (`stdout[0:5]`). Zig spells
                // it `x[a..b]`, so the only difference is the separator.
                //
                // The corpus ALSO contains 78 `[7:0]` bit-ranges -- Verilog,
                // inside string literals -- which are not slices and are not
                // reached here, because a string literal is one token.
                // Zig spells the same slice `x[a..b]`, and also has an
                // OPEN-ENDED form `x[a..]` with no end index -- which is what
                // `for (ident[1..]) |c|` uses in the lexer's own spec. Without
                // it the `..` was consumed as a binary operator, the end
                // operand was demanded, and the parser reported "Unexpected
                // token in expression: RBracket" pointing at the `]`.
                //
                // The open form gets its own marker rather than a synthesised
                // end. A backend that has never heard of it then refuses on a
                // node it does not recognise, instead of lowering a bounded
                // slice whose bound nobody wrote.
                if self.current.kind == TokenKind::Colon
                    || self.current.kind == TokenKind::DotDot
                {
                    self.advance(); // consume : or ..
                    let open = self.current.kind == TokenKind::RBracket;
                    let end = if open { None } else { Some(self.parse_expr()?) };
                    self.expect(TokenKind::RBracket)?;
                    let mut slice_node = Node::new(NodeKind::ExprIndex);
                    slice_node.extra_op =
                        if open { "slice_open" } else { "slice" }.to_string();
                    slice_node.children.push(expr);
                    slice_node.children.push(index);
                    if let Some(e) = end {
                        slice_node.children.push(e);
                    }
                    expr = slice_node;
                    continue;
                }
                self.expect(TokenKind::RBracket)?;
                let mut idx_node = Node::new(NodeKind::ExprIndex);
                idx_node.children.push(expr);
                idx_node.children.push(index);
                expr = idx_node;
            } else if self.current.kind == TokenKind::LBrace
                && self.no_struct_literal == 0
                && expr.kind == NodeKind::ExprCall
            {
                // `Type(args){}` -- a call that RETURNS a type, initialised on
                // the spot: `GeneralPurposeAllocator(.{}){}`. The call itself is
                // built in primary, so this has to live in the postfix chain to
                // see it; putting it beside the expression-call branch missed,
                // because `ident(...)` never reaches that branch.
                //
                // Two guards, both load-bearing. `no_struct_literal` is the
                // same counter that stops `if cond {` being read as a struct
                // literal -- inside a paren-less condition this brace opens the
                // BODY. And the left side must already BE a call: a bare
                // `name {` is a struct literal or a block and is not this.
                let mut init = String::new();
                let mut depth = 0i32;
                let mut seen = false;
                while self.current.kind != TokenKind::Eof {
                    match self.current.kind {
                        TokenKind::LBrace => {
                            depth += 1;
                            seen = true;
                        }
                        TokenKind::RBrace => depth -= 1,
                        _ => {}
                    }
                    if !init.is_empty() {
                        init.push(' ');
                    }
                    init.push_str(&self.current.lexeme);
                    self.advance();
                    if seen && depth == 0 {
                        break;
                    }
                }
                expr.value = init;
            } else if self.current.kind == TokenKind::LParen {
                // A call on an ARBITRARY expression. The comment this replaces
                // said it "shouldn't normally happen", and `func.?(a, b)` in
                // specs/jit/jit.t27 is exactly it: the optional is unwrapped by
                // the branch above, and the call on the result arrived here and
                // was left unconsumed -- so the statement parser met a bare
                // `(` and reported "unexpected token after expression
                // statement: LParen", pointing past the construct rather than
                // at it.
                self.advance(); // consume (
                let mut call = Node::new(NodeKind::ExprCall);
                call.children.push(expr);
                call.extra_op = "callee_expr".to_string();
                while self.current.kind != TokenKind::RParen
                    && self.current.kind != TokenKind::Eof
                {
                    call.children.push(self.parse_expr()?);
                    if self.current.kind == TokenKind::Comma {
                        self.advance();
                    }
                }
                self.expect(TokenKind::RParen)?;
                expr = call;
            } else {
                break;
            }
        }

        Ok(expr)
    }

    /// Flatten a chain of ExprFieldAccess nodes into a dotted name
    /// e.g. ExprFieldAccess("expectEqual", ExprFieldAccess("testing", ExprIdentifier("std")))
    /// becomes "std.testing.expectEqual"
    /// A token whose lexeme reads as an identifier -- true for every keyword.
    /// Used where the grammar guarantees a name, such as immediately after `.`.
    pub(crate) fn is_identifier_like(t: &Token) -> bool {
        let mut cs = t.lexeme.chars();
        match cs.next() {
            Some(c) if c.is_ascii_alphabetic() || c == '_' => {
                cs.all(|c| c.is_ascii_alphanumeric() || c == '_')
            }
            _ => false,
        }
    }

    /// Whether a receiver is a pure chain of identifiers and field accesses,
    /// and can therefore be folded into a dotted callee NAME without losing
    /// anything. A call or an index in the chain cannot.
    pub(crate) fn is_flattenable_receiver(expr: &Node) -> bool {
        let mut current = expr;
        loop {
            match current.kind {
                NodeKind::ExprIdentifier => return true,
                NodeKind::ExprFieldAccess => {
                    if current.children.is_empty() {
                        return true;
                    }
                    current = &current.children[0];
                }
                _ => return false,
            }
        }
    }

    pub(crate) fn flatten_field_access_name(expr: &Node, trailing_field: &str) -> String {
        let mut parts = vec![trailing_field.to_string()];
        let mut current = expr;
        loop {
            match current.kind {
                NodeKind::ExprFieldAccess => {
                    parts.push(current.name.clone());
                    if !current.children.is_empty() {
                        current = &current.children[0];
                    } else {
                        break;
                    }
                }
                NodeKind::ExprIdentifier => {
                    parts.push(current.name.clone());
                    break;
                }
                _ => break,
            }
        }
        parts.reverse();
        parts.join(".")
    }

    /// Parse primary expressions
    pub(crate) fn parse_expr_primary(&mut self) -> Result<Node, String> {
        // W906 (0013): `var` as a NAME inside clause values -- the binding
        // `given var = 5` lowers, but `then var == 5` died on KwVar in operand
        // position. In clause-value mode only, a var/const keyword NOT opening
        // a declaration (no `Ident =`/`Ident :` after it) reads as an
        // identifier.
        // W907 (0014): inline lambda in clause values -- `fn(x) x >= 0.0` as
        // a call argument in a then-clause felled its whole block (convicted
        // by replacing it with a named predicate). Represented WITHOUT a new
        // node kind: ExprCall named "fn", parameters joined in extra_field,
        // single-expression body as the only child -- backends that meet it
        // see an ordinary call node.
        if self.in_bdd_clause_value
            && self.current.kind == TokenKind::KwFn
            && self.peek.kind == TokenKind::LParen
        {
            self.advance(); // fn
            self.advance(); // (
            let mut params: Vec<String> = Vec::new();
            while self.current.kind == TokenKind::Ident {
                params.push(self.current.lexeme.clone());
                self.advance();
                if self.current.kind == TokenKind::Comma {
                    self.advance();
                }
            }
            self.expect(TokenKind::RParen)?;
            let body = self.parse_expr()?;
            let mut node = Node::new(NodeKind::ExprCall);
            node.name = "fn".to_string();
            node.extra_field = params.join(", ");
            node.children.push(body);
            return Ok(node);
        }
        if matches!(
            self.current.kind,
            TokenKind::KwVar | TokenKind::KwConst | TokenKind::KwModule
        ) && !(self.peek.kind == TokenKind::Ident)
        {
            // W914: fall THROUGH as an identifier -- the Ident arm below owns
            // calls/fields/indexing, and an early return here stranded
            // `module(name).exists` at its `(`.
            self.current.kind = TokenKind::Ident;
        }
        match self.current.kind {
            // Number literal
            TokenKind::Number => {
                let (val, num_suffix) = split_number_suffix(&self.current.lexeme);
                self.advance();
                Ok(Node {
                    kind: NodeKind::ExprLiteral,
                    value: val,
                    extra_type: num_suffix,
                    ..Default::default()
                })
            }

            // Character literal
            TokenKind::CharLiteral => {
                let val = self.current.lexeme.clone();
                self.advance();
                Ok(Node {
                    kind: NodeKind::ExprLiteral,
                    value: format!("'{}'", val),
                    ..Default::default()
                })
            }

            // String literal
            TokenKind::String => {
                let val = self.current.lexeme.clone();
                self.advance();
                Ok(Node {
                    kind: NodeKind::ExprLiteral,
                    value: val,
                    extra_kind: "string".to_string(),
                    ..Default::default()
                })
            }

            // W577: an unterminated literal carries the rest of the file as its
            // lexeme. Accepting it as a value is how `const S = "oops` absorbed
            // every declaration after it and still reported success.
            TokenKind::UnterminatedString => Err(format!(
                "unterminated string literal opened at line {}:{}",
                self.current.line, self.current.col
            )),

            // Boolean literals
            TokenKind::KwTrue => {
                self.advance();
                Ok(Node {
                    kind: NodeKind::ExprLiteral,
                    value: "true".to_string(),
                    ..Default::default()
                })
            }
            TokenKind::KwFalse => {
                self.advance();
                Ok(Node {
                    kind: NodeKind::ExprLiteral,
                    value: "false".to_string(),
                    ..Default::default()
                })
            }

            // Enum value: .variant
            TokenKind::Dot => {
                self.advance(); // consume .
                if self.current.kind == TokenKind::LBrace {
                    return self.parse_anon_braced();
                }
                // An enum-value shorthand whose name is a KEYWORD: `.use`,
                // `.const`, `.data`. The lexer classifies those as keywords,
                // so requiring Ident here rejected them -- and a language
                // whose own token names are keywords will keep producing this.
                // Same predicate the struct-literal parser already uses for a
                // keyword FIELD LABEL (W906): any word-shaped token in a
                // position where only a name can appear is a name.
                let word_shaped = !self.current.lexeme.is_empty()
                    && self
                        .current
                        .lexeme
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '_');
                if self.current.kind == TokenKind::Ident || word_shaped {
                    let name = self.current.lexeme.clone();
                    self.advance();
                    Ok(Node {
                        kind: NodeKind::ExprEnumValue,
                        name,
                        ..Default::default()
                    })
                } else {
                    Err(format!(
                        "Expected identifier after '.', got {:?}",
                        self.current.kind
                    ))
                }
            }

            // Identifier, function call, @builtin call, or struct literal
            TokenKind::Ident => {
                let mut name = self.current.lexeme.clone();
                self.advance();

                // Handle namespace-qualified names: lexer::next_token
                while self.current.kind == TokenKind::Colon {
                    // Check for :: (two colons)
                    if self.peek.kind == TokenKind::Colon {
                        name.push_str("::");
                        self.advance(); // consume first :
                        self.advance(); // consume second :
                        if self.current.kind == TokenKind::Ident {
                            name.push_str(&self.current.lexeme);
                            self.advance();
                        }
                    } else {
                        break;
                    }
                }

                // Check for struct literal: Name{ .field = expr, ... }
                if self.current.kind == TokenKind::LBrace && self.no_struct_literal == 0 {
                    return self.parse_struct_literal(name);
                }

                // Check for function call: name(args) or namespace::func(args)
                if self.current.kind == TokenKind::LParen {
                    return self.parse_call_args(name);
                }

                Ok(Node {
                    kind: NodeKind::ExprIdentifier,
                    name,
                    ..Default::default()
                })
            }

            // Parenthesized expression or tuple literal
            TokenKind::LParen => {
                self.advance(); // consume (
                let inner = self.parse_expr()?;
                if self.current.kind == TokenKind::Comma {
                    // Tuple literal `(e0, e1, ...)`. Without this the parser
                    // errored on the comma and the enclosing expression (e.g. a
                    // tuple `return`) was dropped.
                    let mut elems = vec![inner];
                    while self.current.kind == TokenKind::Comma {
                        self.advance(); // consume ,
                        if self.current.kind == TokenKind::RParen {
                            break; // trailing comma
                        }
                        elems.push(self.parse_expr()?);
                    }
                    self.expect(TokenKind::RParen)?;
                    Ok(Node {
                        kind: NodeKind::ExprTuple,
                        children: elems,
                        ..Default::default()
                    })
                } else {
                    self.expect(TokenKind::RParen)?;
                    Ok(inner)
                }
            }

            // if expression: if (cond) expr else expr
            TokenKind::KwIf => self.parse_if_expr(),

            // switch expression: switch (val) { ... }
            TokenKind::KwSwitch => self.parse_switch_expr(),

            // try expression (skip 'try' and parse inner)
            TokenKind::KwTry => {
                self.advance(); // consume 'try'
                let inner = self.parse_expr_postfix()?;
                Ok(Node {
                    kind: NodeKind::ExprUnary,
                    extra_op: "try ".to_string(),
                    children: vec![inner],
                    ..Default::default()
                })
            }

            // Array literal: [_]Type{ values } or [N]Type{ values }.
            // A BARE list (`[a, b, c]`) is tried first: `parse_array_literal`
            // captures its elements as raw TEXT, so a struct-literal element
            // reached the backend unlowered -- `TernaryWeight{code:0}` instead
            // of `TernaryWeight{ .code = 0 }`. Parsing the elements as
            // expressions lowers them like any other.
            TokenKind::LBracket => {
                let save = self.save_state();
                if let Some(bare) = self.parse_bare_array_literal() {
                    Ok(bare)
                } else {
                    self.restore_state(save);
                    self.parse_array_literal()
                }
            }

            _ => Err(format!(
                "Unexpected token in expression: {:?} ('{}') at line {}:{}",
                self.current.kind, self.current.lexeme, self.current.line, self.current.col
            )),
        }
    }

    /// Parse function/builtin call arguments: name(arg1, arg2, ...)
    pub(crate) fn parse_call_args(&mut self, name: String) -> Result<Node, String> {
        // W574: call nodes carried no line, so a diagnostic about a call site
        // could only say which FILE it was in.
        let line = self.current.line as u32;
        self.advance(); // consume (
        let mut call = Node::new(NodeKind::ExprCall);
        call.name = name;
        call.line = line;

        while self.current.kind != TokenKind::RParen && self.current.kind != TokenKind::Eof {
            let arg = self.parse_expr()?;
            call.children.push(arg);
            if self.current.kind == TokenKind::Comma {
                self.advance();
            }
        }
        self.expect(TokenKind::RParen)?;
        Ok(call)
    }

    /// Parse the anonymous braced literal `.{ ... }` -- Zig's anonymous struct
    /// and its tuple, which share one spelling:
    ///
    /// ```text
    /// .{}                       empty
    /// .{ a, b }                 positional tuple
    /// .{ .field = a, ... }      named anonymous struct
    /// ```
    ///
    /// Primary-expression position understood `.Variant` and nothing else, so
    /// every spec using this form died at its first occurrence: seven of them,
    /// including the lexer's own `return .{ value, buf[0..i] }`. They had been
    /// failing on master since 9 August without anything reporting it, because
    /// the compile-debt ledger that would have named them was measured on a
    /// branch whose compiler predated the change that broke them.
    ///
    /// The two shapes are separated by the token after `{`. A named field opens
    /// with `.`, and a positional element cannot -- except for a bare enum
    /// value, `.{ .Variant, x }`, where the two are genuinely ambiguous at two
    /// tokens of lookahead and this parser has no third and no backtracking.
    /// That shape is therefore read as a struct literal and rejected by the
    /// closing `expect(RBrace)` with a parse error naming the position. Loud is
    /// the requirement here: a silently wrong parse of a literal would emit
    /// wrong code for every backend, which is worse than not compiling.
    pub(crate) fn parse_anon_braced(&mut self) -> Result<Node, String> {
        // Positioned on `{`; `peek` is the first token inside it.
        if self.peek.kind == TokenKind::Dot {
            // `parse_struct_literal` consumes the brace itself and handles the
            // `.field = expr` loop. An empty name is what makes it anonymous --
            // the Zig emitter writes the leading `.` when the name is empty.
            return self.parse_struct_literal(String::new());
        }
        self.advance(); // consume {
        let mut tup = Node::new(NodeKind::ExprTuple);
        while self.current.kind != TokenKind::RBrace && self.current.kind != TokenKind::Eof {
            tup.children.push(self.parse_expr()?);
            if self.current.kind == TokenKind::Comma {
                self.advance();
            }
        }
        self.expect(TokenKind::RBrace)?;
        Ok(tup)
    }

    /// Parse struct literal: Name{ .field = expr, ... }
    pub(crate) fn parse_struct_literal(&mut self, name: String) -> Result<Node, String> {
        self.advance(); // consume {
        let mut lit = Node::new(NodeKind::ExprStructLit);
        lit.name = name;

        while self.current.kind != TokenKind::RBrace && self.current.kind != TokenKind::Eof {
            // Expect .field = expr  OR  field = expr (dot-prefix optional)
            let field_name;
            if self.current.kind == TokenKind::Dot {
                self.advance(); // consume .
                field_name = if self.current.kind == TokenKind::Ident {
                    let n = self.current.lexeme.clone();
                    self.advance();
                    n
                } else {
                    String::new()
                };
            } else if self.current.kind == TokenKind::Ident
                || (self.current.lexeme.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                    && !self.current.lexeme.is_empty()
                    && (self.peek.kind == TokenKind::Equals || self.peek.kind == TokenKind::Colon))
            {
                // Allow field = expr without dot prefix.
                // W906 (0013): a KEYWORD as a field label -- `Contract { ...,
                // invariant: "..." }` -- broke out of this loop and the whole
                // block fell. Any word-shaped token followed by `=`/`:` is a
                // field label here; `invariant` the keyword never appears in
                // that position otherwise.
                let n = self.current.lexeme.clone();
                if self.peek.kind == TokenKind::Equals || self.peek.kind == TokenKind::Colon {
                    field_name = n;
                    self.advance(); // consume field name
                } else {
                    break;
                }
            } else {
                break;
            }

            if self.current.kind == TokenKind::Equals || self.current.kind == TokenKind::Colon {
                self.advance(); // consume = or :
            }

            let val = self.parse_expr()?;
            let mut field = Node::new(NodeKind::ExprFieldAccess);
            field.name = field_name;
            field.children.push(val);
            lit.children.push(field);

            if self.current.kind == TokenKind::Comma {
                self.advance();
            }
        }
        self.expect(TokenKind::RBrace)?;
        Ok(lit)
    }

    /// W568: parse a BARE bracketed element list -- `[1, 2, 3]`, the spelling
    /// 11 specs use for a typed const initializer:
    ///
    /// ```text
    /// const COPTIC_ALPHABET : [27]u32 = [0x03B1, 0x03B2, ...]
    /// ```
    ///
    /// `parse_array_literal` only understands `[N]T{ ... }`, so this shape
    /// produced a childless node and the caller's text fallback ran to the next
    /// semicolon -- which, in a newline-terminated language, is end of file.
    ///
    /// Returns `None` for everything else, leaving it to the caller's
    /// checkpoint: the slice type `[]T`, the dimension `[N]`, the type alias
    /// `[N]T`, and the literal form `[N]T{ ... }` all bail out here.
    pub(crate) fn parse_bare_array_literal(&mut self) -> Option<Node> {
        if self.current.kind != TokenKind::LBracket {
            return None;
        }

        // Cheap structural rejection BEFORE any scanning. A bare list needs at
        // least two elements, so `[` followed by one token and then `]` is a
        // dimension (`[5]Pt`, `[_]u8`) and cannot be one.
        //
        // This guard is what keeps the pass linear. Without it, every level of
        // `[5][2][2]...Pt{...}` scanned its entire subtree into a String before
        // rejecting it, and the corpus's 16-deep benchmark specs went from
        // seconds to minutes.
        if self.peek.kind == TokenKind::RBracket {
            // `[` `]` with nothing after it that could be an element TYPE is
            // an empty LIST, not a slice type. A slice type always names what
            // it is a slice OF -- `[]u8`, `[][]Pt` -- so a bracket pair
            // followed by `;`, `,` or `)` can only be a value.
            //
            // 227 specs write `pub const SKILLS : [0]str = [];` and the
            // literal passed through to the output verbatim. Zig rejects it
            // ("expected type expression, found ';'"), and on 2026-09-17 that
            // single shape accounted for 227 of the 656 specs in the corpus
            // that do not compile -- 35% of every compile failure, from four
            // characters.
            let entry = self.save_state();
            self.advance(); // consume [
            self.advance(); // consume ]
            let is_slice_type =
                matches!(self.current.kind, TokenKind::Ident | TokenKind::LBracket);
            self.restore_state(entry);
            if is_slice_type {
                return None;
            }
            let node = Node::new(NodeKind::ExprArrayLiteral);
            self.advance(); // consume [
            self.advance(); // consume ]
            return Some(node);
        }

        // Collect the element TEXT. The Zig emitter reads children, but the
        // Verilog emitter reads `extra_size`, and returning a node with
        // children alone made it print an empty element list where it used to
        // print `[c00,c01,c10,c11]`. Both representations are populated.
        let entry = self.save_state();
        let raw_elements = {
            self.advance(); // consume [
            let mut text = String::new();
            let mut depth = 0i32;
            while !(self.current.kind == TokenKind::RBracket && depth == 0)
                && self.current.kind != TokenKind::Eof
            {
                match self.current.kind {
                    TokenKind::LBracket => depth += 1,
                    TokenKind::RBracket => depth -= 1,
                    _ => {}
                }
                text.push_str(&self.current.lexeme);
                self.advance();
            }
            text
        };
        self.restore_state(entry);

        self.advance(); // consume [
        if self.current.kind == TokenKind::RBracket {
            return None; // `[]T` -- a slice type, not a list
        }

        let mut node = Node::new(NodeKind::ExprArrayLiteral);
        node.extra_size = raw_elements.trim().trim_end_matches(',').to_string();
        loop {
            node.children.push(self.parse_expr().ok()?);
            if self.current.kind != TokenKind::Comma {
                break;
            }
            self.advance(); // consume ,
            if self.current.kind == TokenKind::RBracket {
                break; // trailing comma
            }
        }
        if self.current.kind != TokenKind::RBracket {
            return None;
        }
        let close_line = self.current.line;
        self.advance(); // consume ]

        // A type name or another dimension after the bracket means this was
        // `[N]T` / `[N][M]T`, not a list of values -- but only when it is on
        // the SAME LINE as the closing bracket. Without that test, a clause
        // like
        //
        //     given a = [1, 2, 3]
        //     then a.len() == 3
        //
        // saw the `then` on the next line as a type name, rejected the literal,
        // and the whole test block fell back to being discarded.
        if self.current.line == close_line
            && matches!(self.current.kind, TokenKind::Ident | TokenKind::LBracket)
        {
            return None;
        }
        // A single element is normally indistinguishable from an array
        // DIMENSION (`[SIZE]`, `[4]`), so it is left to the existing path --
        // unless the element is plainly not one. `[cast_i8(42)]` is a list;
        // without this, its contents stayed raw TEXT and the calls inside were
        // never lowered ("use of undeclared identifier 'cast_i8'" from inside
        // an emitted `.{ cast_i8(42) }`).
        if node.children.len() < 2 {
            let sole_is_a_dimension = node
                .children
                .first()
                .map(|c| {
                    // A dimension is an integer or a named constant -- `[4]u8`,
                    // `[SIZE]u8` -- and never a STRING. No type is written
                    // `["tri/gen"]`, so a sole string element settles a case
                    // that is otherwise genuinely ambiguous.
                    //
                    // 151 single-element literals in the corpus hold a string,
                    // and every one of them passed through to the output
                    // verbatim: `pub const TOOLS: [1]str = ["tri/gen"];`, which
                    // Zig rejects. An integer or bare identifier stays
                    // ambiguous and is still left to the existing path.
                    if c.kind == NodeKind::ExprLiteral && c.extra_kind == "string" {
                        return false;
                    }
                    matches!(
                        c.kind,
                        NodeKind::ExprLiteral | NodeKind::ExprIdentifier
                    )
                })
                .unwrap_or(true);
            if sole_is_a_dimension {
                return None;
            }
        }
        Some(node)
    }

    /// Parse array literal: [_]Type{ values }, [N]Type{ values }, or
    /// [N][M]Type{ values } (multi-dimensional). W527: consumes all leading
    /// bracket dimensions and the element type before the brace.
    pub(crate) fn parse_array_literal(&mut self) -> Result<Node, String> {
        let mut node = Node::new(NodeKind::ExprArrayLiteral);
        self.advance(); // consume first '['

        let mut dims: Vec<String> = Vec::new();
        let mut rbracket_line = self.current.line;
        loop {
            // Collect the contents of the current bracket pair.
            if self.current.kind == TokenKind::RBracket {
                dims.push(String::new());
                rbracket_line = self.current.line;
                self.advance();
            } else {
                let mut bracket_content = String::new();
                // Depth-count nested brackets: an element like `array[1]`
                // used to cut the capture at ITS closing bracket, truncating
                // the literal's element text (t27#1940).
                let mut depth: i32 = 0;
                while !(self.current.kind == TokenKind::RBracket && depth == 0)
                    && self.current.kind != TokenKind::Eof
                {
                    match self.current.kind {
                        TokenKind::LBracket => depth += 1,
                        TokenKind::RBracket => depth -= 1,
                        _ => {}
                    }
                    bracket_content.push_str(&self.current.lexeme);
                    self.advance();
                }
                dims.push(bracket_content.trim().to_string());
                rbracket_line = self.current.line;
                self.expect(TokenKind::RBracket)?;
            }
            // Another leading bracket -> multi-dimensional literal.
            if self.current.kind == TokenKind::LBracket {
                self.advance(); // consume next '['
            } else {
                break;
            }
        }
        node.extra_size = dims.join("][");

        // W900 (0006): an Ident here was consumed as the element type
        // UNCONDITIONALLY, so `given params = [1.0]` followed by
        // `when result = ...` ate the clause keyword `when` as a "type" and
        // the whole block fell back. The Zig typed form is only real when an
        // initialiser brace follows -- `[3]u8{1, 2, 3}`, `[]T{}` -- so look
        // one token past the Ident and take it as a type ONLY then. (`and`
        // clauses survived this all along because KwAnd is not an Ident --
        // which is why 0005's fix made the bug look like a struct-literal
        // problem one clause earlier.)
        // W900 panel: in clause-value mode a clause KEYWORD is never an
        // element type, on either line. Without this, `given xs = [1] then
        // {1} == xs` forged the brace test -- `then` became the "type",
        // `{1}` its initialiser, and the assertion vanished under a green
        // "nothing discarded"; the same-line arm ate one-line
        // `given xs = [1, 2] then ...` pairs the same way.
        let clause_kw = self.in_bdd_clause_value
            && matches!(
                self.current.lexeme.as_str(),
                "given" | "when" | "then" | "assert" | "and"
            );
        if self.current.kind == TokenKind::Ident && !clause_kw {
            // Same line as the `]`: the legacy reading stands -- the corpus
            // holds same-line shapes (`[_]provider-schema::ToolCall{}`) whose
            // parse, however odd, predates this rung. A DIFFERENT line means
            // the Ident is the next clause's keyword unless an initialiser
            // brace proves otherwise.
            if self.current.line == rbracket_line {
                node.extra_type = self.current.lexeme.clone();
                self.advance();
            } else {
                let look = self.save_state();
                let ty = self.current.lexeme.clone();
                self.advance();
                if self.current.kind == TokenKind::LBrace {
                    node.extra_type = ty;
                } else {
                    self.restore_state(look);
                }
            }
        }

        if self.current.kind == TokenKind::LBrace {
            self.advance();
            if self.current.kind != TokenKind::RBrace {
                let elem = self.parse_expr()?;
                node.children.push(elem);
                while self.current.kind == TokenKind::Comma {
                    self.advance();
                    if self.current.kind == TokenKind::RBrace {
                        break;
                    }
                    let elem = self.parse_expr()?;
                    node.children.push(elem);
                }
            }
            self.expect(TokenKind::RBrace)?;
        }

        if self.current.kind == TokenKind::Power {
            self.advance();
            let count = self.parse_expr()?;
            let mut repeat_node = Node::new(NodeKind::ExprBinary);
            repeat_node.extra_op = "**".to_string();
            repeat_node.children.push(node);
            repeat_node.children.push(count);
            return Ok(repeat_node);
        }

        Ok(node)
    }

    /// A branch of an `if` used as an EXPRESSION.
    ///
    /// W578: the corpus writes the branches braced --
    /// `let x = if (c) { a } else { b };` -- and `parse_expr` has no rule for a
    /// `{` in expression position, so this was
    /// "Unexpected token in expression: LBrace". It is the largest single class
    /// of parse failure in the corpus: **29 specs, 4,465 assertion clauses**,
    /// measured in W549 and untouched since.
    ///
    /// A brace holding exactly ONE expression is that expression; Zig spells
    /// the same thing `if (c) a else b`. Anything else -- statements, several
    /// expressions, an empty block -- restores the checkpoint and falls back to
    /// the original path, so a shape this cannot model still parses the way it
    /// did before.
    pub(crate) fn parse_branch_value(&mut self) -> Result<Node, String> {
        if self.current.kind != TokenKind::LBrace {
            return self.parse_expr();
        }
        let checkpoint = self.save_state();
        self.advance(); // consume {
        if self.current.kind == TokenKind::RBrace {
            self.restore_state(checkpoint);
            return self.parse_expr();
        }
        match self.parse_expr() {
            Ok(inner) if self.current.kind == TokenKind::RBrace => {
                self.advance(); // consume }
                Ok(inner)
            }
            _ => {
                self.restore_state(checkpoint);
                self.parse_expr()
            }
        }
    }

    pub(crate) fn parse_if_expr(&mut self) -> Result<Node, String> {
        self.advance(); // consume 'if'

        // Condition, with or without parentheses -- the same rule
        // `parse_if_stmt` was given in W578, applied to expression position,
        // which was left behind. 14 specs still failed with the identical
        // "Expected LParen, got Ident" the comment up there says was fixed,
        // so a reader who greps that diagnostic finds a note claiming the
        // opposite of what the code does.
        //
        // Without parentheses, `Name {` opens the THEN branch, so
        // struct-literal parsing is suppressed for the condition exactly as
        // it is for the statement form.
        let cond = self.parse_condition(false)?;

        // Then expression
        let then_expr = self.parse_branch_value()?;

        // else expression
        let mut if_node = Node::new(NodeKind::ExprIf);
        if_node.children.push(cond);
        if_node.children.push(then_expr);

        if self.current.kind == TokenKind::KwElse {
            self.advance(); // consume 'else'
            let else_expr = self.parse_branch_value()?;
            if_node.children.push(else_expr);
        }

        Ok(if_node)
    }

    /// Parse switch expression: switch (val) { .arm => expr, ... }
    pub(crate) fn parse_switch_expr(&mut self) -> Result<Node, String> {
        self.advance(); // consume 'switch'

        // Value in parentheses
        self.expect(TokenKind::LParen)?;
        let val = self.parse_expr()?;
        self.expect(TokenKind::RParen)?;

        self.expect(TokenKind::LBrace)?;

        let mut sw = Node::new(NodeKind::ExprSwitch);
        sw.children.push(val);

        while self.current.kind != TokenKind::RBrace && self.current.kind != TokenKind::Eof {
            let mut arm = Node::new(NodeKind::ConstDecl);

            // Pattern
            if self.current.kind == TokenKind::Dot {
                self.advance(); // consume .
                if self.current.kind == TokenKind::Ident {
                    arm.name = self.current.lexeme.clone();
                    self.advance();
                }
            } else if self.current.kind == TokenKind::KwElse {
                arm.name = "else".to_string();
                self.advance();
            } else if self.current.kind == TokenKind::Minus {
                // Negative number pattern: -1, -2, etc.
                arm.name = "-".to_string();
                self.advance(); // consume -
                if self.current.kind == TokenKind::Number {
                    arm.name.push_str(&self.current.lexeme);
                    self.advance();
                }
            } else if self.current.kind == TokenKind::CharLiteral {
                arm.name = format!("'{}'", self.current.lexeme);
                self.advance();
            } else if self.current.kind == TokenKind::Ident
                || self.current.kind == TokenKind::Number
            {
                arm.name = self.current.lexeme.clone();
                self.advance();
            } else {
                break;
            }

            // =>
            if self.current.kind == TokenKind::FatArrow {
                self.advance();
            }

            // Arm expression
            let arm_expr = self.parse_expr()?;
            arm.children.push(arm_expr);

            if self.current.kind == TokenKind::Comma {
                self.advance();
            }

            sw.children.push(arm);
        }

        self.expect(TokenKind::RBrace)?;
        Ok(sw)
    }

    pub(crate) fn parse_enum_decl(&mut self, is_pub: bool) -> Result<Node, String> {
        let mut decl = Node::new(NodeKind::EnumDecl);
        decl.line = self.current.line as u32;
        decl.extra_pub = is_pub;

        self.advance(); // consume 'enum'

        if self.current.kind == TokenKind::Ident {
            decl.name = self.current.lexeme.clone();
            self.advance();
        }

        if self.current.kind == TokenKind::LParen {
            self.advance(); // consume (
            while self.current.kind != TokenKind::RParen && self.current.kind != TokenKind::Eof {
                self.advance();
            }
            self.expect(TokenKind::RParen)?;
        }

        self.expect(TokenKind::LBrace)?;
        self.parse_enum_body(&mut decl)?;
        self.expect(TokenKind::RBrace)?;
        Ok(decl)
    }

    pub(crate) fn parse_struct_decl(&mut self, is_pub: bool) -> Result<Node, String> {
        let mut decl = Node::new(NodeKind::StructDecl);
        decl.line = self.current.line as u32;
        decl.extra_pub = is_pub;

        self.advance(); // consume 'struct'

        if self.current.kind == TokenKind::Ident {
            decl.name = self.current.lexeme.clone();
            self.advance();
        }

        self.expect(TokenKind::LBrace)?;
        self.parse_struct_body(&mut decl)?;
        self.expect(TokenKind::RBrace)?;
        Ok(decl)
    }

    pub(crate) fn parse_block_name(&mut self) -> String {
        // Block names can be string literals ("name") or bare identifiers (name_with_underscores)
        if self.current.kind == TokenKind::String || self.current.kind == TokenKind::Ident {
            let name = self.current.lexeme.clone();
            self.advance();
            // Handle hyphenated names like "some-name"
            let mut full_name = name;
            while self.current.kind == TokenKind::Minus {
                full_name.push('-');
                self.advance();
                if self.current.kind == TokenKind::Ident {
                    full_name.push_str(&self.current.lexeme);
                    self.advance();
                }
            }
            full_name
        } else {
            String::new()
        }
    }

    pub(crate) fn parse_test_block(&mut self) -> Result<Node, String> {
        let mut block = Node::new(NodeKind::TestBlock);

        self.advance(); // consume 'test'
        block.name = self.parse_block_name();

        if self.current.kind == TokenKind::LBrace {
            // Brace-style test: test "name" { ... }
            self.advance(); // consume {
            self.parse_fn_body(&mut block)?;
            self.expect(TokenKind::RBrace)?;
        } else {
            // Keyword-style test: test name given ... when ... then ...
            self.parse_bdd_clauses(&mut block);
        }
        Ok(block)
    }

    /// Lower a braceless clause body into ordinary statements so the backends
    /// emit it like any brace-form test.
    ///
    ///   given|when|and  x = expr   ->  StmtLocal x = expr
    ///   then|assert        expr    ->  StmtExpr( assert(expr) )
    ///
    /// Before this, the body was discarded by `skip_to_next_top_level()`: a spec
    /// asserting `2 == 999` generated `test "..." {}` and passed. That affected
    /// 7,623 test blocks across 318 specs.
    ///
    /// Safety contract: this may only ADD assertions, never break a file. Any
    /// shape it does not fully understand restores the entry checkpoint and
    /// falls back to the original skip, so a spec that parsed before still
    /// parses.
    pub(crate) fn parse_bdd_clauses(&mut self, block: &mut Node) {
        let entry = self.save_state();
        let start_children = block.children.len();
        let mut lowered = 0usize;
        let mut first_clause_col: Option<usize> = self.bdd_first_col_preset.take();
        // W903: callers that already lowered an assertion head (bench-colon)
        // pre-set the role; everyone else starts a fresh block.
        if !self.bdd_role_preset {
            self.bdd_last_was_assertion = false;
        }
        self.bdd_role_preset = false;

        loop {
            // A non-identifier here is normally the end of the block, because
            // the next construct (`test`, `fn`, `invariant`, ...) lexes as a
            // keyword. But it can also mean we stopped mid-clause -- e.g. on the
            // comma of `given clk = true, rst_n = false`. Only a real boundary
            // ends the block; anything else falls back.
            // W898 (0005): `and` lexes as the LOGICAL OPERATOR token, not as an
            // identifier -- so the `and` clause the line below claims to accept
            // was unreachable for this function's whole life, and every block
            // containing one fell back wholesale. Found by ddmin: an 80-line
            // contextual repro reduced to four lines, and the "context" was one
            // `and` clause. Accept the keyword token at clause position.
            let and_kw = self.current.kind == TokenKind::KwAnd
                || (self.current.kind != TokenKind::Ident
                    && self.current.lexeme == "and");
            // W904 (0012): `const h = 5` / `var v : u32 = 7` BETWEEN clauses.
            // KwConst sits in is_block_boundary, so the block ENDED there and
            // the binding parsed at MODULE scope -- a test-local name became a
            // global for every backend, and the block's remaining clauses
            // dropped. Scope guards: only after at least one accepted clause,
            // and only at that clause's indent or deeper -- a shallower
            // const/var is a real module declaration and still ends the block.
            // (A body OPENING with const keeps the old hoist edge, documented.)
            // W905 panel: a blank line before the const meant "module scope"
            // to every reader, and the arm captured it into the block anyway.
            // Statement clauses must sit on the line immediately after the
            // previous clause; a gap returns the old boundary reading.
            // W699 rung 2: a blank line INSIDE an indented block. The rule above
            // reads a gap as "module scope", and that is right for a body that
            // has not started -- but once a statement HAS lowered, the block's
            // column is known, and a statement at or deeper than it is a
            // continuation no matter how many blank lines precede it.
            //
            // What the old reading produced, measured: the block ended at the
            // blank line, the head lowered INSIDE the invariant's `comptime {}`
            // and the tail hoisted to module scope OUTSIDE it --
            //
            //     comptime { var valid_trits: [3]i32 = .{...}; }
            //     const valid_info = get_encoding_info(&valid_trits, 3);
            //
            // -- which references a name that no longer exists, and collides
            // with the next invariant's `const result` in specs that reuse the
            // name. Zig rejected two specs for exactly this.
            //
            // `c > 1` keeps the W905 guard: in an UNINDENTED block, column
            // cannot tell a body statement from a module declaration, and the
            // arm must not steal module consts other tests read.
            let indented_continuation = lowered > 0
                && first_clause_col.is_some_and(|c| c > 1 && self.current.col >= c);
            let adjacent = self.current.line <= self.last_line + 1
                || self.only_comment_lines_between(self.last_line, self.current.line)
                || indented_continuation;
            let eff_col = if lowered == 0 && self.peek.kind == TokenKind::Ident {
                first_clause_col.or(Some(self.current.col))
            } else {
                first_clause_col
            };
            // A body that OPENS with `var`/`const` has no earlier clause to
            // take a column from, so `first_clause_col` was still None, this
            // arm was skipped, and the whole braceless body fell back to the
            // discard -- silently, and with no marker in the output. Seed the
            // column from this statement itself: when it is the first thing in
            // the block, it IS the first clause.
            if matches!(self.current.kind, TokenKind::KwConst | TokenKind::KwVar)
                && adjacent
                // The arm models `const NAME ...` only. `const (a, b) = f()` is the
                // tuple-destructure statement, and letting the arm swallow the
                // keyword leaves the parser on `(` at module level, where
                // parse_const_decl demands a name and dies -- a hard error where the
                // old path fell back safely.
                && self.peek.kind == TokenKind::Ident
                && eff_col.map_or(false, |c| c > 1 && self.current.col >= c)
            {
                if first_clause_col.is_none() {
                    first_clause_col = eff_col;
                }
                let st_entry = self.save_state();
                let _st_line = self.current.line;
                let mutable = self.current.kind == TokenKind::KwVar;
                self.advance();
                let mut ok_stmt = false;
                if self.current.kind == TokenKind::Ident {
                    let name = self.current.lexeme.clone();
                    self.advance();
                    let ty = if self.current.kind == TokenKind::Colon {
                        self.advance();
                        self.parse_type_annotation()
                    } else {
                        String::new()
                    };
                    if self.current.kind == TokenKind::Equals {
                        self.advance();
                        self.in_bdd_clause_value = true;
                        let r = self.parse_expr();
                        self.in_bdd_clause_value = false;
                        if let Ok(expr) = r {
                            // W904: parse_expr can return Ok having consumed
                            // only PART of the line (a brace-if value, W578) --
                            // accepting that "success" left the loop on
                            // mid-line junk and cost the whole block. A
                            // statement counts only if it ends CLEANLY: at a
                            // semicolon, a new line, a boundary, or EOF.
                            // W905 panel: `line > st_line` blessed a MID-LINE
                            // landing on a later line -- `x = a +` newline
                            // `2 y = 3` split one physical line into two
                            // minted statements. Clean means current OPENS its
                            // line: its line is beyond the last CONSUMED
                            // token's line.
                            // W699: the boundary disjunct CONTRADICTED the rule
                            // stated right above it, and `[]const u8` is where
                            // that showed. `const backends = [_][]const u8{...}`
                            // parses as `[_][]`, stops on the KwConst INSIDE the
                            // type -- a block boundary -- and the statement was
                            // minted as clean while the parser stood mid-type.
                            // The next turn then read `const u8{` as a second
                            // statement, failed, and left the wreckage at module
                            // level, where a const is a HARD error. Because one
                            // statement had already lowered, the whole-block
                            // fallback below never fired.
                            // A boundary keyword is a boundary only when it OPENS
                            // its line; mid-line it is somebody's type.
                            let clean = self.current.kind == TokenKind::Semicolon
                                || self.current.kind == TokenKind::Eof
                                || self.current.line > self.last_line;
                            if clean {
                                if self.current.kind == TokenKind::Semicolon {
                                    self.advance();
                                }
                                let mut decl = Node::new(NodeKind::StmtLocal);
                                decl.name = name;
                                decl.extra_type = ty;
                                decl.extra_mutable = mutable;
                                decl.children.push(expr);
                                block.children.push(decl);
                                ok_stmt = true;
                            }
                        }
                    }
                }
                if ok_stmt {
                    lowered += 1;
                    continue;
                }
                // W904: a statement this arm cannot read (a brace-if value,
                // W578 territory) must NOT cost the whole block -- restore and
                // END the block, exactly what the boundary did before this
                // rung: module-level statement parsing reads what it can and
                // the accounting stays per-line. (`let` lexes as KwVar, so
                // this arm sees every let-statement too.)
                self.restore_state(st_entry);
                break;
            }
            // W699 rung 9: a STATEMENT at clause position.
            //
            //     test t1
            //         var n : usize = 0;
            //         for (i in 0..3) { n = n + 1; }   <- block gives up here
            //         assert n == 3                    <- and this goes with it
            //
            // `for` and `while` are keywords, so they are neither a clause head
            // nor a block boundary, and the loop fell through to the whole-block
            // fallback. Measured before the fix: 110 fallback events across ~25
            // specs, the largest non-`forall` shape in the distribution.
            //
            // Rung 2 accepted these after a `then`; this accepts them where a
            // clause head is expected. Same guards as the const/var and bare-call
            // arms: only once the block's column is known, only at or deeper than
            // it, never at column 1.
            if matches!(
                self.current.kind,
                TokenKind::KwFor | TokenKind::KwWhile | TokenKind::KwIf
            ) && adjacent
                && first_clause_col.is_some_and(|c| c > 1 && self.current.col >= c)
            {
                let st_stmt = self.save_state();
                match self.parse_body_stmt() {
                    Ok(stmt) => {
                        block.children.push(stmt);
                        lowered += 1;
                        self.last_line = self.current.line;
                        continue;
                    }
                    Err(_) => self.restore_state(st_stmt),
                }
            }
            // W699 rung 4: a bare CALL statement in a braceless body.
            //
            //     test deque_init_empty
            //         var data : [10]i32 = undefined;
            //         deque_init(&data, &front, &back, &count);   <- discarded
            //         assert count == 0                           <- and this
            //
            // `deque_init` is an Ident, so it was read as a CLAUSE HEAD and its
            // argument list as the clause's value. That shape is not a clause,
            // the lowering failed, and the whole block fell to the discard --
            // taking the assertions after it. `specs/isa/ternary_deque.t27`
            // alone loses 1873 tokens this way, the largest single entry in the
            // ledger, and the calls are what SET UP the state the assertions
            // then check: without them the asserts could not run even if they
            // survived.
            //
            // Same guards as the const/var arm: only after the block's column is
            // known, only at or deeper than it, never at column 1 where a body
            // statement and a module declaration are indistinguishable (W905).
            // W699 rung 12: a body that OPENS with a call has no earlier clause
            // to take a column from, so `first_clause_col` was still None and
            // this arm never ran. A `bench` beginning
            //
            //     bench ternary_not_performance
            //         @setEvalBranchQuota(10000);
            //         var result : i32 = 0;
            //
            // lost the whole block for that reason. The const/var arm already
            // seeds the column from the statement itself when it is the first
            // thing in the block (W904); this is the same seed, and the `c > 1`
            // guard against unindented blocks is unchanged.
            let call_col = if lowered == 0 {
                first_clause_col.or(Some(self.current.col))
            } else {
                first_clause_col
            };
            // ... and a CLAUSE KEYWORD is never a call, however much it looks
            // like one. `given (exp, mant) = f(15)` is an Ident followed by `(`,
            // and before the column was seeded the arm could not reach a block's
            // FIRST token, so nothing had ever tested that. Seeding it exposed
            // the hole immediately: two specs went from lowering cleanly to
            // stopping mid-clause, +120 discarded tokens, while the corpus total
            // still fell. The per-entry ratchet named both; the total hid them.
            let clause_head = matches!(
                self.current.lexeme.as_str(),
                "given" | "when" | "then" | "assert" | "and" | "measure" | "target"
            );
            if self.current.kind == TokenKind::Ident
                && !clause_head
                && self.peek.kind == TokenKind::LParen
                && adjacent
                && call_col.is_some_and(|c| c > 1 && self.current.col >= c)
            {
                if first_clause_col.is_none() {
                    first_clause_col = call_col;
                }
                let st_call = self.save_state();
                match self.parse_body_stmt() {
                    Ok(stmt) => {
                        block.children.push(stmt);
                        lowered += 1;
                        self.last_line = self.current.line;
                        continue;
                    }
                    // A shape this cannot read must cost only itself: restore and
                    // fall through to the clause reading, exactly as before.
                    Err(_) => {
                        // Restore the column too: a seed that survives a failed
                        // parse would let a LATER shallower statement pass the
                        // `>= c` guard on a column this block never established.
                        self.restore_state(st_call);
                        if lowered == 0 {
                            first_clause_col = None;
                        }
                    }
                }
            }
            if self.current.kind != TokenKind::Ident && !and_kw {
                if Self::is_block_boundary(self.current.kind) {
                    break;
                }
                self.bdd_fail_why = "stopped mid-clause";
                self.restore_bdd_fallback(block, start_children, entry);
                return;
            }
            // W894 (0003): checkpoint PER CLAUSE. The whole-block fallback made
            // one unsupported clause lose its siblings -- most of the corpus's
            // dropped test lines were collateral, not themselves unsupported.
            let clause_entry = self.save_state();
            let clause_col = self.current.col;
            let clause = self.current.lexeme.clone();
            // W901 (0007 v2): Gherkin semantics -- `and` inherits the ROLE of
            // the clause before it, but CONTENT WINS: `and ident = ...` is a
            // binding wherever it stands (the panel's sandwich probe bound a
            // variable right after a then). Anything else after an assertion
            // clause asserts.
            let and_binds = clause == "and" && {
                let look = self.save_state();
                self.advance();
                let is_bind = self.current.kind == TokenKind::Ident && {
                    self.advance();
                    self.current.kind == TokenKind::Equals
                };
                self.restore_state(look);
                is_bind
            };
            let is_binding = clause == "given"
                || clause == "when"
                || (clause == "and" && (and_binds || !self.bdd_last_was_assertion));
            let is_assertion = clause == "then"
                || clause == "assert"
                || (clause == "and" && !and_binds && self.bdd_last_was_assertion);
            // W901 (0007): bench clause pair in keyword form -- `measure f(x)` /
            // `target latency_us < 5.0`. Lowered to expression STATEMENTS named
            // by their clause, never to asserts: a bench target is a goal, not
            // a hard invariant, and inventing check semantics here is exactly
            // what FORALL-DECISION.md declines to do. The colon-prose form
            // (`measure: nanoseconds to ...`) stays a fallback -- prose is not
            // an expression.
            // W903 panel: in a TEST block a stray `measure:` captured the
            // block's only then-assert into inert prose -- a vacuous test
            // under a green light. The clause pair belongs to bench blocks.
            let is_expr_clause = (clause == "measure" || clause == "target")
                && block.kind == NodeKind::BenchBlock;

            if !is_binding && !is_assertion && !is_expr_clause {
                // W904 (0012): a bare ASSIGNMENT statement between clauses --
                // `sum = if (...) ...;` -- is an Ident that is no clause, and
                // the whole-block fallback here cost every already-lowered
                // sibling. `Ident =` at clause indent parses as a statement
                // clause under the same clean-termination rule as const/var,
                // in the fn-body StmtAssign shape (lhs expr child, rhs child).
                if first_clause_col.map_or(false, |c| c > 1 && clause_col >= c)
                    && self.current.line <= self.last_line + 1
                    && self.peek.kind == TokenKind::Equals
                {
                    let st_entry = self.save_state();
                    let _st_line = self.current.line;
                    let mut lhs = Node::new(NodeKind::ExprIdentifier);
                    lhs.name = self.current.lexeme.clone();
                    self.advance(); // ident
                    self.advance(); // =
                    self.in_bdd_clause_value = true;
                    let r = self.parse_expr();
                    self.in_bdd_clause_value = false;
                    let mut ok_stmt = false;
                    if let Ok(expr) = r {
                        let clean = self.current.kind == TokenKind::Semicolon
                            || self.current.kind == TokenKind::Eof
                            || self.current.line > self.last_line
                            || Self::is_block_boundary(self.current.kind);
                        if clean {
                            if self.current.kind == TokenKind::Semicolon {
                                self.advance();
                            }
                            let mut assign = Node::new(NodeKind::StmtAssign);
                            assign.line = _st_line as u32;
                            assign.children.push(lhs);
                            assign.children.push(expr);
                            block.children.push(assign);
                            ok_stmt = true;
                        }
                    }
                    if ok_stmt {
                        lowered += 1;
                        continue;
                    }
                    self.restore_state(st_entry);
                }
                // An identifier that is not a clause means this body has a shape
                // we do not model. Falling through with the parser positioned
                // mid-block is what broke 19 specs on the first attempt.
                // But when clauses BEFORE it lowered, throwing them away is a second
                // loss on top of the one that is defensible. An invariant reading
                //
                //     assert g(1) == 111
                //     forall x: i32 . g(x) == x
                //     assert g(2) == 222
                //
                // lost BOTH asserts to the `forall` between them. Skipping an unbounded
                // `forall` is a language decision; taking its neighbours with it is not.
                // Keep them, and MARK the block -- the emitter's NOT CHECKED notice keys
                // on `children.is_empty()`, so without the mark a partial block would
                // report as fully verified.
                if block.children.len() > start_children {
                    block.extra_field = "partial".to_string();
                    self.restore_state(entry);
                    self.skip_to_next_top_level();
                    return;
                }
                // NOT "not an identifier": the comment above says it plainly, this
                // arm is reached for an identifier that is not a CLAUSE. The
                // first name I gave it was wrong and the table read as though
                // `forall` lexed as something other than an Ident.
                self.bdd_fail_why = "unmodelled clause head";
                self.restore_bdd_fallback(block, start_children, entry);
                return;
            }

            let ok = if is_expr_clause {
                self.advance();
                if self.current.kind == TokenKind::Colon {
                    // W902 (0009): the colon-form pair -- `measure: nanoseconds
                    // to f(x)` / `target: < 50ns`. The intervention map
                    // convicted the FORM (a trivial expression after the colon
                    // drops too), and the content is frequently PROSE, so no
                    // expression grammar can read it honestly. Capture the
                    // rest of the LINE verbatim into the node's value: the
                    // tokens are READ and preserved, and no semantics are
                    // invented for them.
                    // W903 panel: the capture stops at a same-line CLAUSE WORD
                    // -- `measure: 5 target: 6` was one node with target
                    // flattened into prose, and a same-line `then x == 1`
                    // lost its assert into the value. Prose keeps its words;
                    // sibling clauses keep their nodes.
                    let line = self.current.line;
                    self.advance(); // consume ':'
                    let mut text = String::new();
                    while self.current.kind != TokenKind::Eof
                        && self.current.line == line
                    {
                        // W914: the stop-set shrinks to the words that START
                        // sibling clauses in real corpora -- `when`/`and`/
                        // `given` are ordinary ENGLISH inside prose
                        // ("nanoseconds to f() when 2 bytes available"), and
                        // stopping there felled five fpga specs.
                        if !text.is_empty()
                            && matches!(
                                self.current.lexeme.as_str(),
                                "measure" | "target" | "then" | "assert"
                            )
                        {
                            break;
                        }
                        if !text.is_empty() {
                            text.push(' ');
                        }
                        text.push_str(&self.current.lexeme);
                        self.advance();
                    }
                    let mut stmt = Node::new(NodeKind::StmtExpr);
                    stmt.name = format!("{}:", clause);
                    stmt.value = text;
                    block.children.push(stmt);
                    true
                } else {
                    self.in_bdd_clause_value = true;
                    let r = self.parse_expr();
                    self.in_bdd_clause_value = false;
                    match r {
                        Ok(expr) => {
                            let mut stmt = Node::new(NodeKind::StmtExpr);
                            stmt.name = clause.clone();
                            stmt.children.push(expr);
                            // W906 (0013): a UNIT PHRASE after the bound --
                            // `target throughput > 1000 steps/sec` -- left
                            // `steps/sec` as junk that felled the block. The
                            // same-line residue is captured verbatim into the
                            // node's value, like the colon form's prose.
                            let mut unit = String::new();
                            while self.current.kind != TokenKind::Eof
                                && self.current.line == self.last_line
                            {
                                if !unit.is_empty() {
                                    unit.push(' ');
                                }
                                unit.push_str(&self.current.lexeme);
                                self.advance();
                            }
                            stmt.value = unit;
                            block.children.push(stmt);
                            true
                        }
                        Err(_) => false,
                    }
                }
            } else if is_assertion {
                self.advance();
                // `then` takes an EXPRESSION, and specs write a STATEMENT after it:
                //
                //     then for (i in 0..100) {
                //         assert t1 == -t2;
                //     }
                //
                // `parse_expr` cannot read a `for`, so the clause returned false and the
                // whole braceless block fell to the top-level discard -- taking the
                // asserts INSIDE the loop with it. `then <expr>` alone was always fine,
                // which is why this survived: the failing shape is `then` plus a block.
                //
                // The statement is pushed as itself rather than wrapped in `assert`: the
                // assertions live inside the loop body, and asserting a `for` is not a
                // thing.
                if matches!(
                    self.current.kind,
                    TokenKind::KwFor | TokenKind::KwWhile | TokenKind::KwIf | TokenKind::LBrace
                ) {
                    let st = self.save_state();
                    match self.parse_body_stmt() {
                        Ok(stmt) => {
                            block.children.push(stmt);
                            lowered += 1;
                            self.bdd_last_was_assertion = is_assertion;
                            self.last_line = self.current.line;
                            continue;
                        }
                        Err(_) => self.restore_state(st),
                    }
                }
                self.in_bdd_clause_value = true;
                let r = self.parse_expr();
                self.in_bdd_clause_value = false;
                match r {
                    Ok(expr) => {
                        let mut call = Node::new(NodeKind::ExprCall);
                        call.name = "assert".to_string();
                        call.children.push(expr);
                        let mut stmt = Node::new(NodeKind::StmtExpr);
                        stmt.children.push(call);
                        block.children.push(stmt);
                        true
                    }
                    Err(_) => false,
                }
            } else {
                self.advance();
                // W894 (0003): `when (a_out, psum) = pe(...)` -- a tuple pattern.
                // This single unsupported shape accounted for ~60% of every
                // dropped when-line in the corpus, and the whole-block fallback
                // then lost the sibling clauses too. Mirrors parse_local_decl's
                // tuple path exactly: StmtLocal, empty name, comma-joined
                // pattern in extra_field.
                if self.current.kind == TokenKind::LParen {
                    self.advance(); // consume (
                    let mut pat = String::new();
                    while self.current.kind != TokenKind::RParen
                        && self.current.kind != TokenKind::Eof
                    {
                        match self.current.kind {
                            TokenKind::Comma => pat.push_str(", "),
                            TokenKind::Ident => pat.push_str(&self.current.lexeme),
                            _ => {}
                        }
                        self.advance();
                    }
                    if self.current.kind == TokenKind::RParen {
                        self.advance();
                    }
                    if self.current.kind != TokenKind::Equals || pat.is_empty() {
                        // W901 (0007 v2): not a tuple binding -- the panel
                        // showed `given (x + 1) == 2` dying here while the
                        // SAME value parsed fine under measure/target. Restore
                        // and lower the value as an expression statement.
                        self.restore_state(clause_entry);
                        self.advance();
                        self.in_bdd_clause_value = true;
                        let r = self.parse_expr();
                        self.in_bdd_clause_value = false;
                        match r {
                            Ok(expr) => {
                                let mut stmt = Node::new(NodeKind::StmtExpr);
                                stmt.name = clause.clone();
                                stmt.children.push(expr);
                                block.children.push(stmt);
                                true
                            }
                            Err(_) => false,
                        }
                    } else {
                        self.advance();
                        self.in_bdd_clause_value = true;
                        let r = self.parse_expr();
                        self.in_bdd_clause_value = false;
                        match r {
                            Ok(expr) => {
                                let mut decl = Node::new(NodeKind::StmtLocal);
                                decl.extra_field = pat;
                                decl.children.push(expr);
                                block.children.push(decl);
                                true
                            }
                            Err(_) => false,
                        }
                    }
                } else if self.current.kind != TokenKind::Ident
                    && !self.current.lexeme.is_empty()
                    && self
                        .current
                        .lexeme
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '_')
                    && self.peek.kind == TokenKind::Equals
                {
                    // W906 (0013): `given var = 5` -- `var` as a binding NAME.
                    // The keyword collision felled the block; a keyword
                    // directly before `=` in a binding clause is a name.
                    let name = self.current.lexeme.clone();
                    self.advance();
                    self.advance();
                    self.in_bdd_clause_value = true;
                    let r = self.parse_expr();
                    self.in_bdd_clause_value = false;
                    match r {
                        Ok(expr) => {
                            let mut decl = Node::new(NodeKind::StmtLocal);
                            decl.name = name;
                            decl.children.push(expr);
                            block.children.push(decl);
                            true
                        }
                        Err(_) => false,
                    }
                } else if self.current.kind != TokenKind::Ident {
                    false
                } else {
                    // W901 (0007): `given uart_tx_send(0x55)` -- a side-effect
                    // call with no binding -- and `given f() == 1` -- a bare
                    // comparison -- are not `ident =` bindings. Peek past the
                    // identifier; anything but `=` restores and lowers the
                    // whole clause value as an expression statement.
                    let bind_look = self.save_state();
                    let name = self.current.lexeme.clone();
                    self.advance();
                    // W699 rung 11: a TYPED binding.
                    //
                    //     given crossings: [i32] = []
                    //
                    // The arm below peeks for `=` immediately after the name, so
                    // an annotation between them read as "not a binding" and the
                    // clause -- and its whole block -- went to the discard. 17
                    // fallback events across 4 specs, all of them `given`.
                    //
                    // The type is parsed and kept on the declaration, the way
                    // `var x : T = v` already does in the statement arm. If no `=`
                    // follows the annotation this restores and changes nothing.
                    let mut typed = String::new();
                    if self.current.kind == TokenKind::Colon {
                        let ty_look = self.save_state();
                        self.advance(); // :
                        let ty = self.parse_type_annotation();
                        if self.current.kind == TokenKind::Equals && !ty.is_empty() {
                            typed = ty;
                        } else {
                            self.restore_state(ty_look);
                        }
                    }
                    if self.current.kind != TokenKind::Equals {
                        self.restore_state(bind_look);
                        // W906 (0013): a DOTTED/INDEXED LVALUE step --
                        // `and state.gamma[0] = 2.0`, `when buffers.scores[0..4]
                        // = scores` -- is an assignment, not an expression; the
                        // expression path parsed the lvalue, stopped on `=`,
                        // and the over-consumption guard felled the block.
                        // Parse the lvalue, and if the cursor lands on a plain
                        // `=`, lower the clause as StmtAssign.
                        if self.current.kind == TokenKind::Ident
                            && (self.peek.kind == TokenKind::Dot
                                || self.peek.kind == TokenKind::LBracket)
                        {
                            let lv_look = self.save_state();
                            self.in_bdd_clause_value = true;
                            let lv = self.parse_expr();
                            self.in_bdd_clause_value = false;
                            let mut done = false;
                            if let Ok(lhs) = lv {
                                if self.current.kind == TokenKind::Equals {
                                    self.advance();
                                    self.in_bdd_clause_value = true;
                                    let rv = self.parse_expr();
                                    self.in_bdd_clause_value = false;
                                    if let Ok(rhs) = rv {
                                        let clean = self.current.kind
                                            == TokenKind::Semicolon
                                            || self.current.kind == TokenKind::Eof
                                            || self.current.line > self.last_line
                                            || Self::is_block_boundary(
                                                self.current.kind,
                                            );
                                        if clean {
                                            if self.current.kind
                                                == TokenKind::Semicolon
                                            {
                                                self.advance();
                                            }
                                            let mut assign =
                                                Node::new(NodeKind::StmtAssign);
                                            assign.children.push(lhs);
                                            assign.children.push(rhs);
                                            block.children.push(assign);
                                            done = true;
                                        }
                                    }
                                }
                            }
                            if !done {
                                self.restore_state(lv_look);
                            } else {
                                self.bdd_last_was_assertion = false;
                                lowered += 1;
                                continue;
                            }
                        }
                        self.in_bdd_clause_value = true;
                        let r = self.parse_expr();
                        self.in_bdd_clause_value = false;
                        match r {
                            Ok(expr) => {
                                let mut stmt = Node::new(NodeKind::StmtExpr);
                                stmt.name = clause.clone();
                                stmt.children.push(expr);
                                block.children.push(stmt);
                                true
                            }
                            Err(_) => false,
                        }
                    } else {
                        self.advance();
                        self.in_bdd_clause_value = true;
                        let r = self.parse_expr();
                        self.in_bdd_clause_value = false;
                        match r {
                            Ok(expr) => {
                                let mut decl = Node::new(NodeKind::StmtLocal);
                                decl.name = name;
                                decl.children.push(expr);
                                // W907 (0014): a COMPREHENSION SUFFIX --
                                // `given encoded = encode(x) for x in {...}`
                                // -- felled its block. The same-line `for ...`
                                // tail is captured verbatim into extra_field:
                                // read and preserved, no semantics invented.
                                if self.current.kind == TokenKind::KwFor
                                    && self.current.line == self.last_line
                                {
                                    let mut tail = String::new();
                                    let line = self.current.line;
                                    while self.current.kind != TokenKind::Eof
                                        && self.current.line == line
                                    {
                                        if !tail.is_empty() {
                                            tail.push(' ');
                                        }
                                        tail.push_str(&self.current.lexeme);
                                        self.advance();
                                    }
                                    decl.extra_field = tail;
                                }
                                decl.extra_type = typed.clone();
                                block.children.push(decl);
                                // W699 rung 10: COMMA-SEPARATED bindings in one
                                // clause.
                                //
                                //     given clk = true, rst_n = false, angle = 4096
                                //
                                // The loop's own comment at the top of this
                                // function names the shape -- "it can also mean we
                                // stopped mid-clause -- e.g. on the comma of
                                // `given clk = true, rst_n = false`" -- and nothing
                                // ever acted on it. 19 fallback events in
                                // specs/igla/race/cordic_top.t27 alone, each one
                                // taking a whole block of clauses with it.
                                //
                                // Same line only: a comma opening the next line is
                                // somebody else's punctuation. Anything this cannot
                                // read restores to the comma and leaves the clause
                                // as it stands, so a partial list still lowers what
                                // it understood.
                                while self.current.kind == TokenKind::Comma
                                    && self.current.line == self.last_line
                                    && self.peek.kind == TokenKind::Ident
                                {
                                    let cm = self.save_state();
                                    self.advance(); // ,
                                    let n2 = self.current.lexeme.clone();
                                    self.advance(); // name
                                    if self.current.kind != TokenKind::Equals {
                                        self.restore_state(cm);
                                        break;
                                    }
                                    self.advance(); // =
                                    self.in_bdd_clause_value = true;
                                    let r2 = self.parse_expr();
                                    self.in_bdd_clause_value = false;
                                    match r2 {
                                        Ok(e2) => {
                                            let mut d2 = Node::new(NodeKind::StmtLocal);
                                            d2.name = n2;
                                            d2.children.push(e2);
                                            block.children.push(d2);
                                        }
                                        Err(_) => {
                                            self.restore_state(cm);
                                            break;
                                        }
                                    }
                                }
                                true
                            }
                            Err(_) => false,
                        }
                    }
                }
            };

            // `parse_expr` is greedy across newlines, so a binding value can
            // swallow the next clause's name (`FPGA_PART_35T and p100`) and
            // leave us on its `=`. That is over-consumption; the clause-level
            // recovery below cannot help because the damage crosses clauses --
            // keep the whole-block fallback for exactly this case.
            if self.current.kind == TokenKind::Equals {
                self.bdd_fail_why = "clause value over-consumed";
                self.bdd_fail_clause = clause.clone();
                self.restore_bdd_fallback(block, start_children, entry);
                return;
            }
            if !ok {
                // W898 revision: the per-clause SKIP is withdrawn. Its boundary
                // set stopped at `}` and `fn` inside clause junk (a lambda in a
                // then-expr, a struct literal in a given) and handed fragments to
                // module level, which errors HARD where the old path skipped
                // safely -- four files that parsed before regressed. On a failed
                // clause the whole block falls back exactly as before 0003; the
                // collateral win survives because the and-fix makes most blocks
                // lower COMPLETELY, never reaching this arm.
                let _ = clause_entry;
                self.bdd_fail_why = "clause not lowerable";
                self.bdd_fail_clause = clause.clone();
                self.restore_bdd_fallback(block, start_children, entry);
                return;
            }
            if clause != "and" {
                self.bdd_last_was_assertion = is_assertion;
            }
            // W905 panel: the anchor is the MINIMUM accepted clause column
            // (an over-indented first given at col 9 made a col-5 statement
            // look "shallower" and hoisted it); and at a column-1 tie the
            // statement arms are DISABLED entirely -- an unindented block
            // makes module declarations and body statements indistinguishable
            // by column, and the arm stole module consts other tests read.
            first_clause_col = Some(match first_clause_col {
                Some(c) if c <= clause_col => c,
                _ => clause_col,
            });
            // A clause may end with a semicolon: `given p = 0;`. Nothing
            // consumed it, so the next loop turn met `;` where it expects a
            // clause head, read that as "stopped mid-clause", and restored the
            // fallback -- discarding the WHOLE block over one character. The
            // same body without the semicolon lowered fine, which is what made
            // it invisible: two spellings of one clause, one of them silently
            // emptying every assertion after it.
            if self.current.kind == TokenKind::Semicolon {
                self.advance();
            }
            lowered += 1;
        }

        if lowered == 0 {
            self.bdd_fail_why = "nothing lowered";
            self.restore_bdd_fallback(block, start_children, entry);
        }
    }

    /// Tokens that can legitimately follow a braceless clause body. Anything
    /// else means the loop stopped mid-clause, not at the end of the block.
    /// Tokens that can only OPEN a new top-level declaration. Used to bound a
    /// raw token collector that would otherwise run to end-of-file, and
    /// deliberately narrower than `is_block_boundary`: callers pair it with a
    /// "starts its own line" test, because `const` and `struct` also appear
    /// mid-type (`[]const u8`, `= struct {`).
    /// W652: does this token mean the const initialiser CONTINUES past the
    /// primary we just looked at?
    ///
    /// `parse_const_decl` has fast paths that take a bare `Number` or `Ident`
    /// and advance exactly one token. Any binary operator sitting after that
    /// primary was therefore DISCARDED, silently, in all five backends:
    /// `const DIV : u32 = A / B;` emitted `DIV = A`. `100 / 7` emitted `100`.
    /// The only spellings that survived were the ones a delimiter happened to
    /// route through `parse_expr` -- `f(A) + 1` was correct because `(` did it.
    ///
    /// This predicate is the semantic test the fast paths were missing: it asks
    /// "is there more expression here", not "does the next token look like a
    /// delimiter I recognise".
    pub(crate) fn token_continues_expr(kind: TokenKind) -> bool {
        matches!(
            kind,
            TokenKind::Plus
                | TokenKind::Minus
                | TokenKind::Star
                | TokenKind::Slash
                | TokenKind::Percent
                | TokenKind::Amp
                | TokenKind::Pipe
                | TokenKind::Caret
                | TokenKind::Lt
                | TokenKind::Gt
                | TokenKind::Lte
                | TokenKind::Gte
                | TokenKind::Eq
                | TokenKind::Neq
                | TokenKind::ShiftLeft
                | TokenKind::ShiftRight
                | TokenKind::Power
                | TokenKind::PlusPlus
                | TokenKind::PlusPercent
                | TokenKind::MinusPercent
                | TokenKind::StarPercent
                | TokenKind::KwAnd
                | TokenKind::KwOr
                | TokenKind::Dot
        )
    }

    /// W655 (T95): is this a floating type? Verilog's synthesizable subset has
    /// no float, and lowering `f32` to an integer vector produced a value that
    /// COMPILES, SYNTHESIZES, RUNS and is wrong for every non-integral input
    /// (T84/T85). Verilog `real` is IEEE double and is correct in simulation;
    /// synthesis rejects it, which is truthful because `f32` arithmetic was
    /// never synthesizable.
    pub(crate) fn type_is_float(ty: &str) -> bool {
        matches!(ty.trim(), "f32" | "f64")
    }

    pub(crate) fn opens_declaration(kind: TokenKind) -> bool {
        matches!(
            kind,
            TokenKind::KwPub
                | TokenKind::KwConst
                | TokenKind::KwFn
                | TokenKind::KwTest
                | TokenKind::KwInvariant
                | TokenKind::KwBench
                | TokenKind::KwUse
                | TokenKind::KwModule
        )
    }

    pub(crate) fn is_block_boundary(kind: TokenKind) -> bool {
        matches!(
            kind,
            TokenKind::Eof
                | TokenKind::RBrace
                | TokenKind::KwTest
                | TokenKind::KwFn
                | TokenKind::KwInvariant
                | TokenKind::KwBench
                | TokenKind::KwPub
                | TokenKind::KwConst
                | TokenKind::KwUse
                | TokenKind::KwModule
        )
    }

    pub(crate) fn restore_bdd_fallback(
        &mut self,
        block: &mut Node,
        start_children: usize,
        entry: ParserCheckpoint,
    ) {
        if std::env::var("T27_BDD_DEBUG").is_ok() {
            eprintln!(
                "BDD-FALLBACK at line {} kind {:?} lexeme {:?}",
                self.current.line, self.current.kind, self.current.lexeme
            );
        }
        // W699 rung 9: record BEFORE the restore, while `current` is still the
        // token the block gave up on. After `restore_state` it is the block's
        // first token again, which is the same for every failure and says
        // nothing.
        self.bdd_fallbacks.push((
            self.current.line as u32,
            self.bdd_fail_why,
            if self.bdd_fail_clause.is_empty() {
                self.current.lexeme.clone()
            } else {
                std::mem::take(&mut self.bdd_fail_clause)
            },
        ));
        self.bdd_fail_why = "unset";
        block.children.truncate(start_children);
        self.restore_state(entry);
        // W699: nested fallbacks are possible, so save and restore rather than
        // clearing -- an inner block finishing must not tell the outer one's
        // remaining tokens they came from a plain resync.
        let outer = self.in_bdd_fallback;
        self.in_bdd_fallback = true;
        self.skip_to_next_top_level();
        self.in_bdd_fallback = outer;
    }

    pub(crate) fn parse_invariant_block(&mut self) -> Result<Node, String> {
        let mut block = Node::new(NodeKind::InvariantBlock);

        self.advance(); // consume 'invariant'
        block.name = self.parse_block_name();

        if self.current.kind == TokenKind::LBrace {
            // Brace-style invariant: invariant "name" { ... }
            self.advance(); // consume {
            self.parse_fn_body(&mut block)?;
            self.expect(TokenKind::RBrace)?;
        } else {
            self.parse_invariant_clause(&mut block);
        }
        Ok(block)
    }

    /// Lower a keyword-form invariant into an assertion, mirroring what W559
    /// did for tests. The body was discarded by `skip_to_next_top_level()`, so
    /// codegen emitted `// invariant: X verified (no statements)` -- a comment
    /// claiming verification. 5,163 invariants are in this form.
    ///
    /// `forall`-quantified statements (837) are not runtime-checkable and fall
    /// back to the original skip, as does anything else this cannot model.
    /// Same contract as the test lowering: may only ADD assertions.
    pub(crate) fn parse_invariant_clause(&mut self, block: &mut Node) {
        let entry = self.save_state();
        let start_children = block.children.len();

        // Two spellings exist. `invariant name: <expr>` carries the predicate
        // inline; `invariant name` is followed by indented clauses in exactly
        // the same style as a braceless test:
        //
        //     invariant board_name_not_empty
        //         assert BOARD_NAME != ""
        //
        // The clause form is the common one -- 76 of 81 in the currently
        // compiling specs -- so it goes to the shared clause parser.
        if self.current.kind != TokenKind::Colon {
            self.parse_bdd_clauses(block);
            return;
        }
        self.advance(); // consume ':'

        if self.current.kind == TokenKind::Ident && self.current.lexeme == "forall" {
            // The quantified-invariant arm: recognised by name, discarded on
            // purpose. What `forall` MEANS at codegen is #2774's decision.
            self.bdd_fail_why = "quantified invariant (forall)";
            self.bdd_fail_clause = "forall".to_string();
            self.restore_bdd_fallback(block, start_children, entry);
            return;
        }

        match self.parse_expr() {
            Ok(expr) => {
                let mut call = Node::new(NodeKind::ExprCall);
                call.name = "assert".to_string();
                call.children.push(expr);
                let mut stmt = Node::new(NodeKind::StmtExpr);
                stmt.children.push(call);
                block.children.push(stmt);
            }
            Err(_) => {
                self.bdd_fail_why = "inline predicate does not parse";
                self.restore_bdd_fallback(block, start_children, entry);
                return;
            }
        }

        // W902 (0010): `invariant name : EXPR;` -- the trailing semicolon was
        // the CONVICTED cause (colon, spacing and `||` all exonerated by
        // variant probes): `;` is not a block boundary, so the check below
        // dropped the freshly-lowered assertion. Eat it.
        if self.current.kind == TokenKind::Semicolon {
            self.advance();
        }

        // W903 panel: is_block_boundary omits var/enum/struct/using, so an
        // invariant followed by any of those dropped its OWN assert. They end
        // the block here as cleanly as const/fn do; the GLOBAL boundary set is
        // left alone (adding KwVar there would hoist keyword-test-body vars).
        // `const` opens a module-level DECLARATION and is a boundary -- unless
        // it is followed by `(`, which is the tuple-destructure STATEMENT form
        // `const (a, b) = f();`. Treating that as a clean end hands it to the
        // module parser, which requires a name after `const` and dies with
        // "Expected identifier after 'const', got LParen". The block has not
        // ended; the clause parser simply stopped inside it.
        let const_destructure =
            self.current.kind == TokenKind::KwConst && self.peek.kind == TokenKind::LParen;
        let clean_end = !const_destructure
            && (Self::is_block_boundary(self.current.kind)
                || matches!(
                    self.current.kind,
                    TokenKind::KwVar
                        | TokenKind::KwEnum
                        | TokenKind::KwStruct
                        | TokenKind::KwUsing
                ));
        if !clean_end {
            // A block that lowered SOMETHING and then met a clause it cannot
            // model used to lose the lot: two checkable `assert`s on either
            // side of a `forall` both vanished, and only the `forall` was
            // defensible to skip.
            //
            // Keep what lowered, and MARK the block, because the emitter's
            // "NOT CHECKED" notice keys on `children.is_empty()` -- without
            // the mark a partial block would report as fully verified, which
            // is the exact claim W635 was written to stop.
            if block.children.len() > start_children {
                block.extra_field = "partial".to_string();
                self.restore_state(entry);
                self.skip_to_next_top_level();
            } else {
                self.bdd_fail_why = "bench head not lowerable";
                self.restore_bdd_fallback(block, start_children, entry);
            }
        }
    }

    pub(crate) fn parse_bench_block(&mut self) -> Result<Node, String> {
        let mut block = Node::new(NodeKind::BenchBlock);

        self.advance(); // consume 'bench'
        block.name = self.parse_block_name();

        if self.current.kind == TokenKind::LBrace {
            // Brace-style bench: bench "name" { ... }
            self.advance(); // consume {
            self.parse_fn_body(&mut block)?;
            self.expect(TokenKind::RBrace)?;
        } else if self.current.kind == TokenKind::Colon {
            // W902 (0009): `bench name: expr` -- the one-line colon body that
            // parses under `invariant` dropped under `bench` (the intervention
            // map convicted the FORM: a trivial expression dropped too). Same
            // lowering as invariant-colon, which 0004a already gave bench
            // then-clauses: the predicate becomes an assertion.
            let entry = self.save_state();
            let start_children = block.children.len();
            self.advance(); // consume ':'
            // W903 panel: without the clause flag, a next-line `and y == 3`
            // was absorbed under `or` precedence into a strictly WEAKER
            // assertion. Same flag as every clause value.
            self.in_bdd_clause_value = true;
            let head = self.parse_expr();
            self.in_bdd_clause_value = false;
            match head {
                Ok(expr) => {
                    let mut call = Node::new(NodeKind::ExprCall);
                    call.name = "assert".to_string();
                    call.children.push(expr);
                    let mut stmt = Node::new(NodeKind::StmtExpr);
                    stmt.children.push(call);
                    block.children.push(stmt);
                    if self.current.kind == TokenKind::Semicolon {
                        self.advance();
                    }
                    // W903 panel: `bench b: x >= 0` followed by indented
                    // measure:/then clauses lost EVERYTHING to the boundary
                    // check. A clause word here continues the block in the
                    // shared clause parser.
                    if self.current.kind == TokenKind::Ident
                        || self.current.kind == TokenKind::KwAnd
                        || self.current.kind == TokenKind::KwConst
                        || self.current.kind == TokenKind::KwVar
                    {
                        self.bdd_last_was_assertion = true;
                        self.bdd_role_preset = true;
                        // W905 panel: continuation statements need the column
                        // anchor the head never set -- without it the arms
                        // stayed dark and a `let` after the head minted a
                        // module const holding a conjunction.
                        self.bdd_first_col_preset = Some(self.current.col);
                        self.parse_bdd_clauses(&mut block);
                    } else if !Self::is_block_boundary(self.current.kind) {
                        self.restore_bdd_fallback(&mut block, start_children, entry);
                    }
                }
                Err(_) => {
                    self.restore_bdd_fallback(&mut block, start_children, entry);
                }
            }
        } else {
            // W896 (0004a): keyword-style bench went to skip_to_next_top_level
            // wholesale -- every assert under `bench name` was discarded while
            // tests and invariants had lowerings. The same shared clause parser
            // serves here: assert clauses lower; `measure:`/`target:` metadata
            // lines are not clauses and are skipped PER-CLAUSE with honest
            // token accounting (0003's granularity), instead of taking the
            // whole block down.
            self.parse_bdd_clauses(&mut block);
        }
        Ok(block)
    }
}
