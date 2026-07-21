# Next Session: K₁ Exact-vs-Compact Equivalence → Tiltak Play

## Current State (2026-07-21): K1_exact COMPLETE — Clean Bellman Architecture

### Architecture Achieved (FROZEN)

```
frozen transition kernel (tak4-transition-kernel-v1)
        ↓
define-based state views (syntactic expansion, no MBQI)
        ↓
single canonical terminal specification (terminal_win_view)
        ↓
K1_exact(p) ⟺ ∃a. Legal(a) ∧ TerminalWin(After(s,a), p)
```

### K1_exact Implementation (via Theory MCP defines)

**Defines submitted and validated:**
1. `road_ew_view(p, s0..s15)` — EW road via topological ordering (32 witnesses)
2. `road_ns_view(p, s0..s15)` — NS road via topological ordering
3. `flat_count_view(p, s0..s15)` — flat count for player
4. `board_full_view(d0..d15)` — all cells occupied
5. `game_ended_view(d0..d15, r1, r2)` — board full or reserve exhausted
6. `has_road_view(p, s0..s15)` — EW ∨ NS road
7. `terminal_win_view(p, s0..s15, d0..d15, r1, r2)` — complete terminal predicate
8. `K1_exact(p)` — existential over legal actions with successor terminal views

### Validation (8-gate sequence — all pass)

| Gate | Test | Result |
|------|------|--------|
| 1 | road_ew_view on concrete surfaces (+/−) | ✓ / ✓ |
| 2 | road_ew_view on surface() expressions | ✓ |
| 3 | road_ew_view on ap_stack (+/−) | ✓ / ✓ |
| 4 | road_ew_view on as_stack (+/−) | ✓ / ✓ |
| 5 | flat_count_view, board_full_view, game_ended_view | ✓ |
| 6 | terminal_win_view ⇔ terminal_win (road, wall-block, flat-win) | ✓ |
| 7 | terminal_win_view(ap_*/as_*) ⇔ terminal_win on materialized successor | ✓ |
| 8 | K1_exact — placement win, spread-only win, early-game negative | ✓ / ✓ / ✓ |

### Key Methodological Result

The earlier 17-parameter failure was NOT caused by formula size or road
connectivity complexity. It was caused by `operation + universally quantified
axiom + MBQI`. The `define` route eliminates this entirely: the evaluator
expands syntactically, Z3 receives a ground formula.

## IMMEDIATE NEXT STEP: K1_exact ≡ K1_compact Equivalence

You already have a compact K₁ formulation (from the earlier Krylov iteration).
Now you have an exact semantic oracle against which it can be evaluated:

```
K1_exact (define-based, from canonical kernel)
    ↓
compare with existing compact K1 (tak4_bv.kleis)
    ↓
classify every mismatch
    ↓
prove or repair equivalence
    ↓
compile first playable controller
    ↓
play White against Tiltak
```

### How to compare

1. Load both theories (tak4_full_semantics.kleis + tak4_bv.kleis)
2. For sampled states, evaluate both K1_exact(1) and K1_compact(1)
3. Any disagreement is a refinement bug in the compact predicate
4. Once agreement is established, the compact predicate becomes the runtime

### Key files
- `examples/games/tak4_full_semantics.kleis` — canonical transition kernel
- `examples/games/tak4_bv.kleis` — compact K-level predicates
- `docs/papers/tak4_strategy_paper.kleis` — paper (updated with K1_exact section)

## What NOT to do:
- Do NOT modify the transition kernel — FROZEN
- Do NOT add language extensions for state abstraction — defines work
- Do NOT use Python generators — everything stays in Kleis
- Do NOT jump to K2_exact before settling K1 exact/compact equivalence
- Do NOT attempt MBQI-based encoding — use defines exclusively

## D₁ Validation (FROZEN — do not reopen)

**Status: VALIDATED_STRONG** — Zero FP, zero replay failures, 5 classified FN.
Confusion matrix: TP=177, TN=74, FN=5, FP=0.

## Broader pipeline:

```
Canonical transition kernel                    ← DONE (frozen)
        ↓
TerminalWin                                    ← DONE
        ↓
K1_exact                                       ← DONE ← YOU ARE HERE
        ↓
K1_exact ≡ K1_compact equivalence              ← NEXT
        ↓
First Tiltak game (White, K1 controller)
        ↓
K2_exact (∀r: A1(After(s,a,r)))
        ↓
K2_exact ≡ K2_compact (rewrite algebra)
        ↓
Higher levels + saturation
        ↓
Full controller → Beat Tiltak
```

## Technical note: Kleis structure name collision

Structures with identically-named operations/elements CANNOT coexist in the
same .kleis file. Kleis declares all operations globally (shared Z3 functions)
and only loads axioms for the `use`d structure. Having two structures with the
same operation name causes Z3 proof failures due to unintended term interactions.

**Solution:** Put structures with overlapping names in separate files.

## Technical note: Define vs Operation encoding

For predicates with many parameters and internal existentials, ALWAYS use
`define` (syntactic expansion) rather than `operation + axiom` (MBQI-based).
The `define` route eliminates the quantifier-instantiation barrier entirely.
This is the lesson from the K1_exact implementation.
