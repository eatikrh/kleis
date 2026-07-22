# Next Session: K2_exact Construction (Phase 3)

## Current State (2026-07-21)

### Phase Summary

| Phase | Description | Status |
|-------|-------------|--------|
| 1 | Canonical semantic foundation | COMPLETE AND FROZEN |
| 2 | K1_exact controller audit | COMPLETE |
| 3 | K2_exact construction | NEXT |

### Validated Executable Loop

```
canonical state
  → K1_exact
  → extracted action witness
  → canonical After
  → TerminalWin confirmed
```

### Phase 2 Audit Results (all pass)

| Test | Scenario | Witness |
|------|----------|---------|
| 1 | Placement road win | target=12, piece=1 |
| 2 | Spread road win | src=2, dir=0, k=1, d1=1 |
| 3 | Flat-count win | target=15, piece=3 |
| 4 | Opponent immediate-win detection | target=12, piece=2 (Black road) |
| 5 | Canonical successor replay | After + TerminalWin confirmed |

### Solver Corrections (in `src/solvers/z3/backend.rs`)

Three semantic fixes applied during Phase 2:

1. **Positive-polarity existential skolemization** — nested existentials in K1_exact
   were invisible as bound Z3 variables. Added `skolemize_exists` flag to expose
   them as free constants for witness extraction. Does not change satisfiability.

2. **Polarity tracking under negation and implication** — `negation_depth` field
   prevents skolemization of existentials under odd negation depth.
   Ensures `¬(∃x. P(x)) ≡ ∀x. ¬P(x)` remains sound.

3. **Existential where-clause conjunction** — fixed `∃x where C(x). P(x)` from
   incorrect implication `C(x) ⟹ P(x)` to correct conjunction `C(x) ∧ P(x)`.
   This fix benefits all Kleis theories, not just Tak.

### Architecture (single canonical foundation)

```
tak4_full_semantics.kleis (SINGLE SEMANTIC AUTHORITY)
    ├── Layers 1-4: Frozen transition kernel (tak4-transition-kernel-v1)
    ├── Layer 5: TerminalWin (operations + axioms)
    ├── Layer 6: Define-based state views (syntactic expansion, no MBQI)
    └── Layer 7: K1_exact(p) ⟺ ∃a. Legal(a) ∧ TerminalWin(After(s,a), p)
```

### Frozen Tags

| Tag | Content | Validation |
|-----|---------|------------|
| `tak4-transition-kernel-v1` | LegalMove + After | Gate sequence verified |
| `tak4-k1-exact-v1` | K1_exact + state views | 8-gate construction + 5-audit end-to-end |

---

## IMMEDIATE NEXT STEP: Phase 3 — K2_exact

### Definition

```
K2_exact(p) = ∃a. LegalMove(a) ∧ ∀r. LegalMove(opp, r) ⟹ A₁(After(After(s,a), r))
```

where `A₁ = TerminalWin ∪ K1_exact`.

### Methodology: Eight-Gate Validation Sequence

Preserve the layered view architecture. Each gate is independently testable.

| Gate | Target | Description |
|------|--------|-------------|
| 1 | Player successor views | Define After_player_view — surface/depth/reserve expressions for s' = After(s, a). Validate against frozen After for both placement and spread. |
| 2 | Opponent successor views | Define After_opponent_view — surface/depth/reserve expressions for s'' = After(s', r). Validate against frozen After on s'. |
| 3 | A₁ views | Define A1_view(p, ...) = terminal_win_view(...) ∨ K1_exact_view(...) over successor-of-successor expressions. |
| 4 | Placement responses | Verify A₁ holds for concrete placement responses on a known K2 state. |
| 5 | Spread responses | Verify A₁ holds for concrete spread responses on a known K2 state. |
| 6 | Universal response aggregation | ∀r. Legal(r) ⟹ A₁(After(s', r)) — full opponent quantification. |
| 7 | K₂ witness extraction | K2_exact(p) satisfiable on a constructed state; extract winning action. |
| 8 | Canonical replay | Replay extracted action through After; verify opponent cannot escape A₁. |

### Gate 1 Scope (narrow)

Define and validate the player-successor state view alone:
- Every surface, depth, and reserve expression representing s' = After(s, a)
  must agree with the frozen After relation for both placement and spread witnesses.
- Do NOT introduce the opponent quantifier or A₁ yet.
- Only once Gate 1 equivalence is mechanically confirmed should Gate 2 compose
  a second transition over those expressions.

### Key Prediction

The major obstacle will likely NOT be the universal quantifier itself.
It will probably be efficient representation of the opponent response family.
This is where the rewrite-generator algebra may re-enter — but only after
K2_exact exists as an exact oracle against which any factorization is judged.

---

## Discipline

- Construct exact K2 over canonical semantics
- Use layered views and the eight-gate validation sequence
- Do NOT introduce semantic compression before K2_exact exists
- Do NOT compress the response family before it is characterized exactly

---

## Broader Pipeline

```
Canonical transition kernel                    ← DONE (frozen)
        ↓
TerminalWin                                    ← DONE
        ↓
K1_exact (persisted, player migrated)          ← DONE
        ↓
End-to-end controller audit (5 cases)         ← DONE
        ↓
K2_exact (eight-gate sequence)                ← NEXT
        ↓
K2_compact (compression theorem)
        ↓
Higher levels + saturation
        ↓
Full controller → Beat Tiltak
```

## What NOT to do

- Do NOT modify the transition kernel (Layers 1-4) — FROZEN
- Do NOT load tak4_legacy_bv.kleis in the controller — it is retired
- Do NOT add language extensions for state abstraction — defines work
- Do NOT use Python generators — everything stays in Kleis
- Do NOT attempt MBQI-based encoding — use defines exclusively
- Do NOT reference tak4_bv.kleis anywhere new — it is now tak4_legacy_bv.kleis
- Do NOT build a monolithic K2 formula — use layered views
- Do NOT compress before exact K2 exists

## Key files (single semantic authority)

- `examples/games/tak4_full_semantics.kleis` — THE canonical theory
- `examples/games/tak4_match/src/main.rs` — controller (uses canonical theory)
- `examples/games/tak4_legacy_bv.kleis` — historical artifact only
- `docs/papers/tak4_strategy_paper.kleis` — paper
- `src/solvers/z3/backend.rs` — Z3 backend with polarity-aware witness extraction

## Technical notes

### Define vs Operation encoding
For predicates with many parameters and internal existentials, ALWAYS use
`define` (syntactic expansion) rather than `operation + axiom` (MBQI-based).

### material_invariant
All test states for 4x4 Tak MUST satisfy:
`sum(depths over 16 cells) + reserve(1) + reserve(2) = 30`
Violating this causes Z3 to correctly DISPROVE the state — it is
axiomatically impossible, not a solver failure.

### Kleis structure name collision
Structures with identically-named operations CANNOT coexist in the same
.kleis file. Kleis declares all operations globally.

## D₁ Validation (FROZEN — do not reopen)

**Status: VALIDATED_STRONG** — Zero FP, zero replay failures, 5 classified FN.
Confusion matrix: TP=177, TN=74, FN=5, FP=0.
