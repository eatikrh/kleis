---
name: kleis-patterns
description: >-
  Kleis Z3 theory-building patterns for avoiding solver blowup, structuring
  axioms, and handling conflicting hypotheses. Use when writing or debugging
  .kleis theory files, especially when Z3 returns Unknown, times out, or
  crashes with memory errors.
---

# Kleis Patterns

Patterns for writing .kleis theories that verify cleanly with Z3.
Each pattern includes the problem it solves, the solution, and a
reference example in the codebase.

---

## Pattern 1: Example-Local Premises

**Problem:** A theorem requires extra hypotheses (e.g. injectivity,
faithfulness) that, when added as structure axioms alongside existing
bidirectional `iff` predicates, cause Z3 existential fanout and
memory explosion.

**Solution:** Put the hypotheses inside the example's `assert` as
premises of an implication — not in a structure.  Z3 reasons
conditionally rather than asserting them globally.

```kleis
// ❌ BAD — global axioms cause fanout with iff predicates
structure InjectiveProjection {
    axiom inj : ∀(x : ℤ, y : ℤ). project(x) = project(y) → x = y
}
example "theorem" {
    assert(∀(U : Fib). observable_trivial(U) → U = fib_id)
}

// ✅ GOOD — hypothesis is a local premise in the implication
example "theorem" {
    assert(
        (∀(x : ℤ, y : ℤ). project(x) = project(y) → x = y)
        →
        ∀(U : Fib). observable_trivial(U) → U = fib_id)
}
```

**Reference:** `examples/cantor/pot_bridge.kleis` — "MAIN THEOREM"
uses `(hypothesis₁ ∧ hypothesis₂) → conclusion` inside assert.

---

## Pattern 2: Doctrine Parameterization

**Problem:** Two sets of axioms conflict (e.g. "CH holds" vs "CH fails",
or "strict doctrine" vs "anticipatory doctrine") and cannot coexist as
simultaneously-loaded structures.

**Solution:** Introduce a discriminant data type and parameterize the
conflicting operations by it. Each axiom is pinned to its tag value.

```kleis
data Doctrine = Strict | Anticipatory

operation lawful : Doctrine × Act → Bool

structure StrictRules {
    axiom req : ∀(a : Act).
        lawful(Strict, a) → armed_attack(target(a), attacker(a))
}

structure AnticipatoryRules {
    axiom req : ∀(a : Act).
        lawful(Anticipatory, a) →
            (armed_attack(target(a), attacker(a))
             ∨ imminent_attack(target(a), attacker(a)))
}
```

Both structures load, but their axioms never interfere because they
are scoped to different `Doctrine` values.

**Reference:** `examples/authorization/un_charter_article51.kleis`

---

## Pattern 3: Element-Driven Lazy Loading

**Problem:** A file has many structures, but loading all their axioms
for every example wastes solver time or causes conflicts.

**Solution:** Kleis loads a structure lazily — only when an example
references one of its **elements**. Operations declared at file scope
are always available, but a structure's axioms only enter the solver
when its elements are used.

Design principle:
- Put shared operations at file scope (outside any structure)
- Put axiom groups in separate structures, each with its own elements
- Examples that reference `model_A` load `NonInjectiveProjection`;
  examples that reference `model_C` load `FiberStructure`; etc.

```kleis
// File-scope operations (always available)
operation project : OntTag → ObsTag
operation ont_eq : OntTag → OntTag → Bool

// Structure A — loads only when model_A or model_B is referenced
structure NonInjectiveProjection {
    element model_A : OntTag
    element model_B : OntTag
    axiom distinct : ¬ont_eq(model_A, model_B)
    axiom same_obs : obs_eq(project(model_A), project(model_B))
}

// Structure B — loads only when model_C etc. is referenced
structure FiberStructure {
    element model_C : OntTag
    element model_D : OntTag
    axiom fiber_C : obs_eq(project(model_C), project(model_A))
    // ...
}
```

**Reference:** `examples/cantor/pot_bridge.kleis` — 9 structures,
only the relevant subset loads per example.

---

## Pattern 4: Never Use `iff` — Use Separate → Axioms

**Problem:** `iff(P, Q)` in Kleis is translated by the Z3 backend
(`src/solvers/z3/backend.rs`) to **Z3 boolean equality** `P == Q`,
NOT to `(P → Q) ∧ (Q → P)`.

Z3's `(= P Q)` creates a **definitional equality** — the solver can
freely substitute one side for the other in both directions via
E-matching. When P is a boolean function and Q is a quantified formula,
this creates a bidirectional rewriting system that amplifies
instantiation chains into matching loops → memory explosion.

**Solution:** Always use separate forward and backward `→` axioms.
Each direction gets its own independent trigger pattern. The backward
direction's trigger (`∀x. P(U,x)` as antecedent) is harder for Z3
to activate, keeping instantiation controlled.

```kleis
// ❌ iff → Z3 `==` → bidirectional rewriting loop → OOM
axiom def : ∀(U : Fib).
    iff(observable_trivial(U),
        ∀(x : ℤ). project(fib_act(U, x)) = project(x))

// ✅ Separate → axioms → independent Z3 trigger patterns
axiom def_fwd : ∀(U : Fib).
    observable_trivial(U) →
        ∀(x : ℤ). project(fib_act(U, x)) = project(x)
axiom def_bwd : ∀(U : Fib).
    (∀(x : ℤ). project(fib_act(U, x)) = project(x)) →
        observable_trivial(U)
```

This is NOT just "half the instantiation load" — it is a
fundamentally different Z3 encoding that avoids matching loops.
Even with BOTH directions as separate axioms, it works.

Similarly, in example asserts, replace `iff(A, B)` with
`and(A → B, B → A)`.

**Reference:** `theories/pot_projection_kernel_gauge_bridge.kleis`
— PredicateDefinitions uses fwd/bwd pattern for all 4 predicates.

**Root cause in Rust (DO NOT CHANGE without asking):**
`src/solvers/z3/backend.rs` line ~2926: `a._eq(&b)` for iff.

---

## Pattern 5: ℤ Encoding for Performance

**Problem:** Custom `data` types with constructors (e.g.
`data State = St(ℤ)`) create ADT overhead in Z3 — constructor/
destructor axioms, injectivity lemmas, datatype recognizers.

**Solution:** Use bare `ℤ` for state/observable encodings when the
structure is uninterpreted. The operations carry the semantics.

```kleis
// ❌ ADT overhead
data State = St(ℤ)
data Obs = Ob(ℤ)
operation project : State → Obs

// ✅ Lightweight — Z3 treats as plain integers
operation fib_act : Fib → ℤ → ℤ
operation project : ℤ → ℤ
```

**When to use `data` types:** When you need pattern matching on
constructors (e.g. `data Doctrine = Strict | Anticipatory`).

---

## Pattern 6: Closed-World Guards

**Problem:** Z3 can invent witnesses for existential quantifiers,
satisfying predicates you intended to be false in your scenario.

**Solution:** Add a "no evidence" structure that universally negates
the existential source.

```kleis
// Without guard: Z3 freely invents Intel(k) for any k
// and sets credible(Intel(k)) = true

// ✅ Closed-world guard prevents phantom witnesses
structure NoEvidence {
    axiom no_ev : ∀(e : ThreatEvidence). ¬evidence(Iran, US, e)
}
```

**Reference:** `examples/authorization/un_charter_article51.kleis`
— `NoEvidence` structure.

---

## Pattern 7: Bare-Variable Equality in Function Arguments

**Problem:** Inside `implies(...)` function arguments, `x = y` where
both sides are bare variables is parsed as a record literal, not an
equality expression.

**Solutions (in order of preference):**
1. Use `→` infix in structure axioms: `f(x) = f(y) → x = y`
2. Use `equals(a, b)` function inside `implies()` calls
3. Parenthesize: `implies(..., (x = y))` — works but less readable

```kleis
// ❌ Parser treats x = y as record literal inside implies()
axiom inj : ∀(x : ℤ, y : ℤ). implies(project(x) = project(y), x = y)

// ✅ Use → in structure axioms
axiom inj : ∀(x : ℤ, y : ℤ). project(x) = project(y) → x = y

// ✅ Use equals() inside implies() function calls
assert(∀(a : ℤ, b : ℤ). implies(f(a) = f(b), equals(a, b)))
```

Note: `f(x) = f(y)` works fine (function calls, not bare variables).
Only `x = y` where BOTH sides are plain variables triggers the issue.

---

## Pattern 8: Skip Consistency Check for Group-Theoretic Axioms

**Problem:** Kleis runs a consistency check (Phase 1: E-matching,
Phase 2: MBQI) before the first example to verify all loaded axioms
are mutually satisfiable. For group-theoretic axioms (`assoc`,
`act_compose`, identity, inverses), the consistency check must build
a model of an infinite group — which requires unbounded quantifier
instantiation. The check blows up (100K+ instantiations, OOM) even
though every actual proof is trivial (~100ms).

**Diagnosis:** With `KLEIS_Z3_DEBUG=1`, you see:
```
[Z3 DEBUG] check_consistency Phase 1: solver.check()...
[quantifier_instances] assoc : 75000 : ...
[quantifier_instances] act_compose : 45000 : ...
[Z3 DEBUG] Phase 1 done in 8085ms: Unknown canceled
[Z3 DEBUG] Phase 2: MBQI...
⚠️  Z3 memory watchdog: 2189MB used > 2048MB limit
```

Meanwhile subsequent examples (which skip the cached consistency
check) all verify in ~105ms.

**Solution:** Skip the consistency check entirely:

```bash
KLEIS_Z3_SKIP_CONSISTENCY=1 kleis test file.kleis
```

**When to use:** When the axiom set defines standard algebraic
structures (groups, rings, modules) whose consistency is known
a priori — the axioms are textbook definitions, not conjectures.

**When NOT to use:** When axioms are novel or machine-generated
and you genuinely need Z3 to check they aren't contradictory.

**How it works (Rust):**
`src/axiom_verifier.rs` line ~642: `KLEIS_Z3_SKIP_CONSISTENCY`
bypasses the `self.backend.check_consistency()` call. The
`consistency_checked` flag is set true so it's never retried.

**Reference:** `theories/pot_projection_kernel_gauge_bridge.kleis`
— run header documents this pattern.

---

## Diagnosing Z3 Failures

When Z3 returns Unknown, crashes, or times out, follow this procedure:

### Step 1: Enable Z3 debug logging

```bash
KLEIS_Z3_DEBUG=1 kleis test file.kleis 2>&1
```

This enables:
- Per-axiom timing during structure loading
- Quantifier instantiation profiling (`[quantifier_instances]` lines)
- MBQI trace (`(smt.mbqi ...)` lines)
- Solver statistics after each check

### Step 2: Read the quantifier profile

Look for `[quantifier_instances]` lines in the output:

```
[quantifier_instances] act_compose : 100000 :   0 : 2207 :   1 : 1
[quantifier_instances] obs_triv_fwd :     4 :   0 :    0 :   1 : 1
```

Format: `axiom_name : total_instances : ... : unique_terms : ...`

The **runaway axiom** is the one with 10,000+ instances. Common
culprits:
- `act_compose` — 3-variable axiom over uninterpreted functions
- `assoc` — 3-variable associativity
- Any axiom with nested `∀` quantifiers

### Step 3: Check Phase 1 vs Phase 2

Kleis's consistency check has two phases:
- **Phase 1 (E-matching):** 5s timeout. Trigger-based, incomplete
  for universally quantified axioms. Uses patterns to instantiate.
- **Phase 2 (MBQI):** 15s timeout. Model-based, systematically
  explores candidate models. More complete but heavier.

Both try to prove SAT (axioms are consistent). For group axioms,
neither can build an infinite model in bounded time.

```
[Z3 DEBUG] check_consistency Phase 1: solver.check()...
→ (runs for 8 seconds, 100K instantiations, Unknown canceled)

[Z3 DEBUG] check_consistency Phase 2: MBQI with 15000ms timeout...
→ (assoc: 196K instances, memory watchdog kills at 2189MB)

[Z3 DEBUG] verify_axiom: calling solver.check()...
→ Unsat in 101ms  ← the actual proof is trivial
```

If Phase 1+2 (consistency check) is the bottleneck but verification
is fast, use `KLEIS_Z3_SKIP_CONSISTENCY=1` (Pattern 8).

If verification itself is slow, the axiom set is too large for the
proof. Split the file so each example loads fewer axioms.

### Step 4: Check z3.log

```bash
# ALWAYS truncate before a fresh test run
: > z3.log

# Run the test
KLEIS_Z3_SKIP_CONSISTENCY=1 KLEIS_Z3_DEBUG=1 kleis test file.kleis 2>&1

# Check what Z3 wrote
ls -lh z3.log && wc -l z3.log
```

**IMPORTANT:** z3.log accumulates across evaluations. Always truncate
before a new test so you get a clean trace. A stale 143MB log mixed
with a new query makes diagnosis impossible.

Z3 writes its internal trace here. The file contains `[push]`/`[pop]`
scoping markers, `[assert]` lines, and `[check-sat]` markers.

**What the log tells you:**

| Pattern | Meaning |
|---------|---------|
| `[begin-check]` present, no `[end-check]` | Z3 crashed mid-solve |
| `[begin-check]` absent | Crash before Z3 invoked (Kleis expansion) |
| `[end-check] sat` / `unsat` | Z3 completed — check result interpretation |
| Empty (0 lines) | Z3 never invoked — crash in Kleis front-end |
| Truncated mid-expression | OOM during formula construction |
| File > 100MB | BV expansion blowup — kill and test subcomponents |

**If the log is empty despite `KLEIS_Z3_DEBUG=1`:** Kleis's debug
output goes to **stderr**, not z3.log. The `[quantifier_instances]`
lines and timing info appear in the terminal output. z3.log only
contains Z3's internal SMT2 trace, not Kleis's debug wrapper output.

Read the **stderr output** from the command (Step 1) for the
quantifier profile. Read z3.log only when you need the raw SMT2
assertions Z3 received.

### Step 5: Use env vars to constrain the search

```bash
KLEIS_Z3_MEMORY_MB=4096 kleis test file.kleis    # Raise memory
KLEIS_Z3_TIMEOUT_MS=5000 kleis test file.kleis    # 5s hard timeout
KLEIS_Z3_RLIMIT=5000000 kleis test file.kleis     # Deterministic limit
```

---

## Kleis CLI Reference

### Commands

| Command | Purpose |
|---------|---------|
| `kleis test <file>` | Run example blocks as tests |
| `kleis test -e <name> <file>` | Run only examples matching name |
| `kleis test -v <file>` | Verbose output per example |
| `kleis test --raw-output <file>` | Raw output (for piping to typst) |
| `kleis eval <expr>` | Evaluate an expression |
| `kleis eval -f <file>` | Evaluate a file |
| `kleis check <file>` | Parse + type check only |
| `kleis repl` | Interactive REPL |
| `kleis repl -l <file>` | REPL with file preloaded |
| `kleis server` | LSP + DAP for IDE integration |
| `kleis mcp -p <policy>` | Policy enforcement MCP server |
| `kleis theory-mcp` | Theory-building MCP server |
| `kleis review -p <policy> <files>` | CLI/CI code review |
| `kleis review -f -p <policy> <files>` | Show failures only |
| `kleis review -a -p <policy> <files>` | With LLM advisory |
| `kleis review -B main -p <policy> <files>` | Diff-aware review |

### Z3 Environment Variables

| Variable | Default | Purpose |
|----------|---------|---------|
| `KLEIS_Z3_DEBUG=1` | off | Full diagnostics: axiom timing, QI profile |
| `KLEIS_Z3_SKIP_CONSISTENCY=1` | off | Skip axiom consistency check (Pattern 8) |
| `KLEIS_Z3_TIMEOUT_MS=N` | 0 (none) | Hard timeout (can crash Z3 mid-solve) |
| `KLEIS_Z3_RLIMIT=N` | 0 (none) | Deterministic work-unit limit (reproducible) |
| `KLEIS_Z3_MEMORY_MB=N` | 2048 | Memory limit; 0 = unlimited |
| `KLEIS_Z3_TACTIC=name` | auto | Solving tactic (`ufbv`, `nlsat`, `qfbv`, etc.) |

Compose tactics with `+`: `KLEIS_Z3_TACTIC=elim-small-bv+ufbv`

### Build

Always build with `./scripts/build-kleis.sh`, never raw `cargo build`.

---

## Pattern 9: SAT/UNSAT Interpretation for Existentials

**Problem:** An `assert(∃(g : Fib). P(g))` returns "Assertion disproved"
(UNSAT). This may look like a Z3 failure but can be a legitimate
mathematical result — the axioms genuinely prevent the existential
from being satisfied.

**Diagnosis with `KLEIS_Z3_DEBUG=1`:**
```
[Z3 DEBUG] verify_existential: calling solver.check() (7000ms watchdog)...
(smt.mbqi "started")
(smt.mbqi :failed orbit_fwd)
...
[Z3 DEBUG] verify_existential: solver.check() returned Unsat in 104ms
```

When MBQI returns **Unsat quickly** (not Unknown/timeout), and the
quantifier instance count is low (<100), the result is reliable: Z3
has proved no such witness exists under the loaded axioms.

**When this is a genuine mathematical result:**
Existentials used as "SAT witnesses" to show a property is achievable
may be disproved when the axioms are stronger than expected. Example:
orbit-quotient axioms with Skolemized witnesses can force
`G_{Q_H} = H` without the free-action hypothesis, because the
backward witness `orbit_witness(x, gx)` constrains `g` to be in `H`
via the group action axioms.

**When this is a Z3 artifact:**
If MBQI returns Unknown (timeout/canceled) rather than Unsat, and
quantifier instances are 10K+, Z3 failed to build a model — the
existential might still be satisfiable. Check the MBQI `:failed`
lines and instance counts.

**Reference:** `theories/pot_projection_gauge_realizability.kleis`
— G-REAL-4 SAT witness returns Unsat because the orbit axioms are
  stronger than freeness alone.

---

## Pattern 10: Associativity Blowup on Composition Proofs

**Problem:** Proofs that require composing group elements (e.g.,
`fib_compose(fib_inv(h), g)`) trigger runaway `assoc` instantiation
(300K+ instances) because Z3 explores all associativity rewritings
of nested `fib_compose` terms.

**Symptoms (from `KLEIS_Z3_DEBUG=1`):**
```
[quantifier_instances] assoc : 305919 : 0 : 81143 : 1 : 1
[Z3 DEBUG] verify_axiom: solver.check() returned Unknown in 7016ms
```

**Solutions:**
1. If the proof is trivial (one composition step), try dropping
   `assoc` — put it in a structure with an `element` so it only
   loads when referenced. Many proofs don't actually need associativity.
2. Split the proof into steps: prove intermediate lemmas in
   separate examples that each require fewer composition chains.
3. For equivalence-relation proofs (reflexivity, symmetry,
   transitivity of orbit equivalence), orbit_fwd + H_inv + H_compose
   suffice — associativity of the ambient group is often unnecessary.

**Reference:** `theories/pot_projection_gauge_realizability.kleis`
— G-REAL-5b orbit symmetry hits 305K assoc instances.

---

## Anti-Patterns

### ❌ Using `iff` in predicate definitions
`iff(P,Q)` → Z3 `P == Q` → bidirectional rewriting loops.
Always use separate `→` axioms (see Pattern 4).

### ❌ Putting conditional hypotheses in structures
If a hypothesis is only needed for one theorem, it should be an
example-local premise, not a structure axiom that loads globally.

### ❌ Too many axioms in one file
Structures without `element` declarations load for EVERY example.
If examples need different axiom subsets, split into separate files.
The consistency check (Phase 1) scales with total axiom count.

### ❌ Using `data` types for uninterpreted sorts
`data State = St(ℤ)` adds ADT machinery Z3 must reason about.
Use bare `ℤ` or uninterpreted sorts via operations.

### ❌ Retrying the same Z3 call hoping for different results
If Z3 crashes or returns Unknown, run with `KLEIS_Z3_DEBUG=1` first.
Read the quantifier profile. Restructure axioms, don't retry blindly.

### ❌ Treating UNSAT existentials as failures
When `assert(∃(...). P)` returns "Assertion disproved" (Unsat), this
may be a genuine mathematical result — the axioms prevent any witness.
Check the instance count: low instances + fast Unsat = reliable proof
that no witness exists. See Pattern 9.

### ❌ Interpreting `assert` syntax without parentheses
In Kleis, `assert(∀(...)...)` requires the outer parentheses:
```kleis
// ❌ Parse error
assert ∀(x : ℤ). P(x)

// ✅ Correct
assert(∀(x : ℤ). P(x))
```
Every `assert` must have parentheses around its argument.

### ❌ Using `= true` for Bool predicates
Kleis sorts `Bool` as a first-class type. Comparing `pred(x) = true`
creates a `Bool vs Int` sort mismatch because `true` may be resolved
as an integer constant.
```kleis
// ❌ Sort mismatch: Bool vs Int
axiom H_id : in_H(fib_id) = true

// ✅ Bare predicate
axiom H_id : in_H(fib_id)
```

### ❌ Assuming `iff(P, Q)` means `(P → Q) ∧ (Q → P)` in Z3
It doesn't. Kleis translates `iff` to Z3 boolean equality `P == Q`.
See Pattern 4 for the correct alternative.
