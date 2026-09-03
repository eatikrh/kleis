#import "@preview/lilaq:0.5.0" as lq
#set page(
  paper: "us-letter",
  margin: (top: 1in, bottom: 1in, left: 1in, right: 1in),
  numbering: "1",
  header: align(right)[_Preprint_],
)
#set text(
  font: "New Computer Modern",
  size: 11pt,
  lang: "en",
)
#set par(
  justify: true,
  leading: 0.65em,
  first-line-indent: 1em,
)

// No indent after headings
#show heading: it => {
  it
  par(text(size: 0pt, ""))
}
#set heading(numbering: "1.1")

// Section headings (level 1)
#show heading.where(level: 1): it => {
  v(1em)
  if it.numbering != none {
    text(size: 12pt, weight: "bold")[#counter(heading).display() #it.body]
  } else {
    text(size: 12pt, weight: "bold")[#it.body]
  }
  v(0.5em)
}

// Subsection headings (level 2)
#show heading.where(level: 2): it => {
  v(0.8em)
  text(size: 11pt, weight: "bold")[#counter(heading).display() #it.body]
  v(0.4em)
}

// Subsubsection headings (level 3)
#show heading.where(level: 3): it => {
  v(0.6em)
  text(size: 10pt, weight: "bold", style: "italic")[#counter(heading).display() #it.body]
  v(0.3em)
}
#set figure(placement: auto)
#show figure.caption: it => {
  text(size: 9pt)[#it]
}
#show link: it => text(fill: blue.darken(20%))[#underline[#it]]


#align(center)[
  #text(size: 17pt, weight: "bold")[Operator Constraints from Kernel Geometry: A Status Report]
  
  #v(1em)
  
  Engin Atik#super[1]
  
  #v(0.5em)
  
  #super[1]Kleis Research, https://kleis.io
]

#v(1em)

#align(center)[
  #rect(width: 85%, stroke: none)[
    #align(left)[
      #text(weight: "bold")[Abstract]
      #v(0.3em)
      #text(size: 10pt)[Three results in the projected-ontology program are placed in a common methodological frame. For a real scalar field, the causal kernel extraction forces formal self-adjointness of the physical operator and therefore the existence of a stationary-action principle. For a spinor field, the same kernel architecture forces the principal symbol into the Clifford algebra class. For the gauge/vector sector, lifting the Riesz kernel to a trivial vector bundle and localizing an internal symmetry forces connection transformation structure and curvature kinematics. None of these results derives specific equations of motion. All three constrain the mathematical form that dynamics must take: the scalar operator must support a variational formulation, the fermionic operator must carry Clifford multiplication, and the gauge-sector operator must carry connection and curvature structure. This note describes the emerging pattern and identifies the remaining open questions: the gauge group and gauge dynamics.]
    ]
  ]
]

#text(size: 9pt)[*Keywords:* projected ontology, operator constraints, causal kernel, variational principle, Clifford algebra, gauge sector]

#v(1em)


= The Pattern

The projected-ontology program (POT) asks whether the mathematical structures of fundamental physics are forced by a single architectural requirement: that distinct physical sectors project onto one common causal geometry [Atik2026a].

This question can be pursued at several levels. At the most ambitious level, one would derive specific equations of motion --- the Einstein equation, the Dirac equation, the Yang--Mills equation --- from the kernel architecture alone. We have not done that. Instead, we have been working one level upstream, asking what structural constraints the kernel imposes on the space of _admissible operators_ before dynamics is even formulated.

Two sectors have now been completed:

#table(
  columns: 3,
  align: (left, left, left),
  [*Sector*], [*Question*], [*Answer*],
  [Scalar], [Must the operator support a variational formulation?], [Yes: self-adjointness is forced [Atik2026a]],
  [Fermion], [Must the principal symbol carry a specific algebra?], [Yes: Clifford is forced [Atik2026b]],
  [Gauge/vector], [Must the operator carry internal symmetry structure?], [Kinematics derived [Atik2026f]; group and dynamics open],
)

In both cases, the conventional explanatory direction is reversed. Standard formulations begin with the mathematical structure --- an action, a Clifford bundle --- and derive consequences. The kernel program begins with causal compatibility and discovers the structure as a consequence.

The results sit at the boundary between geometry and dynamics:
$ "kernel geometry" arrow.r "admissible operator structure" arrow.r "variational/algebraic constraints" arrow.r "dynamics". $

We are standing immediately to the left of the last box.

= What the Two Results Actually Say

=== The scalar sector

For a real scalar field whose dynamics are extracted from an admissible Lorentzian Riesz kernel, the physical operator $P = square_g - U$ is formally self-adjoint [Atik2026a]. Self-adjointness implies:

+ A natural quadratic action functional $S[phi]$ whose stationary points reproduce $P phi = J$.
+ A Green/Lagrange reciprocity identity.
+ A conserved bilinear pairing on the solution space.

The Lagrangian density $cal(L) = -1\/2 sqrt(|g|)(g^(mu nu) partial_mu phi partial_nu phi + U phi^2)$ is derived by integration by parts, and the Euler--Lagrange equation recovers the original operator. The result does not determine $U$ --- that is dynamics. It establishes that whatever $U$ turns out to be, the operator admits a variational formulation.

=== The fermionic sector

For a spinor field in four Lorentzian dimensions, the kernel architecture forces the principal symbol into the Clifford algebra class [Atik2026b]. The proof proceeds by:

+ *Representation selection:* a four-dimensional complex $"Spin"^+(1,3)$-module admitting a nonzero equivariant vector symbol is uniquely the Dirac representation $S_L plus.o S_R$.
+ *Multiplicity-one:* Schur's lemma restricts the symbol to the two canonical Weyl intertwiners.
+ *Quadratic identity:* a symmetric-square decomposition derives $sigma overline(sigma) = q I_2$ from representation theory, not from Clifford algebra.
+ *Normalization:* the characteristic determinant forces $A(xi)^2 = epsilon q(xi) I_4$ with $epsilon = plus.minus 1$.

The result does not determine the mass, coupling constants, or interaction structure --- that is dynamics. It establishes that whatever first-order operator the kernel extracts, its principal symbol must satisfy Clifford multiplication.

=== The common structure

Both results have the same logical shape:

$ "causal kernel" arrow.r "extracted operator" arrow.r "structural constraint on operator class". $

The scalar constraint (self-adjointness) says the operator must admit an action. The fermionic constraint (Clifford symbol) says the operator must be Dirac-type. Neither says which particular operator nature chooses within that class.

= Why Spinors Were the Natural Second Test

The scalar sector involves the trivial Lorentz representation $(0, 0)$. The question "what algebra must the operator carry?" does not arise for a scalar --- there are no matrix-valued coefficients. The simplest nontrivial representation is spin-$1\/2$.

Going from scalar to spinor changes the mathematical problem qualitatively:

$ "second-order scalar operator" quad arrow.r quad "matrix-valued first-order symbol". $

This raises a question that has no scalar analogue: what algebra must the coefficient matrices $A^mu$ satisfy? The answer turns out to be Clifford.

Two additional features made spinors an ideal test:

*Shared geometry.* The scalar sector had already fixed the quadratic form $q(xi) = g^(mu nu) xi_mu xi_nu$. The Zeroth Postulate requires all sectors to inhabit the same causal geometry. The fermionic characteristic structure therefore had to encounter the same $q$:
$ det A(xi) = q(xi)^2. $
The two sectors meet at $q$. If the fermionic kernel had required an unrelated geometry, the program would have faced a serious problem.

*Minimal extra structure.* The gauge/vector sector $(1\/2, 1\/2)$ immediately brings gauge redundancy, constraints, quotient spaces, and the distinction between longitudinal and transverse modes. Disentangling what comes from the kernel and what comes from gauge machinery would be considerably harder. The spin-$1\/2$ sector avoids these complications while still being representation-theoretically nontrivial.

= The Gauge Sector

The natural progression is:
$ (0, 0) arrow.r (1\/2, 0) plus.o (0, 1\/2) arrow.r (1\/2, 1\/2) arrow.r dots.c $

=== Connection kinematics from kernel equivariance

A recent result [Atik2026f] addresses the gauge sector from a different direction than the projection-fiber framework. Starting from the Lorentzian Riesz convolution family $K_alpha$, lifting to a trivial vector bundle $E = M times V$ via $K_(alpha,E) = K_alpha times.o I_V$, and localizing an internal symmetry $U arrow.r U(x)$, the derivation proceeds:

+ Every constant fiber automorphism commutes with $K_(alpha,E)$: $"Aut"(V) subset C_("op")(K_(alpha,E))$.
+ Localization breaks equivariance: the bare kernel and local symmetry are algebraically incompatible.
+ Among multiplicative fiber completions, local equivariance is _equivalent_ to the transformation law $M'(x,y) = U(x) M(x,y) U(y)^(-1)$ (39 Z3-checked claims).
+ The first jet of $M$ transforms as $B'_mu = U B_mu U^(-1) - (partial_mu U) U^(-1)$ --- the connection transformation law.
+ Path-dependent loop transport yields curvature $C_(mu nu) = partial_mu B_nu - partial_nu B_mu + [B_mu, B_nu]$ transforming in the adjoint.

The three-sector pattern is now:
$ "scalar:" quad & "projection coherence" arrow.double "self-adjointness\/action", \
"spinor:" quad & "kernel geometry + covariance" arrow.double "Clifford structure", \
"gauge:" quad & "kernel commutant + localization" arrow.double "connection\/curvature kinematics". $

Crucially, the result is purely kinematical. The gauge group remains unconstrained: $"Aut"(V)$ admits all fiber automorphisms equally. No action, field equation, coupling constant, or dynamics is derived. The status is therefore:

#table(
  columns: 2,
  align: (left, left),
  [*Gauge kinematics*], [Derived: connection transformation law + curvature structure],
  [*Gauge group*], [Open: nothing selects $U(1)$, $"SU"(2)$, $"SU"(3)$, or compactness],
  [*Gauge dynamics*], [Open: no action $"tr" C_(mu nu) C^(mu nu)$ or field equation],
)

=== Projection fibers and gauge freedom

The gauge/vector sector is also not virgin territory from the projection-fiber side. A substantial thread running through the POT corpus already identifies projection fibers --- the preimages $"Fib"(o) = Q^(-1)(o)$ of a projection map --- as the structural mechanism behind gauge freedom. Several earlier papers develop this explicitly:

- The _projection fiber_ framework formalizes gauge equivalence as non-injectivity of projection: distinct latent realizations $x_1 eq.not x_2$ map to the same observable $Q(x_1) = Q(x_2)$ [Atik2026c].
- A separate paper derives $d^2 = 0$ plus the POT admissibility conditions as sufficient to produce Maxwell structure, classifying electrodynamics as an admissible gauge sector [Atik2026d].
- The non-Abelian extension identifies the admissibility defect with the Lie bracket, connecting fiber non-invariance to confinement [Atik2026e].

The gauge concept also surfaces in less obvious places: the gravity paper distinguishes physical invariants from formulation fibers; the factorization paper interprets those fibers as different factorizations over the same observable content; the Navier--Stokes epilogue identifies the ambiguity in recovering velocity from vorticity as a null-space phenomenon and draws the explicit analogy
$ "fluid gradient freedom" quad lr(arrow.l.r) quad "EM exact-form freedom" quad lr(arrow.l.r) quad "Yang--Mills gauge freedom", $
with the general interpretation that gauge freedom is associated with what the relevant projection cannot distinguish.

The sharper question, then, is not whether POT can accommodate gauge structure --- it manifestly does --- but whether the projection-fiber structure already native to POT can be _forced_ into ordinary gauge equivalence under vector-sector constraints:
$ A tilde A + d chi quad "(Abelian)", quad A tilde g A g^(-1) + g d g^(-1) quad "(non-Abelian)". $

That is a very different problem from approaching gauge theory for the first time. The ontological mechanism
$ "many latent realizations" arrow.r "one observable" $
is already present for independent reasons. The question is whether a forcing theorem --- analogous to the scalar and fermionic results --- can connect it to the familiar physical realization.

This would fit naturally into the progression:
$ "scalar:" quad & "projection coherence" arrow.double "self-adjointness/action", \
"spinor:" quad & "kernel geometry + covariance" arrow.double "Clifford structure", \
"gauge:" quad & "projection fibers + vector covariance" arrow.double.r^? "gauge equivalence". $

The third line is particularly interesting because "projection fiber" is native POT language --- unlike Spin groups or Clifford algebras, the central concept would not be imported from the physical theory being recovered.

That said, the existence of suggestive earlier results does not constitute a proof. The earlier gauge papers work at a different level of rigor than the scalar and fermionic forcing theorems (which have 36 and 83 Z3-checked claims respectively). The real test is whether the projection-fiber mechanism can be turned into the same kind of clean forcing theorem --- without quietly assuming gauge transformations somewhere upstream.

= Scope and Limitations

Several things should be stated plainly.

*This is not a derivation of dynamics.* Neither result determines specific equations of motion. The scalar result does not derive the Klein--Gordon mass or any interaction potential. The fermionic result does not derive the electron mass, electromagnetic coupling, or any particular Dirac equation. Both results constrain the _form_ that dynamics must take, not its content.

*This is not a claim of novelty for the ingredients.* The mathematical tools --- Clebsch--Gordan decomposition, Schur's lemma, Cayley--Hamilton, Helmholtz conditions, Green-hyperbolic theory --- are standard. The claim is about the synthesis: that starting from kernel geometry and applying these tools in sequence produces forcing theorems for structures that physics normally introduces as definitions.

*This is not yet a theory of nature.* A research program that constrains operator classes is interesting mathematics and potentially interesting physics, but it does not predict new phenomena, explain existing measurements, or improve computational methods. The scientific value, if any, lies downstream: if kernel constraints eventually narrow the space of admissible theories enough to make contact with observation.

*The gauge sector is partially resolved.* The kernel equivariance result [Atik2026f] establishes a kinematical forcing theorem: connection transformation structure and curvature are forced by local equivariance of a bundle-valued convolution operator (39 Z3-checked claims). However, the gauge group and gauge dynamics remain open. The derivation admits all of $"Aut"(V)$ and does not produce an action or field equation. The remaining open problems are: (i) what, if anything, constrains $"Aut"(V)$ to a specific subgroup; (ii) whether a gauge action can be forced from kernel structure; and (iii) whether the projection-fiber mechanism and the kernel-equivariance mechanism converge to the same gauge concept.






