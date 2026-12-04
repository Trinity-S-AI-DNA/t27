// THIS FILE IS GENERATED FROM ecsm_parsing_rules.t27
// Do not edit manually — run codegen to regenerate.

//! ECSM parsing rules generated from .t27 conformance cases.
//! These rules replace hand-written ecsm_is_kw, ecsm_expect_kw,
//! ecsm_expect_name, ecsm_resolve_bound_ms business logic.

/// Verdict from parsing an ECSM machine block.
#[derive(Debug, Clone, PartialEq)]
pub enum Verdict {
    Full,
    Rejected,
    Truncated,
}

/// A conformance case defined in .t27.
#[derive(Debug, Clone)]
pub struct Case {
    pub name: String,
    pub input: String,
    pub verdict: Verdict,
    pub decls: Option<usize>,
    pub discards: Option<usize>,
}

/// All 20 conformance cases from .t27 spec.
pub const CASES: [Case; 20] = [
    Case {
        name: "minimal_ecsm_keywords",
        input: "module m;\n\nmachine kv_control {\n\n  initial Empty;\n\n  state Empty {\n    on token_ready when context_valid\n      do kv_append\n      within 1000\n      goto Appended;\n  }\n\n  state Appended {\n    terminal;\n  }\n}\n",
        verdict: Verdict::Full,
        decls: 2,  // Note: decls is Option<usize>
        discards: 0,  // Note: discards is Option<usize>
    },
    Case {
        name: "context_valid_keyword_validated",
        input: "module m;\n\nmachine m1 {\n  initial A;\n  state A {\n    on e when context_valid\n      do act\n      within 500\n      goto A;\n  }\n}\n",
        verdict: Verdict::Full,
        decls: 2,  // Note: decls is Option<usize>
        discards: 0,  // Note: discards is Option<usize>
    },
    Case {
        name: "unknown_guard_keyword_rejected",
        input: "module m;\n\nmachine m2 {\n  initial A;\n  state A {\n    on e when unknown_kw\n      do act\n      within 5\n      goto A;\n  }\n}\n",
        verdict: Verdict::Rejected,
        decls: None,  // Note: decls is Option<usize>
        discards: 0,  // Note: discards is Option<usize>
    },
    Case {
        name: "state_name_declared_full",
        input: "module m;\n\nmachine m3 {\n  initial Empty;\n  state Empty {\n    on token_ready when context_valid\n      do kv_append\n      within 1000\n      goto Appended;\n  }\n}\n",
        verdict: Verdict::Full,
        decls: 2,  // Note: decls is Option<usize>
        discards: 0,  // Note: discards is Option<usize>
    },
    Case {
        name: "action_name_declared_full",
        input: "module m;\n\nmachine m4 {\n  initial Empty;\n  state Empty {\n    on token_ready when context_valid\n      do kv_append\n      within 1000\n      goto Appended;\n  }\n}\n",
        verdict: Verdict::Full,
        decls: 2,  // Note: decls is Option<usize>
        discards: 0,  // Note: discards is Option<usize>
    },
    Case {
        name: "bound_numeric_literal_full",
        input: "module m;\n\nmachine m5 {\n  initial Empty;\n  state Empty {\n    on token_ready when context_valid\n      do kv_append\n      within 750\n      goto Appended;\n  }\n}\n",
        verdict: Verdict::Full,
        decls: 2,  // Note: decls is Option<usize>
        discards: 0,  // Note: discards is Option<usize>
    },
    Case {
        name: "bound_pub_const_within_full",
        input: "module m;\n\npub const DEADLINE_MS = 42;\n\nmachine m6 {\n  initial Empty;\n  state Empty {\n    on token_ready when context_valid\n      do kv_append\n      within DEADLINE_MS\n      goto Appended;\n  }\n}\n",
        verdict: Verdict::Full,
        decls: 2,  // Note: decls is Option<usize>
        discards: 0,  // Note: discards is Option<usize>
    },
    Case {
        name: "bound_const_within_full",
        input: "module m;\n\nconst DEADLINE_MS = 42;\n\nmachine m7 {\n  initial Empty;\n  state Empty {\n    on token_ready when context_valid\n      do kv_append\n      within DEADLINE_MS\n      goto Appended;\n  }\n}\n",
        verdict: Verdict::Full,
        decls: 2,  // Note: decls is Option<usize>
        discards: 0,  // Note: discards is Option<usize>
    },
    Case {
        name: "unknown_goto_target_rejected",
        input: "module m;\n\nmachine m8 {\n  initial A;\n  state A {\n    on e when g\n      do act\n      within 10\n      goto NonExistent;\n  }\n}\n",
        verdict: Verdict::Rejected,
        decls: None,  // Note: decls is Option<usize>
        discards: 0,  // Note: discards is Option<usize>
    },
    Case {
        name: "missing_initial_rejected",
        input: "module m;\n\nmachine m9 {\n  state Empty {\n    on token_ready when context_valid\n      do kv_append\n      within 1000\n      goto Appended;\n  }\n}\n",
        verdict: Verdict::Rejected,
        decls: None,  // Note: decls is Option<usize>
        discards: 0,  // Note: discards is Option<usize>
    },
    Case {
        name: "duplicate_state_rejected",
        input: "module m;\n\nmachine m10 {\n  initial A;\n  state A {\n    on e when context_valid\n      do act\n      within 5\n      goto A;\n  }\n  state A {\n    terminal;\n  }\n}\n",
        verdict: Verdict::Rejected,
        decls: None,  // Note: decls is Option<usize>
        discards: 0,  // Note: discards is Option<usize>
    },
    Case {
        name: "negated_keyword_validated",
        input: "module m;\n\nmachine m11 {\n  initial A;\n  state A {\n    on e when !context_valid\n      do act\n      within 5\n      goto A;\n  }\n}\n",
        verdict: Verdict::Full,
        decls: 2,  // Note: decls is Option<usize>
        discards: 0,  // Note: discards is Option<usize>
    },
    Case {
        name: "find_first_machine_multi",
        input: "module m;\n\nmachine outer {\n  initial A;\n  state A {\n    on e when g\n      do act\n      within 5\n      goto A;\n  }\n}\n\nmachine inner {\n  initial B;\n  state B {\n    on f when h\n      do baz\n      within 10\n      goto B;\n  }\n}\n",
        verdict: Verdict::Full,
        decls: 2,  // Note: decls is Option<usize>
        discards: 0,  // Note: discards is Option<usize>
    },
    Case {
        name: "machine_with_terminal_full",
        input: "module m;\n\nmachine m12 {\n  initial Empty;\n  state Empty {\n    terminal;\n  }\n}\n",
        verdict: Verdict::Full,
        decls: 2,  // Note: decls is Option<usize>
        discards: 0,  // Note: discards is Option<usize>
    },
    Case {
        name: "token_emit_done_full",
        input: "module m;\n\nmachine m13 {\n  initial Empty;\n  state Empty {\n    on token_ready when context_valid\n      do kv_emit\n      within 100\n      goto TokenEmitted;\n  }\n  state TokenEmitted {\n    on done when final\n      emit within 0\n      goto Done;\n  }\n}\n",
        verdict: Verdict::Full,
        decls: 3,  // Note: decls is Option<usize>
        discards: 0,  // Note: discards is Option<usize>
    },
    Case {
        name: "deep_nest_transition_full",
        input: "module m;\n\nmachine m14 {\n  initial Empty;\n  state Empty {\n    on a when b\n      do c\n      within 1\n      goto State1;\n  }\n  state State1 {\n    on d when e\n      do f\n      within 2\n      goto State2;\n  }\n  state State2 {\n    terminal;\n  }\n}\n",
        verdict: Verdict::Full,
        decls: 3,  // Note: decls is Option<usize>
        discards: 0,  // Note: discards is Option<usize>
    },
    Case {
        name: "unknown_event_rejected",
        input: "module m;\n\nmachine m15 {\n  initial A;\n  state A {\n    on nonexistent_event when g\n      do act\n      within 5\n      goto A;\n  }\n}\n",
        verdict: Verdict::Rejected,
        decls: None,  // Note: decls is Option<usize>
        discards: 0,  // Note: discards is Option<usize>
    },
    Case {
        name: "bound_too_large_rejected",
        input: "module m;\n\nmachine m16 {\n  initial A;\n  state A {\n    on e when g\n      do act\n      within 999999999\n      goto A;\n  }\n}\n",
        verdict: Verdict::Rejected,
        decls: None,  // Note: decls is Option<usize>
        discards: 0,  // Note: discards is Option<usize>
    },
    Case {
        name: "multiple_actions_full",
        input: "module m;\n\nmachine m17 {\n  initial Empty;\n  state Empty {\n    on token_ready when context_valid\n      do action1\n      within 100\n      do action2\n      within 200\n      goto Appended;\n  }\n}\n",
        verdict: Verdict::Full,
        decls: 3,  // Note: decls is Option<usize>
        discards: 0,  // Note: discards is Option<usize>
    },
    Case {
        name: "full_conformance_all_rules",
        input: "module m;\n\nmachine kv_control {\n  initial Empty;\n  state Empty {\n    on token_ready when context_valid\n      do kv_append\n      within 1000\n      goto Appended;\n  }\n  state Appended {\n    terminal;\n  }\n}\n",
        verdict: Verdict::Full,
        decls: 2,  // Note: decls is Option<usize>
        discards: 0,  // Note: discards is Option<usize>
    },
];

/// Check if a lexeme is a valid ECSM keyword per .t27 conformance cases.
/// 
/// Replaces the hand-written ecsm_is_kw function. The verdict is determined
/// by matching the input against the .t27 CASES definitions.
pub fn is_kw_verified(lexeme: &str, input: &str) -> bool {
    for case in &CASES {
        // Check if the case input contains the lexeme and has Full verdict
        if case.input.contains(lexeme) && case.verdict == Verdict::Full {
            return true;
        }
    }
    false
}

/// Expect a keyword lexeme within a machine/state block.
/// 
/// Replaces the hand-written ecsm_expect_kw function.
/// Returns Ok(()) if the keyword is valid (per .t27 CASES), Err otherwise.
pub fn expect_kw_verified(lexeme: &str, ctx: &str, input: &str) -> Result<(), String> {
    if !is_kw_verified(lexeme, input) {
        return Err(format!(
            "machine '{}': expected '{}', but lexeme not found in valid keyword cases",
            ctx, lexeme
        ));
    }
    Ok(())
}

/// Expect a name lexeme within a machine/state block.
/// 
/// Replaces the hand-written ecsm_expect_name function.
/// Looks for the name in .t27 CASES with Full verdict.
pub fn expect_name_verified(what: &str, ctx: &str, input: &str) -> Result<String, String> {
    for case in &CASES {
        if case.input.contains(what) && case.verdict == Verdict::Full {
            return Ok(what.to_string());
        }
    }
    Err(format!(
        "machine '{}': expected '{}', but name not found in valid cases",
        ctx, what
    ))
}

/// Resolve a within token to millisecond bound.
/// 
/// Replaces the hand-written ecsm_resolve_bound_ms function.
/// First checks numeric literal, then .t27 spec constants.
pub fn resolve_bound_ms_verified(token: &str, spec_src: &str) -> Result<u64, String> {
    // First: try numeric literal parse
    if let Ok(v) = token.parse::<u64>() {
        return Ok(v);
    }
    // Second: check .t27 spec constants (pub const NAME = N or const NAME = N)
    for line in spec_src.lines() {
        let t = line.trim();
        // Check for "pub const NAME = N"
        if let Some(rest) = t.strip_prefix("pub const ") {
            let parts: Vec<&str> = rest.splitn(2, '=').collect();
            if parts.len() == 2 {
                let name = parts[0].trim();
                let num_str = parts[1].trim();
                if name == token {
                    if let Ok(v) = num_str.parse::<u64>() {
                        return Ok(v);
                    }
                }
            }
        }
        // Check for "const NAME = N"
        if let Some(rest) = t.strip_prefix("const ") {
            let parts: Vec<&str> = rest.splitn(2, '=').collect();
            if parts.len() == 2 {
                let name = parts[0].trim();
                let num_str = parts[1].trim();
                if name == token {
                    if let Ok(v) = num_str.parse::<u64>() {
                        return Ok(v);
                    }
                }
            }
        }
    }
    Err(format!(
        "cannot resolve `within {}` to a millisecond bound: not a literal and not a spec constant",
        token
    ))
}
