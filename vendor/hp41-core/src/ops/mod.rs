use crate::error::HpError;
use crate::num::HpNum;
use crate::stack::{apply_lift_effect, LiftEffect};
use crate::state::{CalcState, DisplayMode};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use std::str::FromStr;

pub mod advantage;
pub mod alpha;
pub mod arithmetic;
pub mod cardreader_ops;
pub mod desktop_base;
pub mod display_ops;
pub mod flags;
pub mod hms;
pub mod indirect;
pub mod math;
pub mod math1;
pub mod print;
pub mod program;
pub mod registers;
pub mod sound;
pub mod stack_ops;
pub mod stat1;
pub mod stats;
pub mod time;
pub mod xmem;

use alpha::{op_alpha_append, op_alpha_backspace, op_alpha_clear, op_alpha_toggle};
use arithmetic::{op_add, op_div, op_mul, op_sub};
use cardreader_ops::{op_rdprgm, op_rdta, op_wdta, op_wprgm};
use math::{
    op_abs, op_acos, op_asin, op_atan, op_cos, op_exp, op_fact, op_frc, op_int, op_ln, op_log,
    op_mod, op_pct_change, op_pi, op_polar_to_rect, op_recip, op_rect_to_polar, op_rnd, op_set_deg,
    op_set_grad, op_set_rad, op_sign, op_sin, op_sq, op_sqrt, op_tan, op_tenpow, op_ypow,
};
use math1::complex::{
    op_a_pow_z, op_c_div, op_c_minus, op_c_plus, op_c_times, op_cinv, op_cos_z, op_exp_z, op_ln_z,
    op_log_z, op_magz, op_real, op_sin_z, op_tan_z, op_z_pow_1_n, op_z_pow_n, op_z_pow_w,
};
use math1::hyperbolics::{op_acosh, op_asinh, op_atanh, op_cosh, op_sinh, op_tanh};
use math1::matrix::{
    op_mat_det, op_mat_edit, op_mat_inv, op_mat_simeq, op_mat_size, op_mat_vcol, op_mat_vmat,
    op_matrix_workflow,
};
use math1::poly::{op_poly_workflow, op_roots};
use registers::{
    op_clreg, op_getkey, op_rcl, op_rcl_m, op_rcl_n, op_rcl_o, op_sto, op_sto_arith,
    op_sto_arith_stack, op_sto_m, op_sto_n, op_sto_o,
};
pub use stack_ops::backspace_entry;
use stack_ops::{op_chs, op_clx, op_enter, op_lastx, op_r_up, op_rdn, op_xy_swap};

/// STO arithmetic operation kind.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum StoArithKind {
    Add,
    Sub,
    Mul,
    Div,
}

/// Stack register target for STO arithmetic operations (STOA-03).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum StackReg {
    Y,
    Z,
    T,
    LastX,
}

/// HP-41 flag-test kind — 4 total. Used in `Op::FlagTest { kind, flag }`.
///
/// Mirrors the `TestKind` / `StoArithKind` sub-enum precedent. The `?C` variants
/// (IsSetThenClear / IsClearThenClear) ALWAYS clear the flag as a side effect,
/// regardless of the test outcome (RESEARCH A4 — strict reading of FS?C / FC?C).
/// Phase 21 (FN-FLAG-02).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum FlagTestKind {
    /// FS? — skip next step when flag is NOT set (condition: "is set"; skip-if-false).
    IsSet,
    /// FC? — skip next step when flag is NOT clear.
    IsClear,
    /// FS?C — skip if NOT set; ALWAYS clear the flag afterward (RESEARCH A4).
    IsSetThenClear,
    /// FC?C — skip if NOT clear; ALWAYS clear the flag afterward.
    IsClearThenClear,
}

/// HP-41 conditional test kind — 12 total. Used in Op::Test(TestKind).
/// D-07: single enum covers all HP-41 conditionals (symmetric with StoArithKind pattern).
/// D-08: exact variant names.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TestKind {
    XEqZero,
    XNeZero,
    XLtZero,
    XGtZero,
    XLeZero,
    XGeZero,
    XEqY,
    XNeY,
    XLtY,
    XGtY,
    XLeY,
    XGeY,
}

/// HP-41 calculator operations.
///
/// Phase 1: Add, Sub, Mul, Div, Enter, Clx, Chs, Rdn, XySwap, Lastx, PushNum
/// Phase 2: Recip, Sqrt, Sq, YPow, PctChange, Ln, Log, Exp, TenPow, Sin, Cos, Tan,
///          Asin, Acos, Atan, SetDeg, SetRad, SetGrad,
///          FmtFix, FmtSci, FmtEng, StoReg, RclReg, StoArith, Clreg,
///          AlphaToggle, AlphaAppend, AlphaClear
/// Phase 3: Lbl, Gto, Xeq, Rtn, PrgmMode, Test, Isg, Dse
/// Phase 6: SigmaPlus, SigmaMinus, Mean, Sdev, LR, Yhat, Corr, ClSigmaStat,
///          HmsToH, HToHms, HmsAdd, HmsSub
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Op {
    /// Operações básicas expostas pelo teclado desktop, inclusive endereços CV de 9 bits.
    DesktopBase(String, u16),
    DesktopText(String, bool),
    // ── Arithmetic (Phase 1) ──────────────────────────────────────────
    Add,
    Sub,
    Mul,
    Div,
    // ── Stack operations (Phase 1) ───────────────────────────────────
    Enter,
    Clx,
    Chs,
    Rdn,
    /// R↑ — roll stack up (mirror of Rdn): X←T, T←Z, Z←Y, Y←X.
    /// LiftEffect: Neutral. Does NOT update LASTX (Phase 20, D-19/D-20).
    Rup,
    XySwap,
    Lastx,
    /// PI — push the constant π (3.141592654, 10-digit rounded HP-41 hardware value).
    /// LiftEffect: Enable (Phase 20, D-08/D-10).
    Pi,
    /// Push a numeric literal onto the stack (e.g., from keyboard digit entry).
    PushNum(HpNum),
    // ── Unary math (Phase 2) ─────────────────────────────────────────
    /// INT — truncate X toward zero (integer part). LiftEffect: Enable.
    Int,
    /// RND — round X to the precision of the current display mode (FIX/SCI/ENG n).
    /// LiftEffect: Enable (via unary_result). (Phase 20, D-01/D-02/D-03)
    Rnd,
    /// FRC — fractional part of X (sign-preserving, complement of INT).
    /// LiftEffect: Enable. (Phase 20, D-15)
    Frc,
    /// ABS — absolute value of X. LiftEffect: Enable. (Phase 20, D-16)
    Abs,
    /// SIGN — sign of X: -1 / 0 / +1. LiftEffect: Enable.
    /// (Phase 20 always returns numeric; SIGN-on-ALPHA divergence is documented
    /// in Phase 25 docs per D-18.)
    Sign,
    /// FACT — factorial of integer X. Domain error for non-integer or negative X.
    /// OutOfRange for X > 69 (hardware spec, D-06).
    /// Overflow for X ≥ 28 (Decimal range cap, D-05). LiftEffect: Enable.
    Fact,
    /// 1/x — reciprocal. LiftEffect: Enable.
    Recip,
    /// √x — square root. LiftEffect: Enable.
    Sqrt,
    /// x² — square. LiftEffect: Enable.
    Sq,
    /// Y^X — Y raised to power X (binary). LiftEffect: Enable.
    YPow,
    /// MOD — Y mod X with HP-41 trunc-toward-zero convention (D-14):
    /// result = Y − X · trunc(Y/X). Sign follows Y (matches HP-41C Owner's
    /// Manual + Free42 source). Examples: `7 MOD -3 = 1`, `-7 MOD 3 = -1`.
    /// Domain error if X = 0. LiftEffect: Enable (via binary_result).
    /// (Phase 20, D-14, FN-MATH-06)
    Mod,
    /// %CH — percent change ((X−Y)/Y)×100. Stack effect: unary (Y preserved, LASTX←X). LiftEffect: Enable.
    PctChange,
    /// LN — natural logarithm. LiftEffect: Enable.
    Ln,
    /// LOG — log base 10. LiftEffect: Enable.
    Log,
    /// e^x — natural exponential. LiftEffect: Enable.
    Exp,
    /// 10^x — base-10 exponential. LiftEffect: Enable.
    TenPow,
    // ── Trig (Phase 2) ───────────────────────────────────────────────
    /// SIN — sine in current angle_mode. LiftEffect: Enable.
    Sin,
    /// COS — cosine in current angle_mode. LiftEffect: Enable.
    Cos,
    /// TAN — tangent in current angle_mode. LiftEffect: Enable.
    Tan,
    /// ASIN — arcsine, result in current angle_mode. LiftEffect: Enable.
    Asin,
    /// ACOS — arccosine, result in current angle_mode. LiftEffect: Enable.
    Acos,
    /// ATAN — arctangent, result in current angle_mode. LiftEffect: Enable.
    Atan,
    /// P→R — convert polar (Y = magnitude, X = angle in current angle_mode)
    /// to rectangular (Y = x-coord, X = y-coord). LiftEffect: Enable.
    /// Direct stack assignment; LASTX ← consumed X. (Phase 20, D-11/D-12/D-13)
    PolarToRect,
    /// R→P — convert rectangular (Y = x-coord, X = y-coord) to polar
    /// (Y = magnitude, X = angle in current angle_mode). LiftEffect: Enable.
    /// Direct stack assignment; LASTX ← consumed X. (Phase 20, D-11/D-12/D-13)
    RectToPolar,
    // ── Angle mode (Phase 2) ─────────────────────────────────────────
    /// Set angle mode to DEG. LiftEffect: Neutral.
    SetDeg,
    /// Set angle mode to RAD. LiftEffect: Neutral.
    SetRad,
    /// Set angle mode to GRAD. LiftEffect: Neutral.
    SetGrad,
    // ── Display mode (Phase 2) ───────────────────────────────────────
    /// FIX n — fixed decimal display (n = 0–9). LiftEffect: Neutral.
    FmtFix(u8),
    /// SCI n — scientific notation display (n = 0–9). LiftEffect: Neutral.
    FmtSci(u8),
    /// ENG n — engineering notation display (n = 0–9). LiftEffect: Neutral.
    FmtEng(u8),
    // ── Storage registers (Phase 2) ──────────────────────────────────
    /// STO n — store X into register n (0–99). LiftEffect: Neutral.
    StoReg(u8),
    /// RCL n — recall register n into X (0–99). LiftEffect: Enable.
    RclReg(u8),
    /// STO+/−/×/÷ n — arithmetic on register n using X. LiftEffect: Neutral.
    StoArith {
        reg: u8,
        kind: StoArithKind,
    },
    /// STO+/−/×/÷ stack-reg — arithmetic on a stack register using X. LiftEffect: Neutral.
    StoArithStack {
        kind: StoArithKind,
        stack_reg: StackReg,
    },
    /// CLREG — clear all storage registers to zero. LiftEffect: Neutral.
    Clreg,
    // ── ALPHA mode (Phase 2) ─────────────────────────────────────────
    /// ALPHA — toggle alpha_mode flag. LiftEffect: Neutral.
    AlphaToggle,
    /// Append char to alpha_reg (max 24). LiftEffect: Neutral.
    AlphaAppend(char),
    /// CLRALPHA — clear alpha_reg. LiftEffect: Neutral.
    AlphaClear,
    // ── Programming (Phase 3) ────────────────────────────────────────────
    /// LBL "name" — program label marker. No-op during execution. LiftEffect: Neutral.
    /// D-01: labels are Op::Lbl markers stored in the flat program Vec.
    Lbl(String),
    /// GTO "name" — unconditional branch to label. LiftEffect: Neutral.
    Gto(String),
    /// XEQ "name" — subroutine call (max 4 deep, D-14). LiftEffect: Neutral.
    Xeq(String),
    /// RTN — return from subroutine; terminates run if call_stack is empty. LiftEffect: Neutral.
    Rtn,
    /// PRGM — toggle prgm_mode recording flag (D-03). LiftEffect: Neutral.
    PrgmMode,
    /// Conditional test — skip next step if condition is false (D-09). LiftEffect: Neutral.
    Test(TestKind),
    /// ISG n — increment register n by step, skip next if new_current > final (D-11). LiftEffect: Neutral.
    Isg(u8),
    /// DSE n — decrement register n by step, skip next if new_current <= final (D-11). LiftEffect: Neutral.
    Dse(u8),
    // ── USER mode (Phase 5) ──────────────────────────────────────────────
    /// USER mode toggle: flip state.user_mode. LiftEffect: Neutral.
    UserMode,
    // ── ALPHA backspace (Phase 5) ────────────────────────────────────────
    /// ALPHA backspace: remove last char from alpha_reg (HP-41 ← key). LiftEffect: Neutral.
    AlphaBackspace,
    // ── Science & Engineering (Phase 6) ─────────────────────────────────
    /// Σ+ — accumulate X and Y into Σ registers R01–R06; push count n into X. LiftEffect: Enable.
    SigmaPlus,
    /// Σ− — remove X and Y from Σ registers R01–R06; push count n into X. LiftEffect: Enable.
    SigmaMinus,
    /// MEAN — push x̄ to X and ȳ to Y from Σ registers. LiftEffect: Enable.
    Mean,
    /// SDEV — push sample σx to X and σy to Y (n-1 denominator). LiftEffect: Enable.
    Sdev,
    /// L.R. — linear regression: push slope m to Y and intercept b to X. LiftEffect: Enable.
    LR,
    /// YHAT — ŷ prediction: read x from X, push ŷ into X. LiftEffect: Enable.
    Yhat,
    /// CORR — correlation coefficient r in X. LiftEffect: Enable.
    Corr,
    /// CLΣSTAT — zero Σ registers R01–R06. LiftEffect: Neutral.
    ClSigmaStat,
    /// HMS→ — convert H.MMSS to decimal hours in X. LiftEffect: Enable.
    HmsToH,
    /// →HMS — convert decimal hours in X to H.MMSS. LiftEffect: Enable.
    HToHms,
    /// HMS+ — add two H.MMSS values (Y + X), result in X with stack drop. LiftEffect: Enable.
    HmsAdd,
    /// HMS− — subtract H.MMSS values (Y − X), result in X with stack drop. LiftEffect: Enable.
    HmsSub,
    // ── Print operations (Phase 11) ─────────────────────────────────────────────
    /// PRX — print X register in current display format, right-aligned to 24 chars. LiftEffect: Neutral.
    PRX,
    /// PRA — print ALPHA register, left-aligned to 24 chars. LiftEffect: Neutral.
    PRA,
    /// PRSTK — print full stack T/Z/Y/X/LASTX/ALPHA, 6 lines, 24 chars each. LiftEffect: Neutral.
    PRSTK,
    // ── Synthetic Programming (Phase 12) ────────────────────────────────────
    /// GETKEY — push last key code (HP-41 row×10+col) to X. LiftEffect: Enable.
    GetKey,
    /// NULL — true no-op; does not modify any state. LiftEffect: Neutral.
    Null,
    /// STO M — store X into hidden register M. LiftEffect: Neutral.
    StoM,
    /// STO N — store X into hidden register N. LiftEffect: Neutral.
    StoN,
    /// STO O — store X into hidden register O. LiftEffect: Neutral.
    StoO,
    /// RCL M — recall hidden register M into X. LiftEffect: Enable.
    RclM,
    /// RCL N — recall hidden register N into X. LiftEffect: Enable.
    RclN,
    /// RCL O — recall hidden register O into X. LiftEffect: Enable.
    RclO,
    /// SyntheticByte(u8) — synthetic op inserted via hex modal. At execution time,
    /// dispatches to the corresponding Op via `synthetic_byte_to_op()` lookup.
    /// LiftEffect: varies (delegates to the mapped op).
    SyntheticByte(u8),
    // ── Card Reader ─────────────────────────────────────────────────────────
    /// WDTA — write data registers R00..R(SIZE-1) to the card named in the
    /// ALPHA register. Stages a `CardOpRequest::WriteData` for the frontend
    /// to drain. Empty ALPHA → `HpError::AlphaData`. LiftEffect: Neutral.
    Wdta,
    /// RDTA — read a data card named in ALPHA and replace data registers.
    /// Stages a `CardOpRequest::ReadData`. LiftEffect: Neutral.
    Rdta,
    /// WPRGM — write current program to the `.raw` card named in ALPHA.
    /// Stages a `CardOpRequest::WriteProgram`. LiftEffect: Neutral.
    Wprgm,
    /// RDPRGM — read a `.raw` card named in ALPHA and insert its ops
    /// (replace if program empty, else insert after PC). LiftEffect: Neutral.
    Rdprgm,
    // ── Phase 21: Flags ──────────────────────────────────────────────────────
    /// SF n — set flag n (0..=55). LiftEffect: Neutral.
    SfFlag(u8),
    /// CF n — clear flag n (0..=55). LiftEffect: Neutral.
    CfFlag(u8),
    /// FS? / FC? / FS?C / FC?C n — conditional flag test (run_loop skips next
    /// step on false; `?C` variants also always-clear). LiftEffect: Neutral.
    /// Interactive dispatch is a no-op (mirrors `Op::Test` precedent — no next
    /// program step at the keyboard). Phase 21 (FN-FLAG-02).
    FlagTest {
        kind: FlagTestKind,
        flag: u8,
    },
    // ── Phase 21: Display Control ────────────────────────────────────────────
    /// VIEW n — show formatted value of register n (0..=99). LiftEffect: Neutral.
    /// Phase 21 (FN-DISP-01).
    View(u8),
    /// AVIEW — show ALPHA register on display (24-char truncate). LiftEffect: Neutral.
    /// Phase 21 (FN-DISP-02).
    AView,
    /// PROMPT — show ALPHA on display; inside `run_loop`, also `break` execution.
    /// LiftEffect: Neutral. Phase 21 (FN-DISP-03). Full STOP/resume deferred to Phase 22.
    Prompt,
    /// AON — enable ALPHA auto-display (set system flag 48, HP-42S compat).
    /// LiftEffect: Neutral. Phase 21 (FN-DISP-04).
    Aon,
    /// AOFF — disable ALPHA auto-display (clear system flag 48).
    /// LiftEffect: Neutral. Phase 21 (FN-DISP-04).
    Aoff,
    /// CLD — explicit clear of `display_override`. LiftEffect: Neutral.
    /// Phase 21 (FN-DISP-05).
    Cld,
    // ── Phase 21: Sound ──────────────────────────────────────────────────────
    /// BEEP — push `BEEP` event to event_buffer. LiftEffect: Neutral.
    /// Phase 21 (FN-SOUND-01).
    Beep,
    /// TONE n — push `TONE n` event to event_buffer (n=0..=9).
    /// LiftEffect: Neutral. Phase 21 (FN-SOUND-02).
    Tone(u8),
    // ── Phase 22: Program control (D-22.1, D-22.4, D-22.15, D-22.22) ────────
    /// STOP — halt program execution. Inside `run_loop`, breaks the loop without
    /// writing to `display_override` (unlike `Op::Prompt`). Interactive dispatch
    /// is a Neutral no-op (D-22.5). LiftEffect: Neutral. Phase 22 (FN-PROG-01).
    Stop,
    /// PSE — pause: write formatted X to `display_override` AND push "PAUSE 1000"
    /// into `state.event_buffer`. Does NOT break run_loop — execution continues.
    /// Frontend reads the event marker and inserts a ~1s delay before refresh.
    /// LiftEffect: Neutral. Phase 22 (FN-PROG-02, D-22.4).
    Pse,
    /// GTO IND nn — indirect branch through register nn. The pointer is the
    /// truncated integer part of `state.regs[nn]`; non-integer values reject
    /// with `HpError::InvalidOp`. Phase 22 ships an inline resolver — Phase 24
    /// will extract the shared `resolve_indirect()` helper. Programming-only:
    /// interactive dispatch returns `InvalidOp`. LiftEffect: Neutral.
    /// Phase 22 (FN-PROG-06, D-22.15).
    GtoInd(u8),
    /// XEQ IND nn — indirect subroutine call through register nn. Pre-mutation
    /// 4-deep call_stack guard (returns `HpError::CallDepth` before any state
    /// change). Pointer extracted by the same integer-truncate-then-equality-
    /// check pattern as `Op::GtoInd`. No card-reader builtin fallback (the
    /// label is a numeric string only). Programming-only: interactive dispatch
    /// returns `InvalidOp`. LiftEffect: Neutral. Phase 22 (FN-PROG-07, D-22.15).
    XeqInd(u8),
    // ── Phase 22: Program editing (D-22.7, D-22.8, D-22.9, D-22.10) ─────────
    /// CLP "name" — clear program from `Op::Lbl(name)` to the next `Op::Lbl(_)`
    /// (or end-of-Vec if no further LBL). After deletion, `state.pc` repositions
    /// to the start of the deleted block (clamped to `state.program.len()` —
    /// Pitfall 6). Missing label → `HpError::InvalidOp`. Documented divergence
    /// from HP-41 hardware: real device uses END/.END. markers; we use next-LBL
    /// because the flat-Vec model has no explicit END marker. Gated on
    /// `state.prgm_mode == true` (D-22.10). LiftEffect: Neutral.
    /// Phase 22 (FN-PROG-03, D-22.7).
    Clp(String),
    /// DEL nnn — delete `nnn` program steps starting at `state.pc`. `nnn` is
    /// silently clamped to `min(nnn, program.len() - state.pc)`; `nnn == 0` OR
    /// `state.pc == program.len()` → no-op. `state.pc` is UNCHANGED (the drain
    /// shifts the tail down so pc naturally points at the next step). Gated
    /// on `state.prgm_mode == true` (D-22.10). LiftEffect: Neutral.
    /// Phase 22 (FN-PROG-04, D-22.9).
    Del(u8),
    /// INS — insert `Op::Null` (no-op placeholder, Phase 12) at `state.pc`.
    /// `state.pc` is UNCHANGED — the cursor still points at the freshly
    /// inserted Null. Gated on `state.prgm_mode == true` (D-22.10).
    /// LiftEffect: Neutral. Phase 22 (FN-PROG-05, D-22.8).
    Ins,
    // ── Phase 22: Memory & stack management (D-22.11..13) ────────────────────
    /// SIZE nnn — resize `state.regs` to nnn ∈ [1, 319]. AMENDED D-22.11 /
    /// OQ-2: `nnn == 0` silently clamps to 1 (documented divergence from real
    /// HP-41 which accepts `SIZE 000`); `nnn > 319` returns `HpError::InvalidOp`.
    /// Shrinking truncates the tail (hardware-faithful "MEM LOST"); growing
    /// zero-fills new slots; overlapping range preserves values.
    /// `u16` because 319 > u8::MAX. LiftEffect: Neutral. Phase 22 (FN-MEM-01).
    Size(u16),
    /// CLA — clear ALPHA register. Hardware-faithful HP-41 display name
    /// (program listings show "CLA", not "CLRALPHA"). Delegates to
    /// `op_alpha_clear` — same body as legacy `Op::AlphaClear`. The two
    /// variants COEXIST: `Op::Cla` is the hardware-faithful display alias
    /// and `Op::AlphaClear` (display "CLRALPHA") stays in the enum for
    /// v1.0 save-file backward compat (Pitfall 8 — do NOT consolidate).
    /// LiftEffect: Neutral. Phase 22 (FN-MEM-02, D-22.13).
    Cla,
    /// CLST — clear stack: zero X, Y, Z, T. PRESERVES `state.stack.lastx`
    /// AND `state.stack.lift_enabled` (D-22.14 invariant). The preservation
    /// of LASTX is the critical divergence from `Op::Clreg` (which only
    /// clears regs, not the stack). The preservation of `lift_enabled`
    /// follows from `LiftEffect::Neutral` — `apply_lift_effect(Neutral)`
    /// is a no-op for `lift_enabled`. Verified by sentinel test
    /// `test_clst_preserves_lastx_and_lift_enabled` in
    /// `hp41-core/tests/phase22_memory_ops.rs`.
    /// LiftEffect: Neutral. Phase 22 (FN-MEM-03, D-22.14).
    Clst,
    /// PACK — documented no-op + Neutral lift. Real HP-41 PACK compacts
    /// program memory by removing gaps from in-place edits; our flat-Vec
    /// program model has no gaps to compact, so PACK is a no-op. This is
    /// a deliberate divergence flagged in D-22.12 — implementing it
    /// meaningfully would require introducing gaps into `state.program`
    /// (deferred backlog candidate).
    /// LiftEffect: Neutral. Phase 22 (FN-MEM-04, D-22.12).
    Pack,
    /// CATALOG n — hardware-faithful HP-41 CATALOG (AMENDED D-22.16 / OQ-1
    /// Option B). `n == 0` OR `n >= 5` → `HpError::InvalidOp`. Output is
    /// written to `state.print_buffer` (Phase 11 drain channel) with 24-char
    /// width: header `-- CATALOG n --`, payload, footer `-- END --`.
    ///
    /// CAT 1: programs — iterate `state.program`, emit `LBL <name>  <steps>`
    ///   line per `Op::Lbl`. Step count = distance to next LBL or
    ///   `program.len()` for the last labelled block.
    /// CAT 2 (XROM modules), CAT 3 (HP-IL), CAT 4 (peripherals) — none
    ///   in this emulator → single "NOT AVAILABLE" payload line.
    ///
    /// LiftEffect: Neutral. Phase 22 (FN-MEM-05, D-22.16 AMENDED).
    Catalog(u8),
    /// ASN "name" key_code — record a key assignment (AMENDED D-22.18 /
    /// OQ-3 Option A, FN-KEY-01).
    ///
    /// If `name` is empty: removes the assignment for `key_code`
    /// (`state.assignments.remove(&key_code)` — silent no-op if absent).
    /// Otherwise: inserts/overwrites (`state.assignments.insert(key_code, name)`).
    ///
    /// `key_code` uses HP-41 row×10+col encoding (1-indexed; same as
    /// `last_key_code` and `keycode_to_hp41_code`). Any u8 is accepted —
    /// frontend (CLI / GUI keyboard layer in Phase 25/26) restricts to the
    /// hardware key-code domain.
    ///
    /// Hardware-faithful semantics: `ASN "" 11` undoes `ASN "SIN" 11`.
    ///
    /// Late-binding (D-22.19): hp41-core stores the assignment as a String;
    /// resolution (parse-as-Op vs LBL search) happens at USER-mode dispatch
    /// in Phase 25/26.
    ///
    /// LiftEffect: Neutral. Phase 22 (FN-KEY-01, D-22.18 AMENDED).
    Asn {
        name: String,
        key_code: u8,
    },
    // ── Phase 23: ALPHA-register operations (D-23.12) ────────────────────────
    /// ARCL nn — append register-N's formatted value to the ALPHA register.
    /// Reads from `state.text_regs[reg]` if present (packed-text shadow from
    /// a prior ASTO), else formats `state.regs[reg]` via `format_hpnum`
    /// (respects the current FIX/SCI/ENG display mode — SC#1). 24-char
    /// silent-discard cap. Out-of-range `reg` → `HpError::InvalidOp` BEFORE
    /// any text_regs lookup (W-2 strengthening of D-23.3; T-23-01).
    /// LiftEffect: Neutral. Phase 23 (FN-ALPHA-01, D-23.3).
    Arcl(u8),
    /// ASTO nn — pack the first 6 chars of the ALPHA register into
    /// `state.text_regs[reg]` and zero the numeric slot `regs[reg]` (no-drift
    /// invariant, paired with D-23.4 sidecar-clearing in op_sto / op_sto_arith
    /// / op_clreg). The ALPHA register itself is NOT modified. Out-of-range
    /// `reg` → `HpError::InvalidOp` BEFORE the sidecar write (atomicity).
    /// LiftEffect: Neutral. Phase 23 (FN-ALPHA-02, D-23.2).
    Asto(u8),
    /// ATOX — pop the first ALPHA char and push its Unicode codepoint into X
    /// (capped at 255 via `.min(255)` — D-23.10 8-bit cap). Empty ALPHA pushes
    /// 0. The lift is Enable (mirrors `op_pi`'s lift-then-push idiom): X→Y,
    /// Y→Z, Z→T BEFORE the new code is written into X. ALPHA mutation uses
    /// `chars()` (multibyte-safe per Phase 2 invariant). HP-41 hardware glyphs
    /// 128..=255 are NOT preserved by the round-trip — documented divergence.
    /// LiftEffect: Enable. Phase 23 (FN-ALPHA-03, D-23.10).
    Atox,
    /// XTOA — convert X mod 256 to a character and append it to ALPHA. Codes
    /// 0..=127 append as ASCII; 128..=255 append as `'?'` (HP-41 upper-ASCII
    /// glyphs are not in our String/UTF-8 model — D-23.11 documented divergence).
    /// 24-char ALPHA cap silently discards the append on overflow (Phase 2
    /// invariant, mirrors `op_alpha_append`). X is NOT consumed.
    /// LiftEffect: Neutral. Phase 23 (FN-ALPHA-04, D-23.11).
    Xtoa,
    /// AROT — rotate ALPHA by X chars (positive = left rotation, negative =
    /// right rotation via `rem_euclid` — D-23.8). Empty ALPHA is a no-op
    /// preserving X. |N| > len is normalised by `rem_euclid(len)`. Non-integer
    /// X is silently truncated toward zero (faithful HP-41CV per D-23.9 —
    /// stricter than POSA which rejects). X is NOT consumed.
    /// LiftEffect: Neutral. Phase 23 (FN-ALPHA-05, D-23.8 / D-23.9).
    Arot,
    /// POSA — single-char POSA (D-23.7). X must be an integer ASCII codepoint
    /// in 0..=127 — non-integer X or out-of-range X returns `HpError::InvalidOp`
    /// (stricter than AROT's silent-truncate per D-23.7 vs D-23.9). The result
    /// REPLACES X: position of the first matching char in ALPHA (0-indexed),
    /// or `-1` if not found (SC#5 explicit wording — other HP-41 sources
    /// return haystack length; we pick -1). Multi-char POSA is deferred to
    /// v3.x per D-23.6 (requires typed-stack `x_text` shadow channel).
    /// LiftEffect: Disable. Phase 23 (FN-ALPHA-06, D-23.7).
    Posa,
    // -- Phase 24: Indirect Addressing (FN-IND-01, FN-IND-02) -------------
    // Every variant delegates to its direct-form counterpart via
    // `crate::ops::indirect::resolve_indirect`. Family naming pattern: `<Name>Ind(u8)`.
    // Inherits sidecar (D-23.4), atomicity (D-22.x), and lift-effect from
    // the delegated direct op (D-24.4 -- no replication).
    /// STO IND nn -- store X into the register pointed to by `state.regs[nn]`'s
    /// integer part. LiftEffect: Neutral (inherited from `op_sto`). Inherits
    /// the D-23.4 text_regs sidecar clear and D-22.11.1 bounds via delegation.
    /// Phase 24 (FN-IND-01).
    StoInd(u8),
    /// RCL IND nn -- recall `regs[regs[nn].int_part]` into X.
    /// LiftEffect: Enable (inherited from `op_rcl`). Phase 24 (FN-IND-01).
    RclInd(u8),
    /// STO+/-/x// IND nn -- arithmetic via the indirect register address.
    /// LiftEffect: Neutral (inherited from `op_sto_arith`). Kind reuse mirrors
    /// the `Op::StoArith` shape exactly (tuple-variant family pattern, D-24.7).
    /// Phase 24 (FN-IND-01).
    StoArithInd(u8, StoArithKind),
    /// ISG IND nn -- increment register at the resolved indirect address and
    /// skip next step on counter exit. LiftEffect: Neutral (inherited from
    /// `op_isg`). Skip semantics live in `run_loop`, not `dispatch`. Phase 24
    /// (FN-IND-01).
    IsgInd(u8),
    /// DSE IND nn -- decrement register at the resolved indirect address and
    /// skip next step on counter exit. LiftEffect: Neutral (inherited from
    /// `op_dse`). Skip semantics live in `run_loop`. Phase 24 (FN-IND-01).
    DseInd(u8),
    /// SF IND nn -- set the flag whose number is `regs[nn]`'s integer part.
    /// LiftEffect: Neutral (inherited from `op_sf`). Inherits the `< 56`
    /// flag-bounds check via delegation. Phase 24 (FN-IND-01).
    SfFlagInd(u8),
    /// CF IND nn -- clear the flag whose number is `regs[nn]`'s integer part.
    /// LiftEffect: Neutral (inherited from `op_cf`). Phase 24 (FN-IND-01).
    CfFlagInd(u8),
    /// FS? / FC? / FS?C / FC?C IND nn -- conditional flag test on the flag
    /// whose number is `regs[ind_reg]`'s integer part. Interactive dispatch
    /// is a Neutral no-op (mirrors `Op::FlagTest` precedent -- no next program
    /// step at the keyboard). Skip / always-clear semantics live in `run_loop`.
    /// STRUCT variant per D-24.6, mirroring `Op::FlagTest { kind, flag }`.
    /// LiftEffect: Neutral. Phase 24 (FN-IND-01).
    FlagTestInd {
        kind: FlagTestKind,
        ind_reg: u8,
    },
    /// ARCL IND nn -- append the formatted value of `regs[regs[nn]]` to the
    /// ALPHA register. LiftEffect: Neutral (inherited from `op_arcl`).
    /// Inherits the text_regs sidecar read path. Phase 24 (FN-IND-01).
    ArclInd(u8),
    /// ASTO IND nn -- pack the first 6 ALPHA chars into `regs[regs[nn]]`'s
    /// packed-text shadow and zero the numeric slot. LiftEffect: Neutral
    /// (inherited from `op_asto`). Phase 24 (FN-IND-01).
    AstoInd(u8),
    /// VIEW IND nn -- display the VALUE of `regs[regs[nn]]` (NOT the pointer
    /// register). LiftEffect: Neutral (inherited from `op_view`). R9
    /// mitigation: `op_view_ind` delegates to `op_view(state, resolved_addr)`,
    /// so the display shows the resolved register's contents. Phase 24
    /// (FN-IND-01).
    ViewInd(u8),
    // ── Phase 28: Hyperbolics (Plan 28-02) ────────────────────────────────────
    /// SINH — hyperbolic sine. Angle-mode-independent. LiftEffect: Enable.
    /// XROM Math Pac I (HP 00041-90034). No domain restriction; Overflow for extreme magnitudes.
    Sinh,
    /// COSH — hyperbolic cosine. Angle-mode-independent. LiftEffect: Enable.
    /// XROM Math Pac I (HP 00041-90034). No domain restriction; Overflow for extreme magnitudes.
    Cosh,
    /// TANH — hyperbolic tangent. Angle-mode-independent. LiftEffect: Enable.
    /// XROM Math Pac I (HP 00041-90034). Saturates to ±1 for large |X| (not an error).
    Tanh,
    /// ASINH — inverse hyperbolic sine. Angle-mode-independent. LiftEffect: Enable.
    /// XROM Math Pac I (HP 00041-90034). No domain restriction.
    Asinh,
    /// ACOSH — inverse hyperbolic cosine. Angle-mode-independent. LiftEffect: Enable.
    /// XROM Math Pac I (HP 00041-90034). Domain: X >= 1.0; X < 1.0 → HpError::Domain.
    Acosh,
    /// ATANH — inverse hyperbolic tangent. Angle-mode-independent. LiftEffect: Enable.
    /// XROM Math Pac I (HP 00041-90034). Domain: |X| < 1.0; |X| >= 1.0 → HpError::Domain.
    Atanh,
    // ── Phase 28: Complex Stack Arithmetic (Plan 28-03) ────────────────────
    /// C+ — complex addition: ζ' = ζ + τ where ζ=X+iY, τ=Z+iT.
    /// T-replicate: new Z and T get old T. LiftEffect: Enable.
    /// Sets complex_mode = true (D-28.2 auto-on). CMPLX-02 / HP 00041-90034.
    CPlus,
    /// C- — complex subtraction: ζ' = ζ - τ.
    /// T-replicate: new Z and T get old T. LiftEffect: Enable.
    /// Sets complex_mode = true (D-28.2 auto-on). CMPLX-03 / HP 00041-90034.
    CMinus,
    /// C× — complex multiplication: ζ' = ζ · τ = (XZ-YT) + i(XT+YZ).
    /// T-replicate: new Z and T get old T. LiftEffect: Enable.
    /// Sets complex_mode = true (D-28.2 auto-on). CMPLX-04 / HP 00041-90034.
    CTimes,
    /// C÷ — complex division: ζ' = ζ / τ = ((XZ+YT) + i(YZ-XT)) / (Z²+T²).
    /// Zero-divisor guard BEFORE any mutation: Z=0 AND T=0 → HpError::DivideByZero.
    /// T-replicate: new Z and T get old T. LiftEffect: Enable.
    /// Sets complex_mode = true (D-28.2 auto-on). CMPLX-05 / HP 00041-90034.
    CDiv,
    /// REAL — deactivate complex mode (CMPLX-18 / D-28.3).
    /// Sets complex_mode = false. Stack untouched. LiftEffect: Neutral.
    /// UX extension — NOT in Math Pac I OM 1979; documented divergence per D-28.3.
    Real,
    // ── Phase 28: Complex Functions (Plan 28-04) ────────────────────────────
    /// MAGZ — complex magnitude |ζ| = sqrt(X²+Y²). Writes to X; Y unchanged.
    /// LiftEffect: Disable. Sets complex_mode = true. CMPLX-06 / HP 00041-90034 ~p.25.
    Magz,
    /// CINV — complex inverse 1/(X+iY). DivideByZero on (0,0) (pre-mutation guard).
    /// LiftEffect: Disable. Sets complex_mode = true. CMPLX-07 / HP 00041-90034 ~p.25.
    Cinv,
    /// Z↑N — complex integer-exponent power: ζ^N via repeated multiply. N=X, base=Y+iZ.
    /// LiftEffect: Disable. Sets complex_mode = true. CMPLX-14 / HP 00041-90034 ~p.26.
    ZpowN,
    /// Z↑1/N — complex N-th root: r^(1/N)·cis(θ/N). N=X, base=Y+iZ. (0,0)→(0,0).
    /// LiftEffect: Disable. Sets complex_mode = true. CMPLX-15 / HP 00041-90034 ~p.26.
    Zpow1N,
    /// E↑Z — complex exponential: e^X·(cos(Y)+i·sin(Y)).
    /// LiftEffect: Disable. Sets complex_mode = true. CMPLX-10 / HP 00041-90034 ~p.25.
    ExpZ,
    /// LNZ — complex natural log: ln|ζ| + i·arg(ζ). Domain on (0,0) (CMPLX-11).
    /// LiftEffect: Disable. Sets complex_mode = true. CMPLX-11 / HP 00041-90034 ~p.26.
    LnZ,
    /// SINZ — complex sine: sin(X)·cosh(Y) + i·cos(X)·sinh(Y).
    /// LiftEffect: Disable. Sets complex_mode = true. CMPLX-08 / HP 00041-90034 ~p.26.
    SinZ,
    /// COSZ — complex cosine: cos(X)·cosh(Y) - i·sin(X)·sinh(Y).
    /// LiftEffect: Disable. Sets complex_mode = true. CMPLX-09 / HP 00041-90034 ~p.26.
    CosZ,
    /// TANZ — complex tangent: sin(z)/cos(z). Domain at cos(z)=0 singularity (CMPLX-13).
    /// LiftEffect: Disable. Sets complex_mode = true. CMPLX-13 / HP 00041-90034 ~p.26.
    TanZ,
    /// A↑Z — complex power a^z = exp(z·ln(a)). a=τ, z=ζ. Domain on a=(0,0) (CMPLX-16).
    /// Binary: T-replicate. LiftEffect: Enable. CMPLX-16 / HP 00041-90034 ~p.26.
    ApowZ,
    /// LOGZ — complex log base 10: LNZ/ln(10). Domain on (0,0). CMPLX-12.
    /// LiftEffect: Disable. Sets complex_mode = true. CMPLX-12 / HP 00041-90034 ~p.26.
    LogZ,
    /// Z↑W — complex power z^w = exp(w·LnZ). z=ζ, w=τ. Domain on (0,0)^w with Re(w)≤0 (CMPLX-17).
    /// Binary: T-replicate. LiftEffect: Enable. CMPLX-17 / HP 00041-90034 ~p.26.
    ZpowW,
    // ── Phase 28: POLY / ROOTS (Plan 28-05) ────────────────────────────────────
    /// POLY — polynomial root-finder master entry. Opens modal workflow (DegreePrompt →
    /// CoefficientPrompt → Ready). Sets state.modal_program + state.modal_prompt.
    /// LiftEffect: Neutral. POLY-01 / HP 00041-90034 Chapter 7.
    PolyWorkflow,
    /// ROOTS — polynomial root executor. Reads coefficients from R00..R(degree).
    /// Outputs roots to state.print_buffer in U=u/V=v/U=u/-V=-v format (POLY-04).
    /// LiftEffect: Neutral. POLY-02 / HP 00041-90034 Chapter 7.
    Roots,
    // ── Phase 28: MATRIX (Plan 28-06) ────────────────────────────────────────
    /// MATRIX — master matrix workflow entry: opens ORDER=? modal (MatrixWorkflow).
    /// Sets modal_program = Matrix(OrderPrompt); matrix_active_reg = 15.
    /// LiftEffect: Neutral. MAT-01 / HP 00041-90034 Chapter 3.
    MatrixWorkflow,
    /// SIZE — returns matrix order N from R14 to X.
    /// LiftEffect: Enable. MAT-02 / HP 00041-90034 Chapter 3.
    MatSize,
    /// VMAT — displays all matrix elements in column-major order via print_buffer.
    /// Format: "A{r},{c}={val}" per element. LiftEffect: Neutral. MAT-03.
    MatVmat,
    /// EDIT — opens matrix edit mode (ROW↑COL=? prompt).
    /// LiftEffect: Neutral. MAT-04 / HP 00041-90034 Chapter 3.
    MatEdit,
    /// DET — LU determinant with partial pivoting; result in X.
    /// LiftEffect: Enable. MAT-05 / HP 00041-90034 Chapter 3, p. 14.
    MatDet,
    /// INV — Gauss-Jordan inversion in place; singular → "NO SOLUTION" modal_prompt.
    /// Singularity threshold: INV_EPSILON = 1e-10 (ADR-003, Plan 28-01).
    /// LiftEffect: Neutral. MAT-06/MAT-07 / HP 00041-90034 Chapter 3, p. 23.
    MatInv,
    /// SIMEQ — solves [A|b]; solution at R(N+1)..R(2N); sets flag 5 on success.
    /// Singular → "NO SOLUTION" modal_prompt. LiftEffect: Neutral.
    /// MAT-08/MAT-10/MAT-11 / HP 00041-90034 Chapter 3, p. 28.
    MatSimeq,
    /// VCOL — displays B-vector elements R(N+1)..R(2N) via print_buffer.
    /// Format: "B{n}={val}" per element. LiftEffect: Neutral. MAT-09.
    MatVcol,
    // ── Phase 28: INTG (Plan 28-07) ────────────────────────────────────────────
    /// INTG — numerical integration via adaptive Simpson rule with user-supplied LBL function.
    ///
    /// Dispatch arm (interactive / outside run_loop): returns `HpError::InvalidOp`.
    /// run_loop arm: calls `op_integ_run_loop(state, program)` which re-enters run_loop
    /// for each sample point (C-28.5 / user-callback re-entrancy).
    ///
    /// Pre-mutation guards (XROM-08 / ADR-002 / Pitfall 4):
    /// 1. Strict-reject nested INTG/SOLVE/DIFEQ → InvalidOp BEFORE mutation.
    /// 2. call_stack.len() >= 4 → CallDepth BEFORE mutation.
    /// 3. n_subdivisions > 32768 → Domain (INTG-07).
    ///
    /// Convergence threshold: 5e-(n+1) where n = display-mode digit count (ADR-004).
    /// Max evaluations: 32768 per INTG call (OM p. 37).
    /// LiftEffect: Enable (pushes result to X on completion). INTG-01..08 / HP 00041-90034 Ch.3.
    Integ,
    // ── Phase 28: DIFEQ (Plan 28-09) ────────────────────────────────────────────
    /// DIFEQ — 4th-order Runge-Kutta differential equation solver with user-supplied ODE function.
    ///
    /// Master entry: opens 5- or 6-prompt modal depending on ORDER:
    /// - ORDER=1 (5 prompts): FUNCTION NAME? / ORDER=? / STEP SIZE=? / X0=? / Y0=?
    /// - ORDER=2 (6 prompts): adds Y'0=? for initial derivative condition
    ///
    /// Then runs 4th-order Runge-Kutta integration per OM Chapter 7.
    ///
    /// Dispatch arm returns `HpError::InvalidOp`; run_loop arm calls `op_difeq_run_loop`.
    ///
    /// Pre-mutation guards (XROM-08 FINAL 3-state form / ADR-002 / Pitfall 4):
    /// 1. Strict-reject: integ_state OR solve_state OR difeq_state → InvalidOp BEFORE mutation.
    ///    This is the FINAL canonical 3-state guard (D-28.7 / PATTERNS lines 531-534).
    ///    Plan 28-09 is the last plan to grow this guard; unchanged in subsequent plans.
    /// 2. call_stack.len() >= 4 → CallDepth BEFORE mutation.
    ///
    /// User callback per DIFEQ-04:
    /// - ORDER=1: f(x, y) — user LBL receives x in X, y in Y; returns f in X.
    /// - ORDER=2: f(x, y, y') — user LBL receives x in X, y in Y, y' in Z; returns f in X.
    ///
    /// Step-by-step output per DIFEQ-05: each RK4 step pushes "X=<v> Y=<v> [Y'=<v>]" to print_buffer.
    ///
    /// Source: HP-41C Math Pac I OM (HP 00041-90034, 1979), Chapter 7 "Differential Equations".
    Difeq,
    // ── Phase 28: SOLVE (Plan 28-08) ────────────────────────────────────────────
    /// SOLVE — modified secant root-finder with user-supplied LBL function.
    ///
    /// Master entry: opens 3-prompt modal (FUNCTION NAME? / GUESS 1=? / GUESS 2=?),
    /// then runs modified-secant iteration. Dispatch arm returns `HpError::InvalidOp`;
    /// run_loop arm calls `op_solve_run_loop(state, program)`.
    ///
    /// Pre-mutation guards (XROM-08 / ADR-002 / SOLV-08 / Pitfall 4):
    /// 1. Strict-reject nested INTG/SOLVE/DIFEQ → InvalidOp BEFORE mutation.
    /// 2. call_stack.len() >= 4 → CallDepth BEFORE mutation.
    ///
    /// Three termination paths (SOLV-04 / PATTERNS line 537) written to print_buffer:
    /// - "ROOT IS <v>" — convergence achieved
    /// - "ROOT IS BETWEEN <v1> AND <v2>" — sign change but not narrowable
    /// - "NO ROOT FOUND" — 100-iteration cap reached (SOLV-07)
    ///
    /// Source: HP-41C Math Pac I OM (HP 00041-90034, 1979), Chapter 6.
    Solve,
    /// SOL — SOLVE sub-entry that bypasses the 3-prompt modal.
    ///
    /// Reads user_label from `state.alpha_reg`, x1 from R00, x2 from R01
    /// (scratch convention per SOLV-05). If alpha_reg is empty, returns InvalidOp.
    /// Dispatch arm returns `HpError::InvalidOp`; run_loop arm calls `op_sol_run_loop`.
    ///
    /// Source: HP-41C Math Pac I OM (HP 00041-90034, 1979), Chapter 6, p. 38.
    Sol,
    // ── Phase 28: FOUR (Plan 28-10) ─────────────────────────────────────────────
    /// FOUR — Fourier analysis program.
    ///
    /// Master entry: opens 3-prompt modal (NO. SAMPLES=? / NO. FREQ=? / 1ST COEFF=?),
    /// then iterates Y1=?..YN=? sample input. On completion computes DFT coefficients.
    /// RECT? toggle (FOUR-03) chooses rectangular (aₙ, bₙ) or polar (cₙ, φₙ) form.
    /// Scratch registers R00–R26 per FOUR-05. USER-mode E-key evaluates series at t.
    ///
    /// Source: HP-41C Math Pac I OM (HP 00041-90034, 1979), FOUR program.
    Four,
    // ── Phase 28: Triangle Solvers (Plan 28-10) ────────────────────────────────
    /// SSS — Triangle solver: three sides → three angles via Law of Cosines.
    /// Source: HP-41C Math Pac I OM p.46 (TRI-01).
    TriSss,
    /// ASA — Triangle solver: Angle-Side-Angle → remaining sides/angle.
    /// Source: HP-41C Math Pac I OM p.46 (TRI-02).
    TriAsa,
    /// SAA — Triangle solver: Side-Angle-Angle → remaining sides/angle.
    /// Source: HP-41C Math Pac I OM p.46 (TRI-03).
    TriSaa,
    /// SAS — Triangle solver: Side-Angle-Side → third side and remaining angles.
    /// Source: HP-41C Math Pac I OM p.46 (TRI-04).
    TriSas,
    /// SSA — Triangle solver: Side-Side-Angle (AMBIGUOUS CASE).
    /// May have 0, 1, or 2 solutions per OM display sequence (TRI-05).
    /// Source: HP-41C Math Pac I OM p.46 (TRI-05).
    TriSsa,
    // ── Phase 28: TRANS — Coordinate Transforms (Plan 28-10) ──────────────────
    /// TRANS — 2D coordinate transform: rotation + translation.
    /// A-entry: init (x₀, y₀, θ) per TRANS-01. C=forward, E=inverse per TRANS-02.
    /// Source: HP-41C Math Pac I OM, TRANS program (TRANS-01..02).
    Trans2d,
    /// T3D — 3D coordinate transform via Rodrigues' rotation formula.
    /// A-entry: origin per TRANS-03. B-entry: axis (a, b, c, θ). C=forward, E=inverse.
    /// Source: HP-41C Math Pac I OM, TRANS program (TRANS-03..04).
    /// "T3D" mnemonic disambiguates from 2D TRANS in xrom_resolve (Plan 28-10 decision).
    Trans3d,

    // ── Phase 33 Plan 33-04: Closed-form non-parametric Ops ────────────────
    /// ΣSPEAR — Spearman rank correlation coefficient (closed-form).
    ///
    /// Consumes the existing v1.x R01–R06 Σ-register block populated by
    /// `op_sigma_plus`. The user accumulates `d² = (rank_x − rank_y)²`
    /// values as single-variable Σ+ samples; ΣSPEAR computes
    /// `ρ_s = 1 − 6·Σd² / (n·(n²−1))` from R02 (Σx = Σd²) and R03 (n).
    ///
    /// Closed-form — no iteration, no distribution-function call,
    /// no modal prompt. Smallest footprint program in the Pac (SIZE 003).
    ///
    /// Source: HP-41C Stat 1 Pac OM 00041-90030 §ΣSPEAR (p. 64).
    SigmaSpear,
    /// ΣXSQEV — Chi-square goodness-of-fit with observed + expected counts.
    ///
    /// Reads `k` (number of categories) from R00 and the interleaved
    /// observed/expected pairs starting at R01 (O₀, E₀, O₁, E₁, ...).
    /// Computes `χ² = Σ (O − E)² / E` and pushes the result onto stack X.
    ///
    /// Domain error: `k < 1`, `k > STAT1_XSQEV_KMAX` (= 3 for SIZE 008),
    /// or any expected value `E_i == 0` (chi-square is undefined when
    /// expected = 0).
    ///
    /// Closed-form — no iteration over a convergence loop, just a fixed
    /// k-bounded accumulator (k ≤ STAT1_XSQEV_KMAX, no cancel check
    /// required). Standard goodness-of-fit df = k − 1; the p-value is
    /// the downstream caller's responsibility (chain via ΣCHISQD).
    ///
    /// Source: HP-41C Stat 1 Pac OM 00041-90030 §ΣXSQEV (p. 55).
    SigmaXsqev,
    /// ΣEFXSQ — Chi-square goodness-of-fit with expected PROPORTIONS.
    ///
    /// Reads `k` from R00 and interleaved observed/proportion pairs from
    /// R01 (O₀, p₀, O₁, p₁, ...). Computes `Σf = Σ O_i`, converts each
    /// `p_i` to an expected count `E_i = Σf · p_i` (in place, mutating
    /// R02/R04/R06 per OM convention), then applies the same
    /// `χ² = Σ (O − E)² / E` reducer as `SigmaXsqev`.
    ///
    /// Validates `|Σ p_i − 1.0| ≤ 1e-9` (OM "Inputs" sum-to-1 contract);
    /// returns `HpError::Domain` for out-of-tolerance proportion sums or
    /// for any `p_i ≤ 0`. Silent renormalization would produce silently
    /// wrong χ² values per Pitfall 21.
    ///
    /// Source: HP-41C Stat 1 Pac OM 00041-90030 §ΣEFXSQ (p. 55).
    SigmaEfxsq,

    // ── Phase 33 Plan 33-05: Univariate / weighted summary Ops ─────────────
    /// ΣBSTAT — Univariate extended summary (closed-form).
    ///
    /// Reads `n = R03`, `Σx = R02`, `Σx² = R01` from the existing v1.x
    /// Σ-register block populated by `op_sigma_plus`. Pushes the
    /// coefficient of variation `CV_x = σ_x / μ_x` to stack X (Bessel-
    /// corrected sample standard deviation divided by sample mean) and
    /// the sample mean `μ_x = Σx / n` to Y.
    ///
    /// Closed-form — no iteration, no distribution-function call, no
    /// modal prompt. Consumes existing R01–R06 read-only; no Stat-1
    /// extended-register slots required.
    ///
    /// Errors: `InvalidOp` for `n < 2` or `μ_x == 0`; `Domain` for
    /// degenerate variance via `checked_sqrt`.
    ///
    /// SPEC.md Req. 7 drift documented at module level in
    /// `stat1::basic_stats` — see `33-05-SUMMARY.md`.
    ///
    /// Source: HP-41C Stat 1 Pac OM 00041-90030 §ΣBSTAT (p. 11).
    SigmaBstat,
    /// ΣBSTG — Bivariate weighted summary (closed-form).
    ///
    /// Treats the v1.x R01–R06 Σ-block as (data, weight) pairs: each Σ+
    /// call accumulates one (x_i, w_i) pair so that R06 = Σ(x_i·w_i),
    /// R05 = Σw_i, R02 = Σx_i. Pushes the weighted mean
    /// `μ_w = R06 / R05` to stack X and the unweighted mean
    /// `μ_x = R02 / R03` to Y.
    ///
    /// Closed-form — no iteration. Consumes R01–R06 read-only.
    ///
    /// Errors: `InvalidOp` for `n == 0` or `Σw == 0`.
    ///
    /// Source: HP-41C Stat 1 Pac OM 00041-90030 §ΣBSTG (p. 11–14).
    SigmaBstg,

    // ── Phase 33 Plan 33-05: Curve-fit accumulators (delegate pattern) ──────
    /// ΣLIN — Linear curve-fit accumulator `ŷ = a + b·x`.
    ///
    /// Identity transform — pure delegate to
    /// [`crate::ops::stats::op_sigma_plus`]. User calls XEQ "ΣLIN" once
    /// per (x, y) point with x in Y, y in X (v1.x Σ+ convention). After
    /// accumulation, the v1.x `op_lr` extracts slope and intercept from
    /// R01–R06.
    ///
    /// Closed-form delegate — no iteration, no modal prompt.
    ///
    /// Source: HP-41C Stat 1 Pac OM 00041-90030 §ΣLIN (p. 35).
    SigmaLin,
    /// ΣEXP — Exponential curve-fit accumulator `ŷ = a·e^(b·x)`.
    ///
    /// Linearizes via `ln ŷ = ln a + b·x`. Transforms the Y channel
    /// (`state.stack.x` per HP-41 Σ+ convention) by `ln` then delegates
    /// to [`crate::ops::stats::op_sigma_plus`]. After accumulation,
    /// `op_lr` extracts (b, ln a); final `a = e^intercept`.
    ///
    /// Errors: `Domain` if y ≤ 0; SIZE-floor / Overflow from delegate.
    ///
    /// Source: HP-41C Stat 1 Pac OM 00041-90030 §ΣEXP (p. 35).
    SigmaExp,
    /// ΣLOGI — Logarithmic curve-fit accumulator `ŷ = a + b·ln x`.
    ///
    /// Linearizes via the substitution `u = ln x`. Transforms the X
    /// channel (`state.stack.y` per Σ+ convention) by `ln` then
    /// delegates to [`crate::ops::stats::op_sigma_plus`]. After
    /// accumulation, `op_lr` extracts (b, a) directly.
    ///
    /// Errors: `Domain` if x ≤ 0; SIZE-floor / Overflow from delegate.
    ///
    /// Source: HP-41C Stat 1 Pac OM 00041-90030 §ΣLOGI (p. 35).
    SigmaLogi,
    /// ΣPOW — Power curve-fit accumulator `ŷ = a·x^b`.
    ///
    /// Linearizes via `ln ŷ = ln a + b·ln x`. Transforms BOTH X and Y
    /// channels by `ln` then delegates to
    /// [`crate::ops::stats::op_sigma_plus`]. After accumulation,
    /// `op_lr` extracts (b, ln a); final `a = e^intercept`.
    ///
    /// Errors: `Domain` if x ≤ 0 OR y ≤ 0; SIZE-floor / Overflow from
    /// delegate.
    ///
    /// Source: HP-41C Stat 1 Pac OM 00041-90030 §ΣPOW (p. 35).
    SigmaPow,

    // ── Phase 33 Plan 33-06: ΣMMTUG / ΣMMTGD third + fourth moments ────────
    /// ΣMMTUG — Ungrouped third + fourth moment accumulator.
    ///
    /// Per-call accumulator: consumes `x` from stack X and updates the
    /// Σ-block extended with `Σx³` (R07 = `STAT1_MMTUG_CUBE_REG`) and
    /// `Σx⁴` (R08 = `STAT1_MMTUG_QUAD_REG`). Σx, Σx², n are updated via
    /// delegation to [`crate::ops::stats::op_sigma_plus`] (anti-duplication
    /// per PATTERNS.md Pattern 4). Central moments + skewness γ₁ +
    /// excess kurtosis γ₂ are extracted from the accumulated block via
    /// the public helper `crate::ops::stat1::moments::compute_moments`.
    ///
    /// STAT-UNI-04 [C] correction-key round-trip: `op_sigma_minus` was
    /// extended in this plan to mirror every register written by ΣMMTUG.
    ///
    /// Source: HP-41C Stat 1 Pac OM 00041-90030 §ΣMMTUG (p. 15).
    SigmaMmtug,
    /// ΣMMTGD — Grouped (frequency-weighted) variant of ΣMMTUG.
    ///
    /// Per-call accumulator: consumes `x` from stack X and frequency
    /// count `f` from stack Y, contributing `f·xᵏ` to Σxᵏ for k = 1..4
    /// and updating n = Σf. All five Σ-block writes happen atomically
    /// in one block (no `op_sigma_plus` delegate — the delegate has no
    /// frequency-weighting API).
    ///
    /// Source: HP-41C Stat 1 Pac OM 00041-90030 §ΣMMTGD (p. 15).
    SigmaMmtgd,

    // ── Phase 33 Plan 33-06: ANOVA family (one-way / two-way / ANCOVA) ─────
    /// ΣAOVONE — One-way ANOVA F-ratio across k groups.
    ///
    /// Reads `k` (group count) from R00, the grand sum / sum-of-squares
    /// / N from R01..R03, and per-group blocks (Σxᵢ, Σxᵢ², nᵢ, scratch)
    /// at stride 4 from `STAT1_AOV_GROUP_BASE_REG` (R04). Computes
    /// SSB = Σ nᵢ·(x̄ᵢ − x̄)², SSW = Σ(Σxᵢ² − nᵢ·x̄ᵢ²), df_between = k−1,
    /// df_within = N − k, and F = (SSB / df_between) / (SSW / df_within).
    ///
    /// Pushes F to stack X with `LiftEffect::Enable`. Tolerance: 1e-9
    /// closed-form per SPEC.md Req. 11.
    ///
    /// Source: HP-41C Stat 1 Pac OM 00041-90030 §ΣAOVONE (p. 20).
    SigmaAovone,
    /// ΣAOVTWO — Two-way ANOVA (no replications) row + column F-ratios.
    ///
    /// Reads r×c data per OM register layout (R01..R<n>) plus marginal
    /// row/column sums. Computes SS_total, SS_row, SS_col, SS_error;
    /// df_row = r − 1, df_col = c − 1, df_error = (r − 1)(c − 1);
    /// F_row = (SS_row / df_row) / (SS_error / df_error), and F_col
    /// analogously. Pushes (F_col, F_row) (F_col to X, F_row to Y).
    ///
    /// Tolerance: 1e-7 iterative per SPEC.md Req. 12 (cross-product sums).
    ///
    /// Source: HP-41C Stat 1 Pac OM 00041-90030 §ΣAOVTWO (p. 23).
    SigmaAovtwo,
    /// ΣANOCOV — One-way ANCOVA (analysis of covariance) F-ratio.
    ///
    /// Per OM 00041-90030 §ΣANOCOV (p. 28): reads per-group (x, y) pairs
    /// where x = covariate, y = response (NPS ZA-3 convention), computes
    /// pooled within-group regression coefficient
    /// b_w = SSxy_within / SSxx_within, adjusts response SSE by removing
    /// covariate effect, and returns F-ratio of adjusted between-group
    /// vs adjusted within-group mean squares.
    ///
    /// Tolerance: 1e-7 iterative per SPEC.md Req. 13.
    ///
    /// Source: HP-41C Stat 1 Pac OM 00041-90030 §ΣANOCOV (p. 28); cross-
    /// check against NPS55-84-003 §ZA-3.
    SigmaAnocov,

    // ── Phase 33 Plan 33-06: Contingency-table χ² Ops ──────────────────────
    /// ΣCTKKK — General r×c contingency-table χ².
    ///
    /// Reads r from R00, c from R01, and the row-major cell matrix from
    /// R02 onward (cell (i,j) at R02 + i·c + j). Computes row sums Rᵢ,
    /// column sums Cⱼ, grand total T, expected counts E_ij = (Rᵢ·Cⱼ)/T,
    /// and χ² = ΣΣ (O_ij − E_ij)² / E_ij. Pushes χ² to stack X.
    ///
    /// Tolerance: 1e-9 closed-form per SPEC.md Req. 28.
    ///
    /// Source: HP-41C Stat 1 Pac OM 00041-90030 §ΣCTKKK (p. 60).
    SigmaCtkkk,
    /// ΣCTKK — Smaller-table contingency-table χ² (cap 2×2).
    ///
    /// Same algorithm as ΣCTKKK but with a 2×2 dimension cap per OM
    /// p. 60. Pushes χ² to stack X.
    ///
    /// Tolerance: 1e-9 closed-form per SPEC.md Req. 29.
    ///
    /// Source: HP-41C Stat 1 Pac OM 00041-90030 §ΣCTKK (p. 60).
    SigmaCtkk,

    // ── Phase 33 Plan 33-07: Student-t hypothesis tests ─────────────────────
    /// ΣPTST — One-sample Student-t test.
    ///
    /// Reads μ₀ (hypothesized mean) from stack X. Reads Σx² = R01,
    /// Σx = R02, n = R03 from the existing v1.x R01–R06 Σ-block
    /// (D-03 layout). Computes:
    ///
    /// ```text
    ///   x̄  = Σx/n
    ///   s² = (Σx² − n·x̄²) / (n−1)  (Bessel-corrected)
    ///   t  = (x̄ − μ₀) / √(s²/n)
    ///   df = n − 1
    ///   p  = I_{ν/(ν+t²)}(ν/2, 1/2)  (two-sided via beta_regularized_f64)
    /// ```
    ///
    /// Pushes p (lands at Y) then t (lands at X) per the op_mean
    /// push-twice convention. LiftEffect: Enable.
    ///
    /// Tolerance: 1e-7 iterative per SPEC.md Req. 46 (chained through
    /// distributions::beta_regularized_f64).
    ///
    /// Source: HP-41C Stat 1 Pac OM 00041-90030 §ΣPTST (p. 52).
    SigmaPtst,

    /// ΣTSTAT — Pooled-variance two-sample Student-t test.
    ///
    /// **Welch's t-test (unequal variance) is EXPLICITLY excluded** per
    /// SPEC.md Req. 25 + REQUIREMENTS.md Out-of-Scope. Pooled-variance
    /// only. Reads per-group accumulators (Σx², Σx, n) from the
    /// OM-traceable register layout (G1 at R01–R03, G2 at R07–R09;
    /// see `stat1::mod` STAT1_TSTAT_G*_*_REG named consts). Computes:
    ///
    /// ```text
    ///   s²_p = ((n₁−1)·s₁² + (n₂−1)·s₂²) / (n₁ + n₂ − 2)   POOLED
    ///   t    = (x̄₁ − x̄₂) / √(s²_p · (1/n₁ + 1/n₂))
    ///   df   = n₁ + n₂ − 2  (INTEGER)
    ///   p    = I_{ν/(ν+t²)}(ν/2, 1/2)                       (two-sided)
    /// ```
    ///
    /// Pushes p (lands at Y) then t (lands at X) with LiftEffect::Enable.
    /// Sign convention: t = x̄₁ − x̄₂ (matches `scipy.stats.ttest_ind`
    /// with `equal_var=True`).
    ///
    /// Tolerance: 1e-7 iterative per SPEC.md Req. 46 (chained through
    /// distributions::beta_regularized_f64).
    ///
    /// Source: HP-41C Stat 1 Pac OM 00041-90030 §ΣTSTAT (p. 52).
    SigmaTstat,

    // ── Phase 33 Plan 33-08: ΣMLRXY — 2-predictor multiple linear regression ──
    /// ΣMLRXY — 2-predictor multiple linear regression (`y = b₀ + b₁·x₁ +
    /// b₂·x₂`). Reads 9 sufficient statistics (n, Σy, Σx₁, Σx₂, Σx₁², Σx₂²,
    /// Σx₁x₂, Σx₁y, Σx₂y) from `STAT1_MLRXY_*_REG` (named consts in
    /// `stat1::mod`); solves the 3×3 normal equations via the
    /// `stat1::regression::solve_normal_equations` self-contained Gauss
    /// elimination with partial pivoting (SPEC.md Req. 21 LOCKS no
    /// `ops::math1::matrix::*` imports). Pushes (b₀ → Z, b₁ → Y, b₂ → X)
    /// with LiftEffect::Enable on each push.
    ///
    /// Tolerance: 1e-7 iterative per SPEC.md Req. 19 / 46.
    /// Source: HP-41C Stat 1 Pac OM 00041-90030 §ΣMLRXY (p. 40).
    SigmaMlrxy,

    // ── Phase 33 Plan 33-08: ΣMLRXYZ — 3-predictor multiple linear regression ──
    /// ΣMLRXYZ — 3-predictor multiple linear regression
    /// (`y = b₀ + b₁·x₁ + b₂·x₂ + b₃·x₃`). Reads 14 sufficient statistics
    /// from `STAT1_MLRXYZ_*_REG`; solves the 4×4 normal equations via the
    /// same self-contained Gauss elimination as ΣMLRXY. Pushes (b₀ → T,
    /// b₁ → Z, b₂ → Y, b₃ → X) with LiftEffect::Enable on each push.
    ///
    /// Tolerance: 1e-7 iterative per SPEC.md Req. 20 / 46.
    /// Source: HP-41C Stat 1 Pac OM 00041-90030 §ΣMLRXYZ (p. 43).
    SigmaMlrxyz,

    // ── Phase 33 Plan 33-08: ΣPOLYP — polynomial regression workflow ────────
    /// ΣPOLYP — polynomial regression modal opener
    /// (`y = a₀ + a₁·x + ... + a_d·x^d`).
    ///
    /// Opens at `Stat1Step::PolypDegreePrompt(0)` with prompt `DEGREE=?`
    /// (SPEC.md Req. 22 OM-override: literal string not locked, only the
    /// modal-prompt-driven workflow shape). On submit, `submit_step` reads
    /// d from X (1 ≤ d ≤ `STAT1_POLYP_DEGREE_MAX = 5`), stores in
    /// `STAT1_POLYP_DEGREE_REG`, and invokes the private
    /// `compute_polyp_coefficients` helper to fit the pre-populated
    /// higher-power Σ sums via (d+1)×(d+1) normal equations + the same
    /// self-contained Gauss elimination as ΣMLRXY/Z. Coefficients are
    /// stored at `STAT1_POLYP_COEF_BASE_REG`..+d+1 (read by ΣPOLYC for
    /// Horner eval).
    ///
    /// LiftEffect: Neutral on modal open; Enable on result push (compute
    /// step pushes the leading coefficient a_d to X).
    ///
    /// Tolerance: 1e-7 iterative per SPEC.md Req. 22 / 46.
    /// Source: HP-41C Stat 1 Pac OM 00041-90030 §ΣPOLYP (p. 47).
    SigmaPolypWorkflow,

    // ── Phase 33 Plan 33-08: ΣPOLYC — Horner evaluation ─────────────────────
    /// ΣPOLYC — Horner evaluation of the most-recent ΣPOLYP coefficient set.
    ///
    /// Reads d from `STAT1_POLYP_DEGREE_REG` and coefficients a_0..a_d
    /// from `STAT1_POLYP_COEF_BASE_REG`..+d+1; reads evaluation point x
    /// from stack X. Computes ŷ via Horner's method (single-pass multiply-
    /// add chain — NOT iterative). Pushes ŷ to X with LiftEffect::Enable.
    ///
    /// Tolerance: 1e-9 closed-form per SPEC.md Req. 23 / 46.
    /// Source: HP-41C Stat 1 Pac OM 00041-90030 §ΣPOLYC (p. 48).
    SigmaPolyc,

    // ── Phase 33 Plan 33-03: ΣNORMD 3-mode dispatcher ──────────────────────
    /// ΣNORMD — Normal-distribution three-mode modal opener.
    ///
    /// Opens at `Stat1Step::NormdModeChoice` with prompt `ΣNORMD MODE?`.
    /// User enters mode index in X (1 = CDF, 2 = PDF, 3 = inverse) and
    /// presses R/S; `submit_step(NormdModeChoice)` in
    /// `crate::ops::stat1::modal` dispatches to the appropriate
    /// `op_sigma_normd_eval_*` evaluator:
    ///
    /// - CDF: closed-form upper-tail `Q(x) = 1 − Φ(x)` via
    ///   `rust_decimal::MathematicalOps::norm_cdf`.
    /// - PDF: closed-form `φ(x)` via
    ///   `rust_decimal::MathematicalOps::checked_norm_pdf`.
    /// - Inverse: iterative path — Acklam (AS 241) closed-form start
    ///   from `distributions::norm_cdf_inv_f64`, then up to 50 Newton
    ///   refinement steps gated by `state.cancel_requested` and the
    ///   display-mode-tied `quantile_threshold(state.display_mode)`.
    ///   Errors: `Canceled` on user cancel, `ConvergenceFailed` on
    ///   iter-cap (SPEC.md Req. 34).
    ///
    /// LiftEffect: `Neutral` on open, `Enable` on result push (closed-form
    /// modal-eval pattern).
    ///
    /// Source: HP-41C Stat 1 Pac OM 00041-90030 §ΣNORMD (p. 67).
    SigmaNormdWorkflow,

    // ── Phase 33 Plan 33-03: ΣCHISQD ν-prompt + PDF/CDF dispatcher ─────────
    /// ΣCHISQD — Chi-square distribution two-step modal opener.
    ///
    /// Opens at `Stat1Step::ChisqdNuPrompt` with prompt `ν=?`. User
    /// enters ν (positive integer degrees-of-freedom) in X and presses
    /// R/S; `submit_step(ChisqdNuPrompt)` stashes ν in `state.stack.t`
    /// (D-33.5 — no new transient CalcState field) and transitions to
    /// `ChisqdModeChoice` with prompt `ΣCHISQD MODE?`. User then enters
    /// the χ² statistic x in Y, mode index in X (1 = PDF, 2 = CDF), and
    /// `submit_step(ChisqdModeChoice)` reads mode, drops X, recovers ν
    /// from T, dispatches to:
    ///
    /// - PDF: closed-form `f(x; ν) = x^(ν/2−1)·exp(−x/2) / (2^(ν/2)·Γ(ν/2))`
    ///   via Decimal + `distributions::ln_gamma`.
    /// - CDF: iterative `P(x; ν) = gamma_regularized_f64(ν/2, x/2)`
    ///   wrapped with a per-call `cancel_requested` gate.
    ///
    /// LiftEffect: `Neutral` on open, `Enable` on result push.
    ///
    /// Source: HP-41C Stat 1 Pac OM 00041-90030 §ΣCHISQD (p. 71).
    SigmaChisqdWorkflow,

    // ── Phase 33 Plan 33-08: RAND / SEED — emulator extension (D-33.4) ──────
    /// RAND — pseudorandom uniform [0, 1) via LCG `r ← FRC(9821·r +
    /// 0.211327)` (NPS p. 21 community formula, Don Malm / HP-65 User's
    /// Library). Reads + writes `state.rand_seed`; pushes new value to
    /// stack X with LiftEffect::Enable. Decimal-exact (no f64 conversion);
    /// deterministic from any seed.
    ///
    /// Source: emulator extension (D-33.4 / SPEC.md Req. 35) — not in OM.
    Rand,
    /// SEED — open the `SEED?` modal; on submit, copies stack-X into
    /// `state.rand_seed`. LiftEffect::Neutral on open. Submit handled
    /// by `stat1::modal::submit_step(SeedPrompt)`.
    ///
    /// Source: emulator extension (D-33.4 / SPEC.md Req. 36) — not in OM.
    Seed,

    // ── Phase 38 (v3.2): Time Module (XROM 26) ───────────────────────────────
    // Phase 38 sanctioned CI break in hp41-cli/hp41-gui (non-exhaustive patterns)
    // — Phase 39 closes item 3 (CLI op_display_name), Phase 41 closes item 4 (GUI).
    /// ADATE — Append formatted date to ALPHA register (per Flag 31 mode).
    TimeAdate,
    /// ALMCAT — Alarm catalog browsing mode.
    TimeAlmcat,
    /// ALMNOW — Trigger all past-due alarms immediately.
    TimeAlmnow,
    /// ATIME — Append formatted time to ALPHA register (12/24h per clock_12h).
    TimeAtime,
    /// ATIME24 — Append formatted time in 24-hour format to ALPHA register.
    TimeAtime24,
    /// CLK12 — Set 12-hour clock display mode.
    TimeClk12,
    /// CLK24 — Set 24-hour clock display mode.
    TimeClk24,
    /// CLKT — Enable continuous time-only display.
    TimeClkt,
    /// CLKTD — Enable continuous time+date display.
    TimeClktd,
    /// CLOCK — Disable continuous clock display.
    TimeClock,
    /// CORRECT — Apply clock accuracy correction from stack X.
    TimeCorrect,
    /// DATE — Read current date to stack X (per Flag 31 format).
    TimeDate,
    /// DATE+ — Add X days to date in Y, push result to X.
    TimeDatePlus,
    /// DDAYS — Compute days between dates in Y and X.
    TimeDdays,
    /// DMY — Set DMY date mode (Flag 31 set).
    TimeDmy,
    /// DOW — Day-of-week for date in X.
    TimeDow,
    /// MDY — Set MDY date mode (Flag 31 clear).
    TimeMdy,
    /// RCLAF — Recall alarm flags (count) to stack X.
    TimeRclaf,
    /// RCLALM — Recall next alarm entry to stack.
    TimeRclalm,
    /// RCLSW — Recall stopwatch elapsed time to stack X.
    TimeRclsw,
    /// RUNSW — Start the stopwatch.
    TimeRunsw,
    /// SETAF — Set alarm flags from stack X.
    TimeSetaf,
    /// SETDATE — Set clock date from stack X (opens SetDatePrompt modal).
    TimeSetdate,
    /// SETIME — Set clock time from stack X (opens SetTimePrompt modal).
    TimeSetime,
    /// SETSW — Set (preset) stopwatch accumulated time from stack X.
    TimeSetsw,
    /// STOPSW — Stop (pause) the stopwatch.
    TimeStopsw,
    /// SW — Enter stopwatch keyboard display mode.
    TimeSw,
    /// T+X — Add X seconds to the clock time offset.
    TimeTplusx,
    /// TIME — Read current time to stack X (HH.MMSScc format).
    TimeTime,
    /// XYZALM — Set alarm from stack X (time) and ALPHA (type/message).
    TimeXyzalm,
    /// CLALMA — Clear all alarms.
    TimeClalma,
    /// CLALMX — Clear one alarm entry by index X.
    TimeClalmx,
    /// CLRALMS — Clear all alarms (alias for CLALMA).
    TimeClralms,
    /// SWPT — Split/lap: record current elapsed as split reference.
    TimeSwpt,
    /// STPW — Stop and reset the stopwatch (full reset to Idle).
    TimeStpw,

    // ── Phase 43 (v3.3): Advantage Pac (XROM 22 + XROM 24) ─────────────────
    // Phase 43 sanctioned CI break — Phase 44 closes item 3, Phase 46 closes item 4.

    // ADV CONV (XROM 22) — binary/octal/hex I/O and bitwise operations
    /// BININ — enter binary integer from ALPHA register into X.
    AdvBinin,
    /// BINVIEW — display X as 36-bit binary in ALPHA register.
    AdvBinview,
    /// OCTIN — enter octal integer from ALPHA register into X.
    AdvOctin,
    /// HEXIN — enter hexadecimal integer from ALPHA register into X.
    AdvHexin,
    /// HEXVIEW — display X as hexadecimal in ALPHA register.
    AdvHexview,
    /// CVTVIEW — display conversions of X (binary/octal/hex).
    AdvCvtview,
    /// NOT — bitwise NOT of X using 36-bit word size.
    AdvNot,
    /// AND — bitwise AND of X and Y using 36-bit word size.
    AdvAnd,
    /// OR — bitwise OR of X and Y using 36-bit word size.
    AdvOr,
    /// XOR — bitwise XOR of X and Y using 36-bit word size.
    AdvXor,
    /// ROTXY — rotate X left/right by Y bit positions within 36-bit word.
    AdvRotxy,
    /// BIT? — test bit Y of X.
    AdvBitTest,

    // ADV MTRX (XROM 22) — matrix element access, lifecycle, and reductions
    /// I+ — increment current row index by 1.
    AdvIPlus,
    /// I- — decrement current row index by 1.
    AdvIMinus,
    /// J+ — increment current column index by 1.
    AdvJPlus,
    /// J- — decrement current column index by 1.
    AdvJMinus,
    /// MR — matrix recall element at (I,J).
    AdvMr,
    /// MS — matrix store X into element at (I,J).
    AdvMs,
    /// MRIJ — matrix recall with I/J from Y/X.
    AdvMrij,
    /// MSIJ — matrix store with I/J from Y/X.
    AdvMsij,
    /// MSIJR — matrix store with I/J from Y/X with auto-increment row.
    AdvMsijr,
    /// MRC+ — recall column-element at (I,J) then increment J.
    AdvMrcPlus,
    /// MRC- — recall column-element at (I,J) then decrement J.
    AdvMrcMinus,
    /// MRR+ — recall row-element at (I,J) then increment I.
    AdvMrrPlus,
    /// MRR- — recall row-element at (I,J) then decrement I.
    AdvMrrMinus,
    /// MSR+ — store row-element at (I,J) then increment I.
    AdvMsrPlus,
    /// MSC+ — store column-element at (I,J) then increment J.
    AdvMscPlus,
    /// MSWAP — swap elements between two matrix positions.
    AdvMswap,
    /// MNAME? — push name of current matrix onto ALPHA register.
    AdvMnameQuery,
    /// DIM? — push rows and cols of current matrix.
    AdvDimQuery,
    /// MATDIM — dimension/re-dimension current matrix.
    AdvMatdim,
    /// MP — matrix pointer: set I and J from Y and X.
    AdvMp,
    /// PIV — pivot element at (I,J) by partial-pivoting.
    AdvPiv,
    /// R<>R — exchange rows I and Y in current matrix.
    AdvRExchangeR,
    /// R>R? — skip-if-row-index-not-equal.
    AdvRGtRQuery,
    /// SUM — sum of all elements in current matrix.
    AdvSum,
    /// SUMAB — sum of absolute values of all elements.
    AdvSumab,
    /// MAX — maximum element of current matrix.
    AdvMax,
    /// MAXAB — maximum absolute-value element.
    AdvMaxab,
    /// MIN — minimum element of current matrix.
    AdvMin,
    /// RMAXAB — maximum absolute value in current row.
    AdvRmaxab,
    /// RNRM — row-norm of current matrix.
    AdvRnrm,
    /// RSUM — sum of current row elements.
    AdvRsum,
    /// FNRM — Frobenius norm of current matrix.
    AdvFnrm,

    // ADV MTRX (XROM 22) — linear algebra
    /// MDET — determinant of current square matrix.
    AdvMdet,
    /// MINV — in-place matrix inverse.
    AdvMinv,
    /// MSYS — solve linear system Ax = b.
    AdvMsys,
    /// M*M — multiply two named matrices.
    AdvMMulM,
    /// MAT+ — add two named matrices element-wise.
    AdvMatPlus,
    /// MAT- — subtract two named matrices element-wise.
    AdvMatMinus,
    /// MAT*c — multiply matrix by scalar X.
    AdvMatScalarMul,
    /// MAT/c — divide matrix by scalar X.
    AdvMatScalarDiv,
    /// TRNPS — transpose current matrix in-place.
    AdvTrnps,
    /// MMOVE — copy elements of source matrix into destination matrix.
    AdvMmove,

    // ADV MTRX (XROM 22) — complex matrix operations
    /// C<>C — exchange complex elements between two matrix positions.
    AdvCExchangeC,
    /// CMAXAB — maximum absolute-value complex element.
    AdvCmaxab,
    /// CNRM — complex Frobenius norm.
    AdvCnrm,
    /// CSUM — sum of complex elements.
    AdvCsum,
    /// YC+C — add scalar complex to every element.
    AdvYcPlusC,

    // ADV MTRX (XROM 22) — matrix workflow modals
    /// MATRX — open matrix-operation-choice modal.
    AdvMatrx,
    /// MTR — open target-matrix-name modal.
    AdvMtr,
    /// MEDIT — enter real-matrix element-editing loop.
    AdvMedit,
    /// CMEDIT — enter complex-matrix element-editing loop.
    AdvCmedit,

    // ADV MATH (XROM 24) — complex extensions
    /// e^Z — complex exponential e^(X+iY).
    AdvExpZ,
    /// LNZ — complex natural logarithm ln(X+iY).
    AdvLnZ,
    /// LOG Z — complex base-10 logarithm.
    AdvLogZ,
    /// Z^N — raise complex Z to integer power N.
    AdvZPowN,
    /// Z^(1/N) — nth complex root of Z.
    AdvZPow1n,
    /// Z^W — complex power Z^W.
    AdvZPowW,
    /// Z^(1/W) — complex root Z^(1/W).
    AdvZPow1w,
    /// |Z| — complex modulus.
    AdvMagz,
    /// SIN Z — complex sine.
    AdvSinZ,
    /// COS Z — complex cosine.
    AdvCosZ,
    /// TAN Z — complex tangent.
    AdvTanZ,
    /// A^Z — complex power a^Z.
    AdvAPowZ,
    /// ADV C+ — complex addition.
    AdvCPlus,
    /// ADV C- — complex subtraction.
    AdvCMinus,
    /// ADV CINV — complex reciprocal.
    AdvCinv,
    /// ADV C* — complex multiplication.
    AdvCMul,
    /// ADV C/ — complex division.
    AdvCDiv,
    /// AIP — convert ALPHA integer string to real number.
    AdvAip,

    // ADV MATH (XROM 24) — polynomial evaluation and root finding
    /// PLY — evaluate polynomial using Horner's method.
    AdvPly,
    /// RTS — recall roots computed by PLY.
    AdvRts,

    // ADV MATH (XROM 24) — solvers
    /// FSOLVE — solve f(x)=0 using Brent's method.
    AdvFsolve,
    /// FINTG — numerically integrate f(x) from Y to X.
    AdvFintg,
    /// FDIFEQ — integrate ODE system dy/dt = f(t, y).
    AdvFdifeq,
    /// FROOT — find a root near X using secant/Newton iteration.
    AdvFroot,
    /// FSOLVE run-loop — called on each re-entry from program execution.
    AdvFsolveRunLoop,
    /// FINTG run-loop — called on each re-entry from program execution.
    AdvFintgRunLoop,
    /// FDIFEQ run-loop — called on each re-entry from program execution.
    AdvFdifeqRunLoop,

    // ADV MATH (XROM 24) — curve fitting
    /// CFIT — clear curve-fit statistical accumulators.
    AdvCfit,
    /// AS — add a (X,Y) data point to curve-fit accumulators.
    AdvAs,
    /// DS — remove a (X,Y) data point from curve-fit accumulators.
    AdvDs,
    /// BFIT — choose the best-fitting model.
    AdvBfit,
    /// FIT — compute curve-fit parameters.
    AdvFit,
    /// Y?X — estimate Y from X using current curve-fit model.
    AdvYQueryX,
    /// SZ? — push current sample size (n) onto the stack.
    AdvSzQuery,

    // ADV MATH (XROM 24) — vector operations
    /// V+ — add two vectors element-wise.
    AdvVPlus,
    /// V- — subtract two vectors element-wise.
    AdvVMinus,
    /// DOT — dot product of two vectors.
    AdvDot,
    /// CROSS — cross product of two 3-vectors.
    AdvCross,
    /// VC — recall vector from current matrix row.
    AdvVc,
    /// VS — store stack elements as vector into current matrix row.
    AdvVs,
    /// VR — rotate vector components.
    AdvVr,
    /// VE — enter vector components via modal prompt.
    AdvVe,
    /// VXY — extract X and Y components of vector.
    AdvVxy,
    /// UV — normalize a vector to unit vector.
    AdvUv,
    /// |V| — Euclidean magnitude of vector.
    AdvVMag,
    /// V* — scale vector by scalar X.
    AdvVStar,
    /// VD — divide vector by scalar X.
    AdvVd,
    /// TR — vector trace (sum of diagonal elements).
    AdvTr,

    // ADV TVM (XROM 24) — Time Value of Money
    /// TVM — open TVM register-entry workflow.
    AdvTvm,
    /// TVM N — store X into TVM N register.
    AdvTvmN,
    /// TVM PV — store X into TVM PV register.
    AdvTvmPv,
    /// TVM PMT — store X into TVM PMT register.
    AdvTvmPmt,
    /// TVM FV — store X into TVM FV register.
    AdvTvmFv,
    /// TVM *I — solve for periodic interest rate.
    AdvTvmStarI,

    // ── Phase 51 (v4.0): X-MEM (Extended Memory) built-in ops ───────────────
    /// EMDIR — list all X-MEM files (name/type/size) to print_buffer. LiftEffect: Neutral.
    EmDir,
    /// EMROOM — push available register count (600 − used) onto X. LiftEffect: Enable.
    EmRoom,
    /// SAVEP — save current program to named X-MEM PROGRAM file. LiftEffect: Neutral.
    SaveP,
    /// GETP — retrieve named X-MEM PROGRAM file and insert via RDPRGM semantics. LiftEffect: Neutral.
    GetP,
    /// SAVED — save data registers R00..R(SIZE-1) to named X-MEM DATA file. LiftEffect: Neutral.
    SaveD,
    /// GETD — retrieve named X-MEM DATA file and replace state.regs wholesale. LiftEffect: Neutral.
    GetD,
    /// EMREG — recall register N (from X) of the active X-MEM DATA file → push to stack. LiftEffect: Enable.
    EmReg,
    /// SAVERX — store Y into register N (from X) of the active X-MEM DATA file. LiftEffect: Neutral.
    SaveRx,
}

/// Flush the number entry buffer to the stack.
///
/// If entry_buf is non-empty, parse it as a Decimal and push onto the stack
/// via enter_number (respecting lift_enabled). Then set lift_enabled = true.
///
/// This MUST be called at the start of every dispatch() invocation so that
/// pending digit entry is committed before any operation consumes the stack.
///
/// Returns Err(HpError::InvalidOp) only if entry_buf contains unparseable content
/// (defensive guard; well-formed CLI input produces valid Decimal strings).
pub fn flush_entry_buf(state: &mut CalcState) -> Result<(), HpError> {
    if state.entry_buf.is_empty() {
        return Ok(());
    }
    // Clone entry_buf for parsing — do NOT clear yet. Clearing happens only on success
    // so that a parse error preserves the user's in-progress input (WR-02).
    let mut s = state.entry_buf.clone();
    // D-09 (Phase 9): trailing 'e' with no exponent digits is HP-41 hardware-faithful
    // shorthand for "exponent 00". Normalize by appending "00" so from_scientific accepts it.
    // Also handles trailing "e-" (CHS pressed with no exponent digits yet) → "e-00" = exponent 0.
    // We check both 'e'/'E' variants for safety even though entry_buf is always lowercase.
    if s.ends_with("e-") || s.ends_with("E-") || s.ends_with('e') || s.ends_with('E') {
        s.push_str("00");
    }
    let d = Decimal::from_str(&s)
        .or_else(|_| Decimal::from_scientific(&s))
        .map_err(|_| HpError::InvalidOp)?;
    // Parse succeeded — now clear the entry buffer.
    state.entry_buf.clear();
    let n = HpNum::rounded(d);
    if state.prgm_mode {
        // Recording mode: PushNum goes to program Vec, not stack (D-03/D-04).
        // lift_enabled is NOT changed — recording does not affect execution state.
        state.program.push(Op::PushNum(n));
    } else {
        // Execute mode: existing behaviour unchanged.
        crate::stack::enter_number(state, n);
        crate::stack::apply_lift_effect(state, LiftEffect::Enable);
    }
    Ok(())
}

/// Dispatch an operation to its implementation function.
///
/// This is the single entry point for all calculator operations in hp41-core.
/// Callers (hp41-cli, tests) call dispatch(state, op) and handle the Result.
pub fn dispatch(state: &mut CalcState, op: Op) -> Result<(), HpError> {
    flush_entry_buf(state)?; // commit any pending digit entry before executing op
                             // ── Phase 21 Pitfall-5: clear stale display override before op runs.
                             // VIEW/AVIEW/PROMPT write AFTER this line and so survive their own
                             // dispatch; the NEXT op's dispatch clears the override again — matches
                             // HP-41 hardware "VIEW shows until next key" behavior.
    state.display_override = None;
    // ── Phase 3: PRGM mode recording gate (D-03) ────────────────────────────
    if state.prgm_mode {
        // PrgmMode op while recording = exit recording immediately (toggle, Pitfall 6).
        // This op is NOT recorded — it executes immediately to restore normal dispatch.
        if matches!(op, Op::PrgmMode) {
            state.prgm_mode = false;
            apply_lift_effect(state, LiftEffect::Neutral);
            return Ok(());
        }
        // Phase 22 (D-22.10): CLP / DEL / INS are PRGM-mode editing primitives
        // that mutate state.program directly. They MUST execute immediately
        // even while prgm_mode == true — recording them would self-corrupt
        // the program buffer. Fall through to the dispatch match below.
        if !matches!(op, Op::Clp(_) | Op::Del(_) | Op::Ins) {
            // All other ops: append to program Vec; do NOT execute. Stack unmodified.
            state.program.push(op);
            return Ok(());
        }
    }
    match op {
        Op::DesktopBase(name, argument) => desktop_base::execute(state, &name, argument),
        Op::DesktopText(text, append) => {
            if !append {
                state.alpha_reg.clear();
            }
            for ch in text.chars() {
                if state.alpha_reg.chars().count() < 24 {
                    state.alpha_reg.push(ch);
                }
            }
            Ok(())
        }
        // ── Phase 1 ops ──────────────────────────────────────────────────
        Op::Add => op_add(state),
        Op::Sub => op_sub(state),
        Op::Mul => op_mul(state),
        Op::Div => op_div(state),
        Op::Enter => op_enter(state),
        Op::Clx => op_clx(state),
        Op::Chs => op_chs(state),
        Op::Rdn => op_rdn(state),
        Op::Rup => op_r_up(state),
        Op::XySwap => op_xy_swap(state),
        Op::Lastx => op_lastx(state),
        Op::Pi => op_pi(state),
        Op::PushNum(v) => {
            crate::stack::enter_number(state, v);
            Ok(())
        }
        // ── Phase 2 math/trig/angle ops (Plan 04) ───────────────────────
        Op::Int => op_int(state),
        // ── Phase 20 unary math additions (D-15/D-16/D-17/D-04..D-07) ───
        Op::Rnd => op_rnd(state),
        Op::Frc => op_frc(state),
        Op::Abs => op_abs(state),
        Op::Sign => op_sign(state),
        Op::Fact => op_fact(state),
        Op::Recip => op_recip(state),
        Op::Sqrt => op_sqrt(state),
        Op::Sq => op_sq(state),
        Op::YPow => op_ypow(state),
        Op::Mod => op_mod(state),
        Op::PctChange => op_pct_change(state),
        Op::Ln => op_ln(state),
        Op::Log => op_log(state),
        Op::Exp => op_exp(state),
        Op::TenPow => op_tenpow(state),
        Op::Sin => op_sin(state),
        Op::Cos => op_cos(state),
        Op::Tan => op_tan(state),
        Op::Asin => op_asin(state),
        Op::Acos => op_acos(state),
        Op::Atan => op_atan(state),
        Op::PolarToRect => op_polar_to_rect(state),
        Op::RectToPolar => op_rect_to_polar(state),
        Op::SetDeg => op_set_deg(state),
        Op::SetRad => op_set_rad(state),
        Op::SetGrad => op_set_grad(state),
        Op::FmtFix(n) => {
            if n > 9 {
                return Err(HpError::InvalidOp);
            }
            state.display_mode = DisplayMode::Fix(n);
            apply_lift_effect(state, LiftEffect::Neutral);
            Ok(())
        }
        Op::FmtSci(n) => {
            if n > 9 {
                return Err(HpError::InvalidOp);
            }
            state.display_mode = DisplayMode::Sci(n);
            apply_lift_effect(state, LiftEffect::Neutral);
            Ok(())
        }
        Op::FmtEng(n) => {
            if n > 9 {
                return Err(HpError::InvalidOp);
            }
            state.display_mode = DisplayMode::Eng(n);
            apply_lift_effect(state, LiftEffect::Neutral);
            Ok(())
        }
        Op::StoReg(r) => op_sto(state, r),
        Op::RclReg(r) => op_rcl(state, r),
        Op::StoArith { reg, kind } => op_sto_arith(state, reg, kind),
        Op::StoArithStack { kind, stack_reg } => op_sto_arith_stack(state, stack_reg, kind),
        Op::Clreg => op_clreg(state),
        Op::AlphaToggle => op_alpha_toggle(state),
        Op::AlphaAppend(ch) => op_alpha_append(state, ch),
        Op::AlphaClear => op_alpha_clear(state),
        Op::AlphaBackspace => op_alpha_backspace(state),
        Op::UserMode => {
            state.user_mode = !state.user_mode;
            apply_lift_effect(state, LiftEffect::Neutral);
            Ok(())
        }
        // ── Phase 3: Programming ops ─────────────────────────────────────────
        // Note: PrgmMode exit (prgm_mode=true + Op::PrgmMode) is handled by the gate above.
        // PrgmMode entry (prgm_mode=false) reaches here and sets prgm_mode=true.
        Op::Lbl(_) => program::op_lbl(state),
        Op::Gto(s) => program::op_gto(state, &s),
        Op::Xeq(s) => program::op_xeq(state, &s),
        Op::Rtn => program::op_rtn(state),
        Op::PrgmMode => program::op_prgm_mode(state),
        Op::Test(kind) => program::op_test(state, kind),
        Op::Isg(reg) => {
            // op_isg returns Result<bool>; dispatch() returns Result<()>.
            // Discard the bool skip signal — skip semantics only apply inside run_loop.
            program::op_isg(state, reg).map(|_| ())
        }
        Op::Dse(reg) => {
            // Same as Isg: discard the bool skip signal — skip only applies inside run_loop.
            program::op_dse(state, reg).map(|_| ())
        }
        // ── Phase 6: Science & Engineering ───────────────────────────────────────
        Op::SigmaPlus => stats::op_sigma_plus(state),
        Op::SigmaMinus => stats::op_sigma_minus(state),
        Op::Mean => stats::op_mean(state),
        Op::Sdev => stats::op_sdev(state),
        Op::LR => stats::op_lr(state),
        Op::Yhat => stats::op_yhat(state),
        Op::Corr => stats::op_corr(state),
        Op::ClSigmaStat => stats::op_cl_sigma_stat(state),
        Op::HmsToH => hms::op_hms_to_h(state),
        Op::HToHms => hms::op_h_to_hms(state),
        Op::HmsAdd => hms::op_hms_add(state),
        Op::HmsSub => hms::op_hms_sub(state),
        // ── Phase 11: Print operations ───────────────────────────────────────────────
        Op::PRX => print::op_prx(state),
        Op::PRA => print::op_pra(state),
        Op::PRSTK => print::op_prstk(state),
        // ── Phase 12: Synthetic Programming ─────────────────────────────────
        Op::GetKey => op_getkey(state),
        Op::Null => {
            apply_lift_effect(state, LiftEffect::Neutral);
            Ok(())
        }
        Op::StoM => op_sto_m(state),
        Op::StoN => op_sto_n(state),
        Op::StoO => op_sto_o(state),
        Op::RclM => op_rcl_m(state),
        Op::RclN => op_rcl_n(state),
        Op::RclO => op_rcl_o(state),
        Op::SyntheticByte(b) => {
            if let Some(op) = synthetic_byte_to_op(b) {
                // Recursive dispatch — safe: synthetic_byte_to_op never returns
                // Some(Op::SyntheticByte(_)), so recursion depth is exactly 1.
                dispatch(state, op)
            } else {
                Err(HpError::InvalidOp)
            }
        }
        // ── Card Reader ───────────────────────────────────────────────────
        Op::Wdta => op_wdta(state),
        Op::Rdta => op_rdta(state),
        Op::Wprgm => op_wprgm(state),
        Op::Rdprgm => op_rdprgm(state),
        // ── Phase 21: Flags ───────────────────────────────────────────────
        Op::SfFlag(n) => flags::op_sf(state, n),
        Op::CfFlag(n) => flags::op_cf(state, n),
        // Interactive FlagTest is a no-op (mirrors Op::Test). The skip-next-step
        // and always-clear semantics live in run_loop. At the keyboard there is
        // no "next program step" to skip; pc and flags are untouched.
        Op::FlagTest { .. } => {
            apply_lift_effect(state, LiftEffect::Neutral);
            Ok(())
        }
        // ── Phase 21: Display Control ─────────────────────────────────────
        Op::View(r) => display_ops::op_view(state, r),
        Op::AView => display_ops::op_aview(state),
        Op::Prompt => display_ops::op_prompt(state),
        Op::Aon => display_ops::op_aon(state),
        Op::Aoff => display_ops::op_aoff(state),
        Op::Cld => display_ops::op_cld(state),
        // ── Phase 21: Sound ───────────────────────────────────────────────
        Op::Beep => sound::op_beep(state),
        Op::Tone(n) => sound::op_tone(state, n),
        // ── Phase 22: Program control ─────────────────────────────────────
        // Interactive Op::Stop (is_running == false) is a Neutral no-op per D-22.5.
        // The break-run_loop semantic only fires inside run_loop's match.
        Op::Stop => {
            apply_lift_effect(state, LiftEffect::Neutral);
            Ok(())
        }
        // PSE writes display_override + event_buffer "PAUSE 1000" then continues.
        // dispatch() has already called flush_entry_buf at the top, so any
        // in-progress digit entry was lifted to X before we format it
        // (Pitfall 10 — do NOT add a second flush_entry_buf here).
        Op::Pse => {
            let formatted = crate::format::format_hpnum(&state.stack.x, &state.display_mode);
            state.display_override = Some(formatted);
            state.event_buffer.push("PAUSE 1000".to_string());
            apply_lift_effect(state, LiftEffect::Neutral);
            Ok(())
        }
        // GTO IND / XEQ IND require the run_loop state machine to manipulate
        // pc and call_stack — interactive dispatch outside a running program
        // is undefined. Return InvalidOp; run_loop handles them directly.
        Op::GtoInd(_) | Op::XeqInd(_) => Err(HpError::InvalidOp),
        // ── Phase 22: Program editing (D-22.7, D-22.8, D-22.9, D-22.10) ──
        // CLP/DEL/INS are PRGM-mode editing primitives that mutate
        // state.program directly. They are NEVER recorded into the program
        // even when state.prgm_mode == true — the prgm_mode gate above
        // would otherwise append them to state.program. The helpers
        // themselves re-check prgm_mode (defense-in-depth, D-22.10).
        //
        // Important: the prgm_mode gate ABOVE this match block (line ~436)
        // only fires when state.prgm_mode == true. We reach this arm in two
        // cases:
        //   (a) prgm_mode == false (interactive, edit-primitives disallowed)
        //       → helper guard returns InvalidOp.
        //   (b) prgm_mode == true AND the gate's recording branch was
        //       bypassed by the special-case above for Clp/Del/Ins
        //       (added below). See the gate modification.
        Op::Clp(name) => program::op_clp(state, &name),
        Op::Del(n) => program::op_del(state, n),
        Op::Ins => program::op_ins(state),
        // ── Phase 22: Memory & stack management (D-22.11..13) ────────────
        // SIZE executes fine inside run_loop and interactively — it is a
        // regular dispatch op, not a control-flow primitive.
        Op::Size(n) => program::op_size(state, n),
        // D-22.13: Op::Cla delegates to op_alpha_clear (same body as
        // Op::AlphaClear). Two variants intentionally coexist: hardware-
        // faithful "CLA" display name (this variant) vs the v1.0-save
        // "CLRALPHA" legacy display (Op::AlphaClear). Pitfall 8: do NOT
        // remove Op::AlphaClear — v1.0 save files contain it.
        Op::Cla => op_alpha_clear(state),
        // D-22.14: CLST zeros X/Y/Z/T while preserving LASTX and
        // lift_enabled. Critical divergence from Clreg (which only
        // clears regs).
        Op::Clst => program::op_clst(state),
        // D-22.12: PACK is a documented no-op on the flat-Vec program
        // model (no gaps to compact). Neutral lift. Inline body matches
        // Op::Null / Op::AlphaToggle pattern.
        Op::Pack => {
            apply_lift_effect(state, LiftEffect::Neutral);
            Ok(())
        }
        // D-22.16 (AMENDED OQ-1 Option B): CATALOG n — hardware-faithful.
        // CAT 1 = programs (LBL listing); CAT 2/3/4 = "NOT AVAILABLE".
        // Output goes to state.print_buffer (Phase 11 drain pattern).
        Op::Catalog(n) => program::op_catalog(state, n),
        // D-22.18 (AMENDED OQ-3 Option A): ASN — empty `name` removes the
        // assignment for `key_code`; non-empty inserts/overwrites. hp41-core
        // stores as String; resolution at USER-mode dispatch (Phase 25/26)
        // per D-22.19. The owned String moves into op_asn (Op is consumed
        // by value here).
        Op::Asn { name, key_code } => program::op_asn(state, name, key_code),
        // ── Phase 23: ALPHA-register operations (D-23.12) ─────────────────
        // ARCL/ASTO both Neutral lift; both reuse format_hpnum / HpNum::zero
        // rather than re-deriving display or zero-value logic. ASTO writes
        // the packed-text shadow AND zeroes the numeric slot (no-drift).
        Op::Arcl(reg) => alpha::op_arcl(state, reg),
        Op::Asto(reg) => alpha::op_asto(state, reg),
        // Phase 23 plan 02 (FN-ALPHA-03..06): ATOX Enable, XTOA Neutral,
        // AROT Neutral, POSA Disable (D-23.16). All four touch only
        // `alpha_reg` and `stack.x` (POSA writes X; others read/preserve).
        Op::Atox => alpha::op_atox(state),
        Op::Xtoa => alpha::op_xtoa(state),
        Op::Arot => alpha::op_arot(state),
        Op::Posa => alpha::op_posa(state),
        // -- Phase 24: Indirect Addressing dispatch (FN-IND-01, FN-IND-02) -
        // Each arm resolves the indirect pointer via `resolve_indirect` and
        // delegates to its direct-form op. IsgInd/DseInd discard the bool
        // skip signal (mirrors `Op::Isg` / `Op::Dse` pattern above) -- skip
        // semantics live in run_loop only. FlagTestInd is a Neutral no-op
        // (mirrors `Op::FlagTest { .. }` above).
        Op::StoInd(reg) => indirect::op_sto_ind(state, reg),
        Op::RclInd(reg) => indirect::op_rcl_ind(state, reg),
        Op::StoArithInd(reg, kind) => indirect::op_sto_arith_ind(state, reg, kind),
        Op::IsgInd(reg) => indirect::op_isg_ind(state, reg).map(|_| ()),
        Op::DseInd(reg) => indirect::op_dse_ind(state, reg).map(|_| ()),
        Op::SfFlagInd(reg) => indirect::op_sf_flag_ind(state, reg),
        Op::CfFlagInd(reg) => indirect::op_cf_flag_ind(state, reg),
        Op::FlagTestInd { .. } => {
            apply_lift_effect(state, LiftEffect::Neutral);
            Ok(())
        }
        Op::ArclInd(reg) => indirect::op_arcl_ind(state, reg),
        Op::AstoInd(reg) => indirect::op_asto_ind(state, reg),
        Op::ViewInd(reg) => indirect::op_view_ind(state, reg),
        // ── Phase 28: Hyperbolics (Plan 28-02) ────────────────────────────────────
        Op::Sinh => op_sinh(state),
        Op::Cosh => op_cosh(state),
        Op::Tanh => op_tanh(state),
        Op::Asinh => op_asinh(state),
        Op::Acosh => op_acosh(state),
        Op::Atanh => op_atanh(state),
        // ── Phase 28: Complex Stack Arithmetic (Plan 28-03) ───────────────────────
        Op::CPlus => op_c_plus(state),
        Op::CMinus => op_c_minus(state),
        Op::CTimes => op_c_times(state),
        Op::CDiv => op_c_div(state),
        Op::Real => op_real(state),
        // ── Phase 28: Complex Functions (Plan 28-04) ─────────────────────────────
        Op::Magz => op_magz(state),
        Op::Cinv => op_cinv(state),
        Op::ZpowN => op_z_pow_n(state),
        Op::Zpow1N => op_z_pow_1_n(state),
        Op::ExpZ => op_exp_z(state),
        Op::LnZ => op_ln_z(state),
        Op::SinZ => op_sin_z(state),
        Op::CosZ => op_cos_z(state),
        Op::TanZ => op_tan_z(state),
        Op::ApowZ => op_a_pow_z(state),
        Op::LogZ => op_log_z(state),
        Op::ZpowW => op_z_pow_w(state),
        // ── Phase 28: POLY / ROOTS (Plan 28-05) ─────────────────────────────
        Op::PolyWorkflow => op_poly_workflow(state),
        Op::Roots => op_roots(state),
        // ── Phase 28: MATRIX (Plan 28-06) ────────────────────────────────────
        Op::MatrixWorkflow => op_matrix_workflow(state),
        Op::MatSize => op_mat_size(state),
        Op::MatVmat => op_mat_vmat(state),
        Op::MatEdit => op_mat_edit(state),
        Op::MatDet => op_mat_det(state),
        Op::MatInv => op_mat_inv(state),
        Op::MatSimeq => op_mat_simeq(state),
        Op::MatVcol => op_mat_vcol(state),
        // ── Phase 28: DIFEQ (Plan 28-09) ─────────────────────────────────────
        // Dispatch arm (interactive / outside run_loop): returns InvalidOp.
        // Real implementation runs only inside run_loop's Op::Difeq arm.
        // Mirrors Op::Integ (Plan 28-07) and Op::Solve (Plan 28-08) pattern.
        Op::Difeq => math1::difeq::op_difeq(state),
        // ── Phase 28: INTG (Plan 28-07) ──────────────────────────────────────
        // Dispatch arm (interactive / outside run_loop): returns InvalidOp.
        // Real implementation runs only inside run_loop's Op::Integ arm.
        // Mirrors Op::XeqInd pattern: dispatch arm rejects; run_loop arm does work.
        Op::Integ => math1::integ::op_integ(state),
        // ── Phase 28: SOLVE / SOL (Plan 28-08) ───────────────────────────────
        // Dispatch arm (interactive / outside run_loop): returns InvalidOp.
        // Real implementation runs only inside run_loop's Op::Solve / Op::Sol arm.
        // Mirrors Op::Integ precedent from Plan 28-07.
        Op::Solve => math1::solve::op_solve(state),
        Op::Sol => math1::solve::op_sol(state),
        // ── Phase 28: FOUR / Triangle Solvers / TRANS (Plan 28-10) ───────────
        Op::Four => math1::four::op_four(state),
        Op::TriSss => math1::tri::op_tri_sss(state),
        Op::TriAsa => math1::tri::op_tri_asa(state),
        Op::TriSaa => math1::tri::op_tri_saa(state),
        Op::TriSas => math1::tri::op_tri_sas(state),
        Op::TriSsa => math1::tri::op_tri_ssa(state),
        Op::Trans2d => math1::trans::op_trans2d(state),
        Op::Trans3d => math1::trans::op_trans3d(state),
        // ── Phase 33 Plan 33-04: Closed-form non-parametric Ops ─────────────
        Op::SigmaSpear => crate::ops::stat1::nonparam::op_sigma_spear(state),
        Op::SigmaXsqev => crate::ops::stat1::nonparam::op_sigma_xsqev(state),
        Op::SigmaEfxsq => crate::ops::stat1::nonparam::op_sigma_efxsq(state),
        // ── Phase 33 Plan 33-05: Univariate / weighted summary Ops ──────────
        Op::SigmaBstat => crate::ops::stat1::basic_stats::op_sigma_bstat(state),
        Op::SigmaBstg => crate::ops::stat1::basic_stats::op_sigma_bstg(state),
        // ── Phase 33 Plan 33-05: Curve-fit accumulators (delegate pattern) ──
        Op::SigmaLin => crate::ops::stat1::regression::op_sigma_lin(state),
        Op::SigmaExp => crate::ops::stat1::regression::op_sigma_exp(state),
        Op::SigmaLogi => crate::ops::stat1::regression::op_sigma_logi(state),
        Op::SigmaPow => crate::ops::stat1::regression::op_sigma_pow(state),
        // ── Phase 33 Plan 33-06: ΣMMTUG / ΣMMTGD third + fourth moments ─────
        Op::SigmaMmtug => crate::ops::stat1::moments::op_sigma_mmtug(state),
        Op::SigmaMmtgd => crate::ops::stat1::moments::op_sigma_mmtgd(state),
        // ── Phase 33 Plan 33-06: ANOVA family (one-way / two-way / ANCOVA) ──
        Op::SigmaAovone => crate::ops::stat1::anova::op_sigma_aovone(state),
        Op::SigmaAovtwo => crate::ops::stat1::anova::op_sigma_aovtwo(state),
        Op::SigmaAnocov => crate::ops::stat1::anova::op_sigma_anocov(state),
        // ── Phase 33 Plan 33-06: Contingency-table χ² Ops ───────────────────
        Op::SigmaCtkkk => crate::ops::stat1::nonparam::op_sigma_ctkkk(state),
        Op::SigmaCtkk => crate::ops::stat1::nonparam::op_sigma_ctkk(state),
        // ── Phase 33 Plan 33-07: ΣPTST one-sample t-test ────────────────────
        Op::SigmaPtst => crate::ops::stat1::hypothesis::op_sigma_ptst(state),
        // ── Phase 33 Plan 33-07: ΣTSTAT pooled-variance two-sample t-test ───
        Op::SigmaTstat => crate::ops::stat1::hypothesis::op_sigma_tstat(state),
        // ── Phase 33 Plan 33-08: Multiple + polynomial regression ───────────
        Op::SigmaMlrxy => crate::ops::stat1::regression::op_sigma_mlrxy(state),
        Op::SigmaMlrxyz => crate::ops::stat1::regression::op_sigma_mlrxyz(state),
        Op::SigmaPolypWorkflow => crate::ops::stat1::regression::op_sigma_polyp_workflow(state),
        Op::SigmaPolyc => crate::ops::stat1::regression::op_sigma_polyc(state),
        // ── Phase 33 Plan 33-03: ΣNORMD modal opener ────────────────────────
        Op::SigmaNormdWorkflow => crate::ops::stat1::normd::op_sigma_normd_workflow(state),
        // ── Phase 33 Plan 33-03: ΣCHISQD modal opener ───────────────────────
        Op::SigmaChisqdWorkflow => crate::ops::stat1::chisqd::op_sigma_chisqd_workflow(state),
        // ── Phase 33 Plan 33-08: RAND / SEED — emulator extension (D-33.4) ──
        Op::Rand => crate::ops::stat1::rand::op_rand(state),
        Op::Seed => crate::ops::stat1::rand::op_seed(state),
        // ── Phase 38 (v3.2): Time Module (XROM 26) ──────────────────────────
        // Phase 38 sanctioned CI break — Phase 39 closes item 3, Phase 41 closes item 4.
        Op::TimeTime => crate::ops::time::clock::op_time(state),
        Op::TimeDate => crate::ops::time::clock::op_date(state),
        Op::TimeSetime => crate::ops::time::clock::op_setime(state),
        Op::TimeSetdate => crate::ops::time::clock::op_setdate(state),
        Op::TimeTplusx => crate::ops::time::clock::op_tplusx(state),
        Op::TimeCorrect => crate::ops::time::clock::op_correct(state),
        Op::TimeClk12 => crate::ops::time::clock::op_clk12(state),
        Op::TimeClk24 => crate::ops::time::clock::op_clk24(state),
        Op::TimeClkt => crate::ops::time::clock::op_clkt(state),
        Op::TimeClktd => crate::ops::time::clock::op_clktd(state),
        Op::TimeClock => crate::ops::time::clock::op_clock(state),
        Op::TimeDatePlus => crate::ops::time::date_arith::op_date_plus(state),
        Op::TimeDdays => crate::ops::time::date_arith::op_ddays(state),
        Op::TimeDow => crate::ops::time::date_arith::op_dow(state),
        Op::TimeDmy => crate::ops::time::date_arith::op_dmy(state),
        Op::TimeMdy => crate::ops::time::date_arith::op_mdy(state),
        Op::TimeAdate => crate::ops::time::alpha_time::op_adate(state),
        Op::TimeAtime => crate::ops::time::alpha_time::op_atime(state),
        Op::TimeAtime24 => crate::ops::time::alpha_time::op_atime24(state),
        Op::TimeRunsw => crate::ops::time::stopwatch::op_runsw(state),
        Op::TimeStopsw => crate::ops::time::stopwatch::op_stopsw(state),
        Op::TimeSetsw => crate::ops::time::stopwatch::op_setsw(state),
        Op::TimeRclsw => crate::ops::time::stopwatch::op_rclsw(state),
        Op::TimeSwpt => crate::ops::time::stopwatch::op_swpt(state),
        Op::TimeStpw => crate::ops::time::stopwatch::op_stpw(state),
        Op::TimeSw => crate::ops::time::stopwatch::op_sw(state),
        Op::TimeXyzalm => crate::ops::time::alarm::op_xyzalm(state),
        Op::TimeRclalm => crate::ops::time::alarm::op_rclalm(state),
        Op::TimeAlmcat => crate::ops::time::alarm::op_almcat(state),
        Op::TimeAlmnow => crate::ops::time::alarm::op_almnow(state),
        Op::TimeRclaf => crate::ops::time::clock::op_rclaf(state),
        Op::TimeSetaf => crate::ops::time::clock::op_setaf(state),
        Op::TimeClalma => crate::ops::time::alarm::op_clalma(state),
        Op::TimeClalmx => crate::ops::time::alarm::op_clalmx(state),
        Op::TimeClralms => crate::ops::time::alarm::op_clralms(state),
        // ── Phase 43 (v3.3): Advantage Pac (XROM 22 + XROM 24) ─────────────
        // Phase 43 sanctioned CI break — Phase 44 closes item 3, Phase 46 closes item 4.
        // ADV CONV (XROM 22)
        Op::AdvBinin => crate::ops::advantage::conv::op_adv_binin(state),
        Op::AdvBinview => crate::ops::advantage::conv::op_adv_binview(state),
        Op::AdvOctin => crate::ops::advantage::conv::op_adv_octin(state),
        Op::AdvHexin => crate::ops::advantage::conv::op_adv_hexin(state),
        Op::AdvHexview => crate::ops::advantage::conv::op_adv_hexview(state),
        Op::AdvCvtview => crate::ops::advantage::conv::op_adv_cvtview(state),
        Op::AdvNot => crate::ops::advantage::conv::op_adv_not(state),
        Op::AdvAnd => crate::ops::advantage::conv::op_adv_and(state),
        Op::AdvOr => crate::ops::advantage::conv::op_adv_or(state),
        Op::AdvXor => crate::ops::advantage::conv::op_adv_xor(state),
        Op::AdvRotxy => crate::ops::advantage::conv::op_adv_rotxy(state),
        Op::AdvBitTest => crate::ops::advantage::conv::op_adv_bit_test(state),
        // ADV MTRX element access and lifecycle (XROM 22)
        Op::AdvIPlus => crate::ops::advantage::matrix_ops::op_adv_i_plus(state),
        Op::AdvIMinus => crate::ops::advantage::matrix_ops::op_adv_i_minus(state),
        Op::AdvJPlus => crate::ops::advantage::matrix_ops::op_adv_j_plus(state),
        Op::AdvJMinus => crate::ops::advantage::matrix_ops::op_adv_j_minus(state),
        Op::AdvMr => crate::ops::advantage::matrix_ops::op_adv_mr(state),
        Op::AdvMs => crate::ops::advantage::matrix_ops::op_adv_ms(state),
        Op::AdvMrij => crate::ops::advantage::matrix_ops::op_adv_mrij(state),
        Op::AdvMsij => crate::ops::advantage::matrix_ops::op_adv_msij(state),
        Op::AdvMsijr => crate::ops::advantage::matrix_ops::op_adv_msijr(state),
        Op::AdvMrcPlus => crate::ops::advantage::matrix_ops::op_adv_mrc_plus(state),
        Op::AdvMrcMinus => crate::ops::advantage::matrix_ops::op_adv_mrc_minus(state),
        Op::AdvMrrPlus => crate::ops::advantage::matrix_ops::op_adv_mrr_plus(state),
        Op::AdvMrrMinus => crate::ops::advantage::matrix_ops::op_adv_mrr_minus(state),
        Op::AdvMsrPlus => crate::ops::advantage::matrix_ops::op_adv_msr_plus(state),
        Op::AdvMscPlus => crate::ops::advantage::matrix_ops::op_adv_msc_plus(state),
        Op::AdvMswap => crate::ops::advantage::matrix_ops::op_adv_mswap(state),
        Op::AdvMnameQuery => crate::ops::advantage::matrix_ops::op_adv_mname_query(state),
        Op::AdvDimQuery => crate::ops::advantage::matrix_ops::op_adv_dim_query(state),
        Op::AdvMatdim => crate::ops::advantage::matrix_ops::op_adv_matdim(state),
        Op::AdvMp => crate::ops::advantage::matrix_ops::op_adv_mp(state),
        Op::AdvPiv => crate::ops::advantage::matrix_ops::op_adv_piv(state),
        Op::AdvRExchangeR => crate::ops::advantage::matrix_ops::op_adv_r_exchange_r(state),
        Op::AdvRGtRQuery => crate::ops::advantage::matrix_ops::op_adv_r_gt_r_query(state),
        Op::AdvSum => crate::ops::advantage::matrix_ops::op_adv_sum(state),
        Op::AdvSumab => crate::ops::advantage::matrix_ops::op_adv_sumab(state),
        Op::AdvMax => crate::ops::advantage::matrix_ops::op_adv_max(state),
        Op::AdvMaxab => crate::ops::advantage::matrix_ops::op_adv_maxab(state),
        Op::AdvMin => crate::ops::advantage::matrix_ops::op_adv_min(state),
        Op::AdvRmaxab => crate::ops::advantage::matrix_ops::op_adv_rmaxab(state),
        Op::AdvRnrm => crate::ops::advantage::matrix_ops::op_adv_rnrm(state),
        Op::AdvRsum => crate::ops::advantage::matrix_ops::op_adv_rsum(state),
        Op::AdvFnrm => crate::ops::advantage::matrix_ops::op_adv_fnrm(state),
        // ADV MTRX linear algebra (XROM 22)
        Op::AdvMdet => crate::ops::advantage::matrix_linalg::op_adv_mdet(state),
        Op::AdvMinv => crate::ops::advantage::matrix_linalg::op_adv_minv(state),
        Op::AdvMsys => crate::ops::advantage::matrix_linalg::op_adv_msys(state),
        Op::AdvMMulM => crate::ops::advantage::matrix_linalg::op_adv_m_mul_m(state),
        Op::AdvMatPlus => crate::ops::advantage::matrix_linalg::op_adv_mat_plus(state),
        Op::AdvMatMinus => crate::ops::advantage::matrix_linalg::op_adv_mat_minus(state),
        Op::AdvMatScalarMul => crate::ops::advantage::matrix_linalg::op_adv_mat_scalar_mul(state),
        Op::AdvMatScalarDiv => crate::ops::advantage::matrix_linalg::op_adv_mat_scalar_div(state),
        Op::AdvTrnps => crate::ops::advantage::matrix_linalg::op_adv_trnps(state),
        Op::AdvMmove => crate::ops::advantage::matrix_linalg::op_adv_mmove(state),
        // ADV MTRX complex operations (XROM 22)
        Op::AdvCExchangeC => crate::ops::advantage::matrix_complex::op_adv_c_exchange_c(state),
        Op::AdvCmaxab => crate::ops::advantage::matrix_complex::op_adv_cmaxab(state),
        Op::AdvCnrm => crate::ops::advantage::matrix_complex::op_adv_cnrm(state),
        Op::AdvCsum => crate::ops::advantage::matrix_complex::op_adv_csum(state),
        Op::AdvYcPlusC => crate::ops::advantage::matrix_complex::op_adv_yc_plus_c(state),
        // ADV MTRX workflow modals (XROM 22)
        Op::AdvMatrx => crate::ops::advantage::matrix_workflow::op_adv_matrx(state),
        Op::AdvMtr => crate::ops::advantage::matrix_workflow::op_adv_mtr(state),
        Op::AdvMedit => crate::ops::advantage::matrix_workflow::op_adv_medit(state),
        Op::AdvCmedit => crate::ops::advantage::matrix_workflow::op_adv_cmedit(state),
        // ADV MATH complex extensions (XROM 24)
        Op::AdvExpZ => crate::ops::advantage::complex_ext::op_adv_exp_z(state),
        Op::AdvLnZ => crate::ops::advantage::complex_ext::op_adv_ln_z(state),
        Op::AdvLogZ => crate::ops::advantage::complex_ext::op_adv_log_z(state),
        Op::AdvZPowN => crate::ops::advantage::complex_ext::op_adv_z_pow_n(state),
        Op::AdvZPow1n => crate::ops::advantage::complex_ext::op_adv_z_pow_1n(state),
        Op::AdvZPowW => crate::ops::advantage::complex_ext::op_adv_z_pow_w(state),
        Op::AdvZPow1w => crate::ops::advantage::complex_ext::op_adv_z_pow_1w(state),
        Op::AdvMagz => crate::ops::advantage::complex_ext::op_adv_magz(state),
        Op::AdvSinZ => crate::ops::advantage::complex_ext::op_adv_sin_z(state),
        Op::AdvCosZ => crate::ops::advantage::complex_ext::op_adv_cos_z(state),
        Op::AdvTanZ => crate::ops::advantage::complex_ext::op_adv_tan_z(state),
        Op::AdvAPowZ => crate::ops::advantage::complex_ext::op_adv_a_pow_z(state),
        Op::AdvCPlus => crate::ops::advantage::complex_ext::op_adv_c_plus(state),
        Op::AdvCMinus => crate::ops::advantage::complex_ext::op_adv_c_minus(state),
        Op::AdvCinv => crate::ops::advantage::complex_ext::op_adv_cinv(state),
        Op::AdvCMul => crate::ops::advantage::complex_ext::op_adv_c_mul(state),
        Op::AdvCDiv => crate::ops::advantage::complex_ext::op_adv_c_div(state),
        Op::AdvAip => crate::ops::advantage::complex_ext::op_adv_aip(state),
        // ADV MATH polynomial (XROM 24)
        Op::AdvPly => crate::ops::advantage::poly::op_adv_ply(state),
        Op::AdvRts => crate::ops::advantage::poly::op_adv_rts(state),
        // ADV MATH solvers (XROM 24)
        Op::AdvFsolve => crate::ops::advantage::solvers::op_adv_fsolve(state),
        Op::AdvFintg => crate::ops::advantage::solvers::op_adv_fintg(state),
        Op::AdvFdifeq => crate::ops::advantage::solvers::op_adv_fdifeq(state),
        Op::AdvFroot => crate::ops::advantage::solvers::op_adv_froot(state),
        // AdvFsolveRunLoop / AdvFintgRunLoop / AdvFdifeqRunLoop must only run inside
        // run_loop (not dispatch) to allow re-entrant user-program callbacks (D-43.7).
        // The dispatch arm returns InvalidOp; the run_loop arm in program.rs calls
        // op_adv_fsolve_run_loop(state, program) with the program slice.
        Op::AdvFsolveRunLoop => Err(crate::error::HpError::InvalidOp),
        Op::AdvFintgRunLoop => Err(crate::error::HpError::InvalidOp),
        Op::AdvFdifeqRunLoop => Err(crate::error::HpError::InvalidOp),
        // ADV MATH curve fitting (XROM 24)
        Op::AdvCfit => crate::ops::advantage::curve_fit::op_adv_cfit(state),
        Op::AdvAs => crate::ops::advantage::curve_fit::op_adv_as(state),
        Op::AdvDs => crate::ops::advantage::curve_fit::op_adv_ds(state),
        Op::AdvBfit => crate::ops::advantage::curve_fit::op_adv_bfit(state),
        Op::AdvFit => crate::ops::advantage::curve_fit::op_adv_fit(state),
        Op::AdvYQueryX => crate::ops::advantage::curve_fit::op_adv_y_query_x(state),
        Op::AdvSzQuery => crate::ops::advantage::curve_fit::op_adv_sz_query(state),
        // ADV MATH vectors (XROM 24)
        Op::AdvVPlus => crate::ops::advantage::vectors::op_adv_v_plus(state),
        Op::AdvVMinus => crate::ops::advantage::vectors::op_adv_v_minus(state),
        Op::AdvDot => crate::ops::advantage::vectors::op_adv_dot(state),
        Op::AdvCross => crate::ops::advantage::vectors::op_adv_cross(state),
        Op::AdvVc => crate::ops::advantage::vectors::op_adv_vc(state),
        Op::AdvVs => crate::ops::advantage::vectors::op_adv_vs(state),
        Op::AdvVr => crate::ops::advantage::vectors::op_adv_vr(state),
        Op::AdvVe => crate::ops::advantage::vectors::op_adv_ve(state),
        Op::AdvVxy => crate::ops::advantage::vectors::op_adv_vxy(state),
        Op::AdvUv => crate::ops::advantage::vectors::op_adv_uv(state),
        Op::AdvVMag => crate::ops::advantage::vectors::op_adv_v_mag(state),
        Op::AdvVStar => crate::ops::advantage::vectors::op_adv_v_star(state),
        Op::AdvVd => crate::ops::advantage::vectors::op_adv_vd(state),
        Op::AdvTr => crate::ops::advantage::vectors::op_adv_tr(state),
        // ADV TVM (XROM 24)
        Op::AdvTvm => crate::ops::advantage::tvm::op_adv_tvm(state),
        Op::AdvTvmN => crate::ops::advantage::tvm::op_adv_tvm_n(state),
        Op::AdvTvmPv => crate::ops::advantage::tvm::op_adv_tvm_pv(state),
        Op::AdvTvmPmt => crate::ops::advantage::tvm::op_adv_tvm_pmt(state),
        Op::AdvTvmFv => crate::ops::advantage::tvm::op_adv_tvm_fv(state),
        Op::AdvTvmStarI => crate::ops::advantage::tvm::op_adv_tvm_star_i(state),
        // ── Phase 51 (v4.0): X-MEM built-in ops ─────────────────────────────
        Op::EmDir => crate::ops::xmem::ops::op_emdir(state),
        Op::EmRoom => crate::ops::xmem::ops::op_emroom(state),
        Op::SaveP => crate::ops::xmem::ops::op_savep(state),
        Op::GetP => crate::ops::xmem::ops::op_getp(state),
        Op::SaveD => crate::ops::xmem::ops::op_saved(state),
        Op::GetD => crate::ops::xmem::ops::op_getd(state),
        Op::EmReg => crate::ops::xmem::ops::op_emreg(state),
        Op::SaveRx => crate::ops::xmem::ops::op_saverx(state),
    }
}

// ── Phase 12: Synthetic Byte Subset (D-11, D-12) ─────────────────────────────
//
// Maps HP-41 NUT/FOCAL byte codes to already-implemented Op variants.
// This is a CONSERVATIVE initial table — covers ~15 well-known single-byte
// codes. Codes outside this table are rejected at the hex modal entry point
// (D-13: app.message = "INVALID"). Expandable in v2+ as part of SYNT-05.
//
// CRITICAL INVARIANT: this function MUST NOT return Some(Op::SyntheticByte(_))
// — that would cause infinite recursion in dispatch() / execute_op().
//
// [ASSUMED] — exact NUT byte codes from secondary sources. Cross-verify
// against HP-41 FOCAL reference if precision is needed for a specific code.

/// Map an HP-41 byte code to the corresponding Op, if it is in the safe subset.
/// Returns `None` for codes outside the curated subset.
pub fn synthetic_byte_to_op(byte: u8) -> Option<Op> {
    match byte {
        // Arithmetic (HP-41 single-byte FOCAL codes — [ASSUMED])
        0x40 => Some(Op::Add),
        0x41 => Some(Op::Sub),
        0x42 => Some(Op::Mul),
        0x43 => Some(Op::Div),
        // Stack ops
        0x4F => Some(Op::Chs),
        0x73 => Some(Op::Clx),
        0x74 => Some(Op::Rdn),
        0x71 => Some(Op::XySwap),
        // Math
        0x52 => Some(Op::Sqrt),
        0x53 => Some(Op::Sq),
        0x57 => Some(Op::Log),
        0x67 => Some(Op::Ln),
        0x60 => Some(Op::Recip),
        // Trig
        0x59 => Some(Op::Sin),
        0x5A => Some(Op::Cos),
        0x5B => Some(Op::Tan),
        // Synthetic primitives — primary purpose of the hex modal
        0xCF => Some(Op::Null),
        0xCE => Some(Op::GetKey),
        // Hidden register access — synthetic byte path mirrors the new Op variants
        0xB0 => Some(Op::StoM),
        0xB1 => Some(Op::StoN),
        0xB2 => Some(Op::StoO),
        0x90 => Some(Op::RclM),
        0x91 => Some(Op::RclN),
        0x92 => Some(Op::RclO),
        _ => None,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod flush_eex_tests {
    use super::*;
    use rust_decimal::Decimal;
    use std::str::FromStr;

    fn make_state_with_entry(s: &str) -> CalcState {
        let mut state = CalcState::new();
        state.entry_buf = s.to_string();
        state
    }

    #[test]
    fn test_flush_scientific_lowercase_e() {
        let mut state = make_state_with_entry("1.5e3");
        flush_entry_buf(&mut state).unwrap();
        assert_eq!(state.stack.x.inner(), Decimal::from(1500));
    }

    #[test]
    fn test_flush_scientific_uppercase_e() {
        let mut state = make_state_with_entry("2.5E-2");
        flush_entry_buf(&mut state).unwrap();
        assert_eq!(state.stack.x.inner(), Decimal::from_str("0.025").unwrap());
    }

    #[test]
    fn test_flush_plain_decimal_still_works() {
        let mut state = make_state_with_entry("1500");
        flush_entry_buf(&mut state).unwrap();
        assert_eq!(state.stack.x.inner(), Decimal::from(1500));
    }

    #[test]
    fn test_flush_invalid_returns_err() {
        let mut state = make_state_with_entry("notanumber");
        assert!(flush_entry_buf(&mut state).is_err());
    }

    #[test]
    fn test_flush_trailing_e_without_exponent_commits_zero_exponent() {
        // HP-41 hardware: trailing 'e' with no exponent digits commits as exponent 00.
        // "1.5e" + ENTER pushes 1.5 to the stack (exponent treated as 00), not a parse error.
        // Per D-09 (Phase 9 CONTEXT): flush_entry_buf normalizes by appending "00" before parsing.
        let mut state = make_state_with_entry("1.5e");
        let result = flush_entry_buf(&mut state);
        assert!(
            result.is_ok(),
            "trailing 'e' with no exponent must commit as exponent 00, not Err"
        );
        assert_eq!(
            state.stack.x.inner(),
            Decimal::from_str("1.5").unwrap(),
            "1.5e must commit as 1.5 (exponent 00)"
        );
        assert!(
            state.entry_buf.is_empty(),
            "entry_buf must be cleared after successful commit"
        );
    }

    #[test]
    fn test_flush_implicit_one_with_trailing_e_commits_one() {
        // HP-41 hardware: empty-buffer EEX inserts implicit "1" mantissa (D-07 in app.rs).
        // After app.rs sets entry_buf = "1e", flush must commit as 1.0 (1 * 10^0).
        let mut state = make_state_with_entry("1e");
        let result = flush_entry_buf(&mut state);
        assert!(result.is_ok(), "1e must commit successfully");
        assert_eq!(
            state.stack.x.inner(),
            Decimal::from(1),
            "1e must commit as 1 (1 * 10^0)"
        );
    }

    #[test]
    fn test_flush_trailing_e_minus_parses_as_one() {
        // HP-41 hardware: "1e-" + ENTER commits as 1.0 (exponent -00 = 0).
        // flush_entry_buf normalizes "1e-" → "1e-00" before parsing.
        let mut state = make_state_with_entry("1e-");
        flush_entry_buf(&mut state).unwrap();
        assert!(state.entry_buf.is_empty());
        // "1e-00" == 1.0
        use crate::num::HpNum;
        assert_eq!(state.stack.x, HpNum::from(1i32));
    }

    #[test]
    fn test_flush_entry_buf_negative_exponent() {
        // "1e-2" is a complete negative exponent — parses directly as 0.01.
        let mut state = make_state_with_entry("1e-2");
        flush_entry_buf(&mut state).unwrap();
        assert!(state.entry_buf.is_empty());
        // 1e-2 == 0.01
        assert_eq!(state.stack.x.inner(), Decimal::from_str("0.01").unwrap());
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::state::CalcState;

    #[test]
    fn test_user_mode_toggle() {
        let mut state = CalcState::new();
        assert!(!state.user_mode);
        dispatch(&mut state, Op::UserMode).unwrap();
        assert!(state.user_mode, "UserMode must flip to true");
        dispatch(&mut state, Op::UserMode).unwrap();
        assert!(!state.user_mode, "second UserMode must flip back to false");
    }

    #[test]
    fn test_op_serde_round_trip() {
        // Verify Op::Add serializes as JSON string, not a complex structure
        let json = serde_json::to_string(&Op::Add).unwrap();
        let back: Op = serde_json::from_str(&json).unwrap();
        assert_eq!(Op::Add, back);
    }

    #[test]
    fn test_pushnum_serde_round_trip() {
        use crate::num::HpNum;
        let op = Op::PushNum(HpNum::from(42i32));
        let json = serde_json::to_string(&op).unwrap();
        let back: Op = serde_json::from_str(&json).unwrap();
        assert_eq!(op, back);
    }
}
