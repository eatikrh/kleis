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
      #text(size: 10pt)[Two recent results in the projected-ontology program are placed in a common methodological frame. For a real scalar field, the causal kernel extraction forces formal self-adjointness of the physical operator and therefore the existence of a stationary-action principle. For a spinor field, the same kernel architecture forces the principal symbol into the Clifford algebra class. Neither result derives specific equations of motion. Both constrain the mathematical form that dynamics must take: the scalar operator must support a variational formulation, and the fermionic operator must carry Clifford multiplication. This note describes the emerging pattern, explains why spinors were the natural second test after scalars, and identifies the gauge/vector sector as the next open question.]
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
  [Gauge/vector], [Must the operator carry internal symmetry structure?], [Open],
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

The gauge/vector sector asks: what must be true of a vector-sector operator extracted from the same causal kernel geometry? Several outcomes are possible:

+ *Gauge redundancy is forced:* the kernel extraction produces an operator with a nontrivial kernel (null space), requiring a quotient or gauge-fixing procedure.
+ *Transversality is forced:* the admissible operator class is restricted to operators satisfying a divergence-free or transversality condition.
+ *Connection structure is forced:* the fiber-bundle structure of a gauge theory emerges from the kernel's transformation properties.
+ *Nothing interesting is forced:* the kernel merely accommodates gauge structure without constraining it. This would be informative: it would mean the gauge sector has more freedom than the scalar and fermionic sectors.

We should not decide the answer in advance. The methodology is the same as before: extract the operator from the kernel, ask what structure compatibility forces, and let the mathematics determine whether dynamics is constrained.

If the kernel does force something resembling gauge redundancy without gauge redundancy being inserted as an axiom, the pattern becomes considerably harder to dismiss. Physics ordinarily presents several structures as distinct ingredients:
$ "Lorentzian geometry", quad "action principles", quad "Clifford algebra", quad "gauge structure", quad dots.c $

The emerging question is whether some of these are not independent ingredients at all --- whether they are consequences of requiring different physical sectors to arise coherently from one causal kernel geometry. Two of the four are now accounted for. The gauge sector is the next test.

= Scope and Limitations

Several things should be stated plainly.

*This is not a derivation of dynamics.* Neither result determines specific equations of motion. The scalar result does not derive the Klein--Gordon mass or any interaction potential. The fermionic result does not derive the electron mass, electromagnetic coupling, or any particular Dirac equation. Both results constrain the _form_ that dynamics must take, not its content.

*This is not a claim of novelty for the ingredients.* The mathematical tools --- Clebsch--Gordan decomposition, Schur's lemma, Cayley--Hamilton, Helmholtz conditions, Green-hyperbolic theory --- are standard. The claim is about the synthesis: that starting from kernel geometry and applying these tools in sequence produces forcing theorems for structures that physics normally introduces as definitions.

*This is not yet a theory of nature.* A research program that constrains operator classes is interesting mathematics and potentially interesting physics, but it does not predict new phenomena, explain existing measurements, or improve computational methods. The scientific value, if any, lies downstream: if kernel constraints eventually narrow the space of admissible theories enough to make contact with observation.

*The gauge sector may fail.* It is entirely possible that the kernel architecture places no interesting constraints on vector/gauge-sector operators. That outcome would be scientifically informative --- it would identify a boundary of the program's explanatory reach --- but it would also mean the pattern observed in the scalar and fermionic sectors does not extend to the full Standard Model.






