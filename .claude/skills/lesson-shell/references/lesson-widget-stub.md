# Lesson widget stub (copy into specs/widgets/<id>.t27)

```t27
// SPDX-License-Identifier: Apache-2.0
; Universal COURSE LESSON widget stub (copy into apps/website/specs/widgets/<id>.t27).
; Gold reference: specs/widgets/nn-relu.t27 + specs/theme/lesson_shell.t27
; Contract: specs/theme/lesson_widget_contract.t27
; Skill: ~/.claude/skills/lesson-shell/SKILL.md
; ASCII only. Words on screen = SAY_*. Numbers = K_*.
; phi^2 + 1/phi^2 = 3 | TRINITY

module widget_LESSON_ID_REPLACE;

pub const KIND : str = "widget-tool";
pub const ID : str = "LESSON_ID_REPLACE";
pub const TITLE : str = "REPLACE: short English title";
pub const DESCRIPTION : str = "REPLACE: one sentence what the learner does.";
pub const IMAGE_ALT : str = "REPLACE: share-card alt.";
pub const HOOK : str = "REPLACE: one-line hook.";
pub const CATEGORY : str = "compiler";
pub const DATA_SOURCES : [1]str = ["REPLACE: path to the math/logic .t27 this lesson measures"];
pub const READS_LOCAL_FILES : bool = false;
pub const SENDS_NOTHING : bool = true;

; --- Triptych constructor (spare parts A/B/C; shell assembles by breakpoint) ---------------
pub const SAY_TRIPTYCH_SRC : str = "./triptych.jpg";
pub const SAY_TRIPTYCH_SVG : str = "./triptych.svg";
pub const SAY_TRIPTYCH_PARTS : [3]str = ["./panel-a.svg", "./panel-b.svg", "./panel-c.svg"];
pub const K_TRIPTYCH_DARK : bool = true;
pub const SAY_TRIPTYCH_ALT : str = "REPLACE: three-panel dark engraving -- A, B, C meaning.";
; Optional when TVF clip exists (t27#14267):
; pub const SAY_TRIPTYCH_WASM : str = "./tvf.wasm";

pub const SAY_TAB_TRIPTYCH : str = "Triptych";
pub const SAY_TAB_LESSON : str = "Lesson";
pub const SAY_TAB_SPEC : str = "Spec";

; Spec tab: play embed path (required). Default embed tab = compile (shell + player.t27).
pub const SAY_PLAY_SPEC : str = "specs/PATH/TO/logic.t27";
pub const SAY_LESSON_SPEC_URL : str = "/t27/files/specs/PATH/TO/logic.t27";
pub const SAY_SPEC_CAPTION : str = "Spec \u00b7 seven backends";

pub const K_CARD_WIDTH : u16 = 1200;
pub const K_CARD_HEIGHT : u16 = 630;

; --- Lesson words (add K_* ranges/presets as needed; keep tests) ---------------------------
pub const SAY_ASK : str = "REPLACE: question the widget answers";
pub const SAY_NOTE : str = "REPLACE: short teaching note under the plot";
pub const SAY_SOURCE : str = "Logic: t27 spec PATH, compiled";

test the_card_is_the_share_size {
    assert K_CARD_WIDTH == 1200;
    assert K_CARD_HEIGHT == 630;
    assert K_CARD_WIDTH * 21 == K_CARD_HEIGHT * 40;
}

test triptych_has_three_parts {
    assert SAY_TRIPTYCH_PARTS[0] != "";
    assert SAY_TRIPTYCH_PARTS[1] != "";
    assert SAY_TRIPTYCH_PARTS[2] != "";
    assert K_TRIPTYCH_DARK;
}

test spec_path_is_set {
    assert SAY_PLAY_SPEC != "";
    assert SAY_LESSON_SPEC_URL != "";
}

```
