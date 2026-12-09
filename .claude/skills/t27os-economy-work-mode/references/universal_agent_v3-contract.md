# Compact V3 contract (promote to `specs/t27os/universal_agent_v3.t27` when VF gate allows)

```t27
// SPDX-License-Identifier: Apache-2.0
; Compact contract for UNIVERSAL AGENT PROMPT V3.
; Full prose: .claude/skills/t27os-economy-work-mode/SKILL.md
; Related: specs/claw/cost_policy.t27, model_route.t27, cursor_route.t27, specs/t27os/t27l.t27
; ASCII only. English only.
; phi^2 + 1/phi^2 = 3 | TRINITY

module t27os_universal_agent_v3;

pub const KIND : str = "agent-contract";
pub const ID : str = "t27os/universal-agent-v3";
pub const VERSION : str = "3.0";
pub const STATUS : str = "ACTIVE";

pub const CHEAPEST_PATH : [6]str = [
    "reuse_artifact",
    "local_tool",
    "free_model",
    "reduce_scope",
    "wait_capacity",
    "ask_owner_if_blocked"
];

pub const RATE_LIMIT_STATUS : str = "WAITING_RATE_LIMIT";

pub const TASK_FIELDS : [7]str = [
    "ISSUE", "GOAL", "SCOPE", "INPUT", "OUTPUT", "ACCEPTANCE", "MILESTONE"
];

pub const REPORT_FIELDS : [12]str = [
    "STATUS", "ISSUE", "MILESTONE", "ARTIFACT_PATH", "SCREENSHOT_PATH",
    "VISUAL_REGRESSION", "ACCESSIBILITY", "TESTS", "T27L_LOG",
    "MODEL_USED", "COST_TIER", "BLOCKERS"
];

pub const PRIORITY : [6]str = [
    "unblock_critical",
    "save_at_risk",
    "smallest_verifiable_artifact",
    "fix_repeated_failure",
    "improve_quality",
    "expand_scope"
];

pub const RULE_MIN_REPEATS : u8 = 2;
pub const SKILL_HOME : str = ".claude/skills/t27os-economy-work-mode/SKILL.md";
pub const MILESTONES_URL : str = "https://github.com/Trinity-S-AI-DNA/t27/milestones";

test v3_is_active {
    assert VERSION == "3.0";
    assert STATUS == "ACTIVE";
    assert RATE_LIMIT_STATUS == "WAITING_RATE_LIMIT";
    assert RULE_MIN_REPEATS == 2;
}

test v3_cheapest_path_order {
    assert CHEAPEST_PATH[0] == "reuse_artifact";
    assert CHEAPEST_PATH[2] == "free_model";
    assert CHEAPEST_PATH[5] == "ask_owner_if_blocked";
}

test v3_task_and_report_shapes {
    assert TASK_FIELDS[0] == "ISSUE";
    assert TASK_FIELDS[6] == "MILESTONE";
    assert REPORT_FIELDS[0] == "STATUS";
    assert REPORT_FIELDS[8] == "T27L_LOG";
}

test v3_priority_stability_first {
    assert PRIORITY[0] == "unblock_critical";
    assert PRIORITY[5] == "expand_scope";
}

test v3_skill_home_named {
    assert SKILL_HOME != "";
    assert MILESTONES_URL != "";
}
```
