# Next Session: Skolem Constructor for Closed-Form T⁻³

## Context

We are validating the paper's thesis: "Correct strategy can be inferred purely from
game topology and rules, without search or training." The test case is Tak 4x4 vs
Tiltak MCTS (10,000 nodes).

The Krylov iteration (Bellman pre-image) has been computed through T⁻⁴:
- T⁻¹: bridge (immediate road win)
- T⁻²: fork (2 bridges, opponent blocks 1, other survives)
- T⁻³: fork_setup (placement guaranteeing fork survives all responses)
- T⁻⁴: fork_setup_setup (placement guaranteeing fork_setup survives)
- T⁻⁵ = ∅ (board-size exhaustion on 4x4)

## The Problem Discovered This Session

### 1. Pigeonhole independence is WRONG for Tak

The T⁻³ implementation used a pigeonhole shortcut: "≥2 fork cells → opponent blocks
at most 1 → one survives." This works for TTT where opponent's only action is
occupying cells. In Tak, the opponent can CREATE A BRIDGE (forcing threat) that
consumes our tempo instead of blocking a fork cell. The fork cells still exist but
we can't EXECUTE them because we must respond to the bridge.

**Game trace proof**: At ply 5, `is_fork_setup_cell(s, 1, 6)` returned 1 (fork setup
at b3). After we play b3, opponent plays c1. Result: we have fork at cell 10 BUT
opponent has bridge at cell 12. We're forced to block (Rule 2a > Rule 3). Fork is
unexecutable. The pigeonhole shortcut lied.

### 2. Correct T⁻³ requires ∀-quantification but causes Kleis timeout

The correct implementation directly evaluates:
```
∀r ∈ empty_cells: can_execute_fork(result(s, our_move, r)) = 1
```
where `can_execute_fork = bridge(us) ≥ 0 ∨ (fork(us) ≥ 0 ∧ bridge(opp) < 0)`

This is theoretically clean (evaluating T⁻³ on the current state is NOT search — it's
computing a measure). But it's O(12 × 16² × road_check) per candidate cell, and
T⁻⁴ calls T⁻³ recursively → O(n⁴). Kleis gets killed by the OS.

### 3. The Skolem Constructor Resolution

The paper says "no search." Evaluating T⁻ⁿ IS the feedback law, not search. But
practically we need a CLOSED-FORM function that gives the same answer.

This is exactly what `tictactoe_skolem.kleis` does: Z3 synthesizes a witness function
`f(position) → move` from the existential quantifier, expressed as a direct predicate
on the current state (density/betweenness was the TTT answer).

For Tak T⁻³, we need Z3 to synthesize:
```
fork_setup_condition(s, c) = 1  →  ∀r. can_execute_fork(result(s, c, r))
```

**Candidate closed-form condition (Condition A)**:
```
fork_setup_condition(s, color, c) =
  let s2 = sim_place(s, color, c) in
  fork_count(s2, color) ≥ 2 AND opp_bridge_count(s2) = 0
```

This says: our placement creates ≥2 fork opportunities AND the resulting state gives
the opponent NO bridge (so they can't create a forcing threat). Sound but possibly
incomplete (misses cases where fork survives despite opponent having a bridge, e.g.,
if we also have a bridge and can win first).

## What To Do Next

### The Key Realization: It's Just f(g(x))

The entire T⁻³ closed form is FUNCTION COMPOSITION of things we already have:

```kleis
define is_fork_setup_cell(surface, color, cell) =
  if is_empty_4(surface, cell) = 0 then 0
  else
    let s2 = sim_place(surface, color, cell) in       // g(x): produce next state
    let forks = count_fork_cells(s2, color) in        // f₁(y): count fork cells
    let opp_bridge = find_opp_bridge(s2, color) in    // f₂(y): check opp bridge
    if forks >= 2 then                                // fork exists
      if opp_bridge < 0 then 1                        // AND no forcing threat
      else 0
    else 0
```

That's it. No ∀-quantifier at runtime. No search. Just `f(g(x))` — Kleis evaluates
this natively. Every function (`sim_place`, `count_fork_cells`, `find_opp_bridge`)
already exists in tak4_knowledge.kleis.

The ∀-quantifier's role was at THEORY TIME only: it told us we need the
`opp_bridge < 0` conjunct. The runtime law is pure function composition.

Same for T⁻⁴:
```kleis
define is_fork_setup_setup_cell(surface, color, cell) =
  let s2 = sim_place(surface, color, cell) in
  let setups = count_fork_setup_cells(s2, color) in
  let opp_bridge = find_opp_bridge(s2, color) in
  if setups >= 2 then (if opp_bridge < 0 then 1 else 0)
  else 0
```

### Step 1: Replace the intractable ∀-loop with the composed form

In `tak4_knowledge.kleis`, replace the current `is_fork_setup_cell` (lines ~380-415,
the `fork_setup_survives_all` version that crashes) with the f(g(x)) version above.
Same for `is_fork_setup_setup_cell`.

### Step 2: Add Z3 soundness verification

In `tak4_two_terminal_krylov.kleis`, add axiom verifying that:
```
fork_count(sim_place(s,c)) ≥ 2 AND opp_bridge(sim_place(s,c)) < 0
  → ∀r. can_execute_fork(result(s, c, r))
```

### Step 3: Play games

With closed-form T⁻³/T⁻⁴, play against Tiltak MCTS.

## Current State of Files

- `tak4_knowledge.kleis`: Has the INTRACTABLE ∀-quantified T⁻³ and T⁻⁴ (lines ~360-460).
  This is what crashes Kleis. Needs to be replaced with Condition A.
- `tak4_two_terminal_krylov.kleis`: Theory file with corrected axioms (pigeonhole
  removed, ∀-quantifier formalized). Z3 examples pass. Needs Skolem structure added.
- `tak4_match/src/main.rs`: Match runner works, encodes surface/heights/second.
- The player currently loses 0-20 to Tiltak (before T⁻³ fix, using pigeonhole).
  With intractable fix, Kleis gets killed before completing ply 5.

## Key Insight for Paper

The relationship between levels:

| Level | TTT Independence | Tak Independence (WRONG) | Tak Independence (CORRECT) |
|-------|-----------------|--------------------------|---------------------------|
| T⁻² | Opp blocks 1 bridge | Same | Same (opponent MUST respond to bridges) |
| T⁻³ | Opp blocks 1 fork cell | Same (pigeonhole) | Opp can CREATE BRIDGE instead of blocking → Skolem needed |
| T⁻⁴ | N/A (TTT terminates) | Same (pigeonhole) | Same fix as T⁻³ |

At T⁻², pigeonhole works because the opponent MUST respond to our bridges (they lose
if they don't). At T⁻³+, the opponent is NOT forced to respond to our fork cells —
they can play ATTACKING moves instead. This is the "tempo disruption" phenomenon.

## Also From This Session

- Confirmed there are NO stacked pieces in any games (all heights 0 or 1)
- The opponent wins via height-1 spread captures (move single piece onto ours)
- The game traces show a "snake" pattern: opponent builds a1→b1→c1→c2→c3 and we
  keep walling the east end, but eventually they fork with 2 bridges

## Rules Reminder

- NEVER add heuristics — everything must be Bellman-derived
- Kleis evaluates Kleis — no bridge functions needed
- Build with `./scripts/build-kleis.sh`
- The Bellman methodology: operator iteration discovers measures at THEORY TIME,
  feedback law evaluates measures at RUNTIME (closed-form on current state)
