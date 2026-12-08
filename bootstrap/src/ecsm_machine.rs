//! ECSM machine-block parsing -- the `machine <Name> { ... }` control-plane
//! grammar, kept in ONE module (owner directive 2026-12-02: do not smear
//! machine/state/on/when/within/goto across compiler.rs).
//!
//! The keywords (`initial`, `state`, `on`, `when`, `do`, `within`, `goto`,
//! `terminal`) are matched as IDENTIFIER LEXEMES, never as lexer keywords:
//! the corpus uses every one of those words as ordinary identifiers, and
//! reserving any of them would break specs that compile today. Inside a
//! machine block the grammar is positional, so the shape check is exact.
//! The only hook in compiler.rs is the contextual SHAPE check
//! (`machine` Ident followed by Ident) at the module-level dispatch.

use super::compiler::{Node, NodeKind, Parser, TokenKind};

impl Parser {
    /// Inside a machine block every keyword position is a fixed slot, so a
    /// non-matching identifier is a hard error naming the slot, not a
    /// recovery into some other grammar.
    fn ecsm_is_kw(&self, lexeme: &str) -> bool {
        self.current.kind == TokenKind::Ident && self.current.lexeme == lexeme
    }

    fn ecsm_expect_kw(&mut self, lexeme: &str, ctx: &str) -> Result<(), String> {
        if !self.ecsm_is_kw(lexeme) {
            return Err(format!(
                "machine '{}': expected `{}`, got '{}' at line {}",
                ctx, lexeme, self.current.lexeme, self.current.line
            ));
        }
        self.advance();
        Ok(())
    }

    fn ecsm_expect_name(&mut self, what: &str, ctx: &str) -> Result<String, String> {
        if self.current.kind != TokenKind::Ident {
            return Err(format!(
                "machine '{}': expected {} , got '{}' at line {}",
                ctx, what, self.current.lexeme, self.current.line
            ));
        }
        let name = self.current.lexeme.clone();
        self.advance();
        Ok(name)
    }

    /// `machine <Name> { initial <S>; state <S> { ... } ... }`
    pub(crate) fn parse_machine_decl(&mut self) -> Result<Node, String> {
        let mut machine = Node::new(NodeKind::MachineDecl);
        machine.line = self.current.line as u32;
        self.advance(); // consume 'machine'
        machine.name = self.ecsm_expect_name("the machine name", "<machine>")?;
        self.expect(TokenKind::LBrace)?;

        while self.current.kind != TokenKind::RBrace && self.current.kind != TokenKind::Eof {
            if self.ecsm_is_kw("initial") {
                if !machine.value.is_empty() {
                    return Err(format!(
                        "machine '{}': duplicate `initial` at line {} -- exactly one initial state is allowed",
                        machine.name,
                        self.current.line
                    ));
                }
                self.advance(); // consume 'initial'
                machine.value = self.ecsm_expect_name("the initial state name", &machine.name)?;
                self.expect(TokenKind::Semicolon)?;
            } else if self.ecsm_is_kw("state") {
                let state = self.parse_state_decl(&machine.name)?;
                machine.children.push(state);
            } else {
                return Err(format!(
                    "machine '{}': expected `initial` or `state`, got '{}' at line {}",
                    machine.name, self.current.lexeme, self.current.line
                ));
            }
        }
        if machine.value.is_empty() {
            return Err(format!(
                "machine '{}': no `initial` state declared -- exactly one is required",
                machine.name
            ));
        }
        self.expect(TokenKind::RBrace)?;

        // Static gates, validated over the BUILT AST once the whole block is
        // parsed (targets may forward-reference states declared later, so
        // `goto` cannot be validated as a slot error while parsing).
        // Owner directive 2026-12-02 gates 3-4: unique states, real targets.

        // Gate 3: state names must be unique.
        let mut names: Vec<(String, u32)> = Vec::new();
        for st in &machine.children {
            if let Some((_, first_line)) = names.iter().find(|(n, _)| *n == st.name) {
                return Err(format!(
                    "machine '{}': duplicate state '{}' at line {} -- first declared at line {}; state names must be unique",
                    machine.name, st.name, st.line, first_line
                ));
            }
            names.push((st.name.clone(), st.line));
        }
        // The initial state must itself be a declared state.
        if !names.iter().any(|(n, _)| *n == machine.value) {
            return Err(format!(
                "machine '{}': `initial {}` does not name a state declared in this machine",
                machine.name, machine.value
            ));
        }
        // Gate 4: `goto` may only target a state of the same machine.
        for st in &machine.children {
            for tr in &st.children {
                if !names.iter().any(|(n, _)| *n == tr.extra_kind) {
                    return Err(format!(
                        "machine '{}': transition '{}::{}' targets unknown state '{}' at line {} -- `goto` must name a state declared in this machine",
                        machine.name, st.name, tr.name, tr.extra_kind, tr.line
                    ));
                }
            }
        }
        Ok(machine)
    }

    /// `state <Name> { on <event> when <guard> do <action> within <deadline> goto <T>; ... terminal; }`
    fn parse_state_decl(&mut self, machine_name: &str) -> Result<Node, String> {
        let mut state = Node::new(NodeKind::StateDecl);
        state.line = self.current.line as u32;
        self.advance(); // consume 'state'
        state.name = self.ecsm_expect_name("the state name", machine_name)?;
        self.expect(TokenKind::LBrace)?;

        while self.current.kind != TokenKind::RBrace && self.current.kind != TokenKind::Eof {
            if self.ecsm_is_kw("terminal") {
                if state.extra_field == "terminal" {
                    return Err(format!(
                        "machine '{}': state '{}' marks `terminal` twice at line {}",
                        machine_name, state.name, self.current.line
                    ));
                }
                if !state.children.is_empty() {
                    return Err(format!(
                        "machine '{}': terminal state '{}' also declares outgoing transitions at line {}",
                        machine_name,
                        state.name,
                        self.current.line
                    ));
                }
                self.advance(); // consume 'terminal'
                state.extra_field = "terminal".to_string();
                self.expect(TokenKind::Semicolon)?;
            } else if self.ecsm_is_kw("on") {
                let tr = self.parse_transition_decl(machine_name, &state.name)?;
                state.children.push(tr);
            } else {
                return Err(format!(
                    "machine '{}': state '{}': expected `on` or `terminal`, got '{}' at line {}",
                    machine_name, state.name, self.current.lexeme, self.current.line
                ));
            }
        }
        self.expect(TokenKind::RBrace)?;
        Ok(state)
    }

    /// `on <event> when <guard> do <action> within <deadline> goto <target>;`
    /// Guard spellings kept as TEXT (`url_allowed`, `!url_allowed`, `true`,
    /// `false`): the door evaluates them against observation fields, so the
    /// text IS the semantics, and the checker validates each field below.
    fn parse_transition_decl(
        &mut self,
        machine_name: &str,
        state_name: &str,
    ) -> Result<Node, String> {
        let ctx = format!("{}::{}", machine_name, state_name);
        let mut tr = Node::new(NodeKind::TransitionDecl);
        tr.line = self.current.line as u32;
        self.advance(); // consume 'on'
        tr.name = self.ecsm_expect_name("the event name", &ctx)?;

        self.ecsm_expect_kw("when", &ctx)?;
        let mut guard = String::new();
        if self.current.kind == TokenKind::Bang {
            self.advance();
            guard.push('!');
        }
        match self.current.kind {
            TokenKind::Ident => {
                guard.push_str(&self.current.lexeme.clone());
                self.advance();
            }
            TokenKind::KwTrue => {
                guard.push_str("true");
                self.advance();
            }
            TokenKind::KwFalse => {
                guard.push_str("false");
                self.advance();
            }
            _ => {
                return Err(format!(
                    "machine '{}': expected a guard after `when`, got '{}' at line {}",
                    ctx, self.current.lexeme, self.current.line
                ));
            }
        }
        tr.extra_type = guard;

        self.ecsm_expect_kw("do", &ctx)?;
        tr.extra_field = self.ecsm_expect_name("the action name", &ctx)?;

        self.ecsm_expect_kw("within", &ctx)?;
        match self.current.kind {
            // A deadline is a millisecond literal or the NAME of a const the
            // spec declares; the checker resolves the name and gen-trace
            // emits the resolved number, so the runtime never re-reads the
            // spec (layer law: a number the spec owns appears nowhere else).
            TokenKind::Number | TokenKind::Ident => {
                tr.extra_size = self.current.lexeme.clone();
                self.advance();
            }
            _ => {
                return Err(format!(
                    "machine '{}': expected a deadline after `within`, got '{}' at line {}",
                    ctx, self.current.lexeme, self.current.line
                ));
            }
        }

        self.ecsm_expect_kw("goto", &ctx)?;
        tr.extra_kind = self.ecsm_expect_name("the target state name", &ctx)?;
        self.expect(TokenKind::Semicolon)?;
        Ok(tr)
    }
}
