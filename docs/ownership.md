# Phase 07 · Expressions and ownership

[Technical notes / Notas técnicas](README.md) · [JAH Engine](../README.md)

These are condensed English editions of the historical records. Each link opens the corresponding Spanish original. Version numbers and scope refer to the revision described.

<a id="note-20"></a>

## 0.38.0 · String updates

A complete numeric string takes the numeric path before the engine considers alphabetic carry. The revision adds increment and decrement for supported numeric strings, increment for null and ASCII alphanumeric increment without diagnostics. The existing statement instructions and fast numeric path remain in place. Cases that require unsupported diagnostics stay outside this subset.

[Español · Fase 07 — Actualizaciones de cadenas 0.38.0](../engine/docs/FASE07_ACTUALIZACIONES_CADENAS_0.38.0.md) · [Index](README.md)

<a id="note-50"></a>

## 0.39.0 · Update expressions

Simple variables support prefix and postfix increment and decrement inside expressions. Prefix captures the updated value. Postfix preserves the prior value and then updates the variable. The compiler must materialize the expression result independently so later effects cannot alter it. The arithmetic core and existing statement dispatch remain unchanged.

[Español · Fase 07: expresiones de actualización, 0.39.0 (candidata)](../engine/docs/FASE07_EXPRESIONES_ACTUALIZACION_0.39.0.md) · [Index](README.md)

<a id="note-21"></a>

## 0.40.0 · Updates to compound targets

Prefix and postfix increment and decrement extend to existing array entries, nested paths and simple statically named stdClass properties. The target path must preserve evaluation order, and the expression must yield the appropriate old or new value. This revision builds on the VM and storage operations already available in 0.39.0.

[Español · Fase 07 — Actualizaciones compuestas 0.40.0](../engine/docs/FASE07_ACTUALIZACIONES_COMPUESTAS_0.40.0.md) · [Index](README.md)

<a id="note-79"></a>

## 0.41.0 · Ordered array union

Array addition and addition assignment on simple variables preserve the left operand's keys, even where the associated value is null. Keys present only on the right are appended in their original order without renumbering integer keys. Existing reference bindings remain relevant to assignment. The implementation keeps the Value representation unchanged and checks identity separately from entry order.

[Español · Fase 07 — Unión ordenada de arreglos (0.41.0)](../engine/docs/FASE07_UNION_ARREGLOS_0.41.0.md) · [Index](README.md)

<a id="note-31"></a>

## 0.42.0 · Loose array comparisons

Equality, inequality, ordering and spaceship comparisons handle scalar and nested entries. The implementation compares lengths, then looks up normalized keys in left-operand order. Shared table identity avoids a content walk, even when an entry contains NaN. Distinct tables compare by content. Strict and loose comparisons share budgets of 4,194,304 logical units per operation and 67,108,864 per execution, including calls.

[Español · Fase 07 — Comparación no estricta de arreglos 0.42.0](../engine/docs/FASE07_COMPARACION_ARREGLOS_0.42.0.md) · [Index](README.md)

<a id="note-35"></a>

## 0.43.0 · Structural stdClass comparisons

The general VM gives loose comparison operations read-only access to the object heap. A live matching object ID establishes identity. For distinct objects the supported structural comparison examines their properties. The standalone binary API lacks heap access and retains its previous restrictions. The revision keeps object identity separate from the values stored in a property table.

[Español · Fase 07: comparación estructural stdClass (0.43.0 candidata)](../engine/docs/FASE07_COMPARACION_OBJETOS_0.43.0.md) · [Index](README.md)

<a id="note-39"></a>

## 0.44.0 · Explicit casts and scalar concatenation

The lexer accepts case-insensitive cast spellings for integer, floating-point, boolean and string values, including their aliases and permitted whitespace. Conversion and concatenation use the existing scalar representation and logical work limits. Revision R1 documents a compiler correction and keeps its validation output separate from the earlier failed run.

[Español · Fase 07 — 0.44.0: conversiones explícitas y concatenación escalar](../engine/docs/FASE07_CONVERSIONES_EXPLICITAS_0.44.0.md) · [Index](README.md)

<a id="note-40"></a>

## 0.45.0 · Explicit numeric conversion

Casting a byte string to an integer or float reads its ASCII decimal prefix, skipping leading ASCII whitespace. A sign, decimal point and complete exponent may contribute to the result. A suffix outside that prefix does not become part of the number. The conversion path is distinct from contexts that require the entire string to be numeric.

[Español · Fase 07 — 0.45.0: conversiones numéricas explícitas](../engine/docs/FASE07_CONVERSIONES_NUMERICAS_0.45.0.md) · [Index](README.md)

<a id="note-52"></a>

## 0.46.0 · Formatting floats

A common converter in `execution/float_text.rs` serves string casts, scalar concatenation and echo in both VM paths. This keeps printed and converted values consistent. The reference configuration is PHP 8.4.27 NTS on x86-64 with precision 14, the C locale and no php.ini. The earlier resource and regression thresholds still apply.

[Español · Fase 07 — 0.46.0: formato textual de flotantes](../engine/docs/FASE07_FORMATO_FLOTANTES_0.46.0.md) · [Index](README.md)

<a id="note-34"></a>

## 0.47.0 · Comparing floats and strings

Mixed float and string comparisons use the PHP 8.4.27 reference settings on x86-64 with precision 14 and the C locale. NaN is unordered. Equality is false, inequality is true, all ordering predicates are false and the spaceship operator yields positive one in either direction. The original note records the conversion and resource limits used to check this behavior.

[Español · Fase 07 — 0.47.0: comparación entre flotantes y cadenas](../engine/docs/FASE07_COMPARACION_FLOTANTES_CADENAS_0.47.0.md) · [Index](README.md)

<a id="note-69"></a>

## 0.48.0 · Shared comparison budget

Scalar comparisons that may scan strings share the general VM's existing array and object comparison counter. It is initialized once per execution and survives calls. The executor checks and charges work before performing the operation. Exact reuse of information from an earlier step must preserve the same comparison behavior and resource accounting.

[Español · Fase 07 — Presupuesto unificado de comparaciones 0.48.0](../engine/docs/FASE07_PRESUPUESTO_COMPARACIONES_0.48.0.md) · [Index](README.md)

<a id="note-70"></a>

## 0.49.0 · Work for implicit string operations

The general VM keeps a separate per-execution counter across all frames. It checks the budget before performing an operation or materializing its result. String operand lengths contribute to the logical cost in addition to a fixed charge. This counter bounds a category of work. It does not measure CPU time or impose a process-wide memory ceiling.

[Español · Fase 07 — Trabajo de operaciones implícitas con cadenas (0.49.0)](../engine/docs/FASE07_PRESUPUESTO_OPERACIONES_CADENAS_0.49.0.md) · [Index](README.md)

<a id="note-59"></a>

## 0.50.0 · Reading string bytes

ArrayGet still handles arrays through their table representation. For byte strings it recognizes signed integer indexes and complete integer decimal strings using the numeric string classifier. The result refers to one byte, even in multibyte text. Offset validation and work accounting are separate from array-key normalization. This is a read operation.

[Español · Fase 07 — lectura de bytes en cadenas, 0.50.0 candidata](../engine/docs/FASE07_LECTURA_BYTES_CADENAS_0.50.0.md) · [Index](README.md)

<a id="note-44"></a>

## 0.51.0 · Assignment to a dimension

DimensionAssign models statement-level assignment to an explicit final index, with a variable or a simple statically named property at the root. Parent array indexes are normalized along the path. The last index remains a Value until the executor knows the destination container type. This preserves the distinction between array-key conversion and string offset handling.

[Español · F07 — Contexto de asignación simple por dimensión — candidata 0.51.0](../engine/docs/FASE07_DIMENSION_ASSIGN_0.51.0.md) · [Index](README.md)

<a id="note-75"></a>

## 0.52.0 · Existing exclusive paths

The existing reconstruction path could temporarily share a child even when every table and block was exclusive. This optimization first checks physical exclusivity along an existing path. Where that condition holds, the executor can update the destination without rebuilding the full path. Any unproven case keeps the ordinary path. The grammar and accepted PHP operations are unchanged.

[Español · F07 — Rutas exclusivas existentes, 0.52.0](../engine/docs/FASE07_RUTAS_EXCLUSIVAS_0.52.0.md) · [Index](README.md)

<a id="note-27"></a>

## 0.53.0 · Assignment expressions and compound operators

The Pratt parser recognizes right-associative assignment using token lookahead without executing index expressions. Supported targets include variables, statically named stdClass properties and indexed paths. The result register is independent of the destination. Simple assignment returns the right operand by value while retaining object identity. Compound assignments use existing binary and storage operations. String offset writes remain excluded.

[Español · 0.53.0 — Asignaciones como expresiones y operadores compuestos](../engine/docs/FASE07_ASIGNACIONES_EXPRESIONES_0.53.0.md) · [Index](README.md)

<a id="note-38"></a>

## 0.54.0 · Precedence and control flow

The shared precedence table places the case-insensitive word operators and, xor and or below assignment. Conjunction and disjunction short-circuit. XOR evaluates both sides. The compiler accepts valid right-associative assignments and short ternary chains while rejecting ambiguous full ternaries. A braced switch checks cases in order using loose comparison, selects default only after exhausting the cases and preserves fallthrough.

[Español · 0.54.0 — Precedencia y flujo de control](../engine/docs/FASE07_CONTROL_FLUJO_0.54.0.md) · [Index](README.md)

<a id="note-78"></a>

## 0.55.0 · Reference topology

The lifecycle module inventories reachable references from registered roots and borrowed root locations. It distinguishes occurrences by the kind of location and tracks the relationship between logical owners and shared table storage. This research step provides information needed for later semantic copy-on-write decisions. It adds no PHP syntax and leaves activation in the VM to later ownership work.

[Español · Fase 07 — 0.55.0: topología de referencias y preparación de COW semántico](../engine/docs/FASE07_TOPOLOGIA_REFERENCIAS_0.55.0.md) · [Index](README.md)

<a id="note-46"></a>

## 0.56.0 · Direct binding lifetimes

A reference cell stores its payload and separate counters for registered roots, properties of retained objects and VM registers. The identifiers themselves are non-owning. Updating a location must account for the old and new binding, including when a frame or property disappears. This accounting establishes a basis for ownership decisions. Array entries require a separate logical table model.

[Español · Fase 07 — 0.56.0: ciclo de vida de enlaces directos](../engine/docs/FASE07_ENLACES_DIRECTOS_0.56.0.md) · [Index](README.md)

<a id="note-47"></a>

## 0.57.0 · Logical table bindings

A reference identifier in Value stays non-owning. A reference cell can create a private anchor on demand to track table bindings. Explicit element binding validates that the identity is live before creating or replacing the binding. Copying and releasing tables must preserve the distinction between shared storage and separate logical entries. The original validation plan separates ownership tests from performance observations.

[Español · Fase 07 — 0.57.0: propiedad de enlaces de tablas lógicas](../engine/docs/FASE07_ENLACES_TABLAS_0.57.0.md) · [Index](README.md)

<a id="note-76"></a>

## 0.58.0 · Local temporary ownership

The compiler analyzes the main body and each function after resolving jump targets and inserting implicit returns. It identifies basic blocks, named variables, definitions and uses. Only eligible results of array construction, concatenation and string casts with a single definition are candidates for lifetime changes. Local evidence alone cannot establish complete ownership for semantic copy-on-write decisions.

[Español · F07 — 0.58.0: propiedad local de temporales](../engine/docs/FASE07_TEMPORALES_0.58.0.md) · [Index](README.md)

<a id="note-77"></a>

## 0.59.0 · Liveness across basic blocks

A second analysis follows the local pass for the main body and each function. It reuses the operand inventory and examines known array or string temporaries whose uses cross basic-block boundaries. Named variables and parameters stay outside this optimization. A move or release must be safe across all reachable paths, including branches and loops.

[Español · F07 — 0.59.0: vivacidad entre bloques y propiedad de temporales](../engine/docs/FASE07_TEMPORALES_CFG_0.59.0.md) · [Index](README.md)

<a id="note-41"></a>

## 0.60.0 · Copy-on-write with registered owners

The heap combines registered direct bindings and logical table tokens when deciding which reference wrappers survive a copy. All decisions precede token duplication because another token would change the observed owner count. The prepared copy then replaces only entries whose wrapper must be removed. This operation is safe only where the implementation can account for every relevant owner. Other storage locations require separate analysis.

[Español · F07 — 0.60.0: separación COW del dominio de propietarios registrados](../engine/docs/FASE07_COW_REGISTRADO_0.60.0.md) · [Index](README.md)

<a id="note-72"></a>

## 0.61.0 · Element references from PHP source

The compiler emits ElementAlias when a variable takes a reference to an array element. A linear register analysis verifies that arrays are flat and that elements and reference payloads are scalar. Named tables can be copied within the defined domain. Moves of temporary arrays require independent lifetime evidence. More general mutation paths require complete ownership tracking before activation.

[Español · F07 — Referencias de elementos en fuente PHP, 0.61.0](../engine/docs/FASE07_REFERENCIAS_ELEMENTOS_0.61.0.md) · [Index](README.md)

<a id="note-71"></a>

## 0.62.0 · Element references in control flow

A conservative control-flow analysis replaces the linear-only restriction. It merges possible register states for undefined values, scalars, flat arrays and scalar references, revisiting back edges until stable. ElementBind handles the reverse assignment from a variable into a keyed element. It evaluates the key, establishes the source cell, separates a shared array when required and replaces the destination binding.

[Español · F07 — Referencias de elementos en flujo de control, 0.62.0](../engine/docs/FASE07_REFERENCIAS_CFG_0.62.0.md) · [Index](README.md)

<a id="note-42"></a>

## 0.63.0 · Reusing call frame storage

The general executor keeps at most one empty PackedValues buffer per execution. Slot preparation reserves capacity and initializes undefined values. Call checks depth and active slot totals first. Return obtains the result and releases the frame's contents before offering its empty storage for reuse. Active frames remain private. Here DataCore refers to the engine's internal lifetime and storage principles.

[Español · F07 0.63.0 — DataCore interno: reutilización de almacenamiento de frames](../engine/docs/FASE07_DATACORE_FRAMES_0.63.0.md) · [Index](README.md)

<a id="note-73"></a>

## 0.64.0 · Element references across frames

Modules containing ElementAlias or ElementBind can call statically resolved functions with scalar parameters and scalar returns. Flat arrays stay in the main body in this revision. Argument preparation and transfer must preserve reference identity and release temporary bindings at the correct time. Frame storage reuse builds on the guarantees introduced in 0.63.0.

[Español · Fase 07 — Referencias a elementos entre frames, 0.64.0](../engine/docs/FASE07_REFERENCIAS_FRAMES_0.64.0.md) · [Index](README.md)

<a id="note-26"></a>

## 0.65.0 · Flat arrays across call frames

The element-reference domain admits flat arrays of scalars and scalar references as locals and by-value function parameters. Each parameter position has one consistent shape, including recursive calls. The caller keeps its owners, and the callee receives the prepared value. Copies separate on write. Active references keep their identity. A lone binding can become a value on separation. Live frames are GC roots. Storage is reused after locals and table bindings are released. This domain still requires scalar returns and excludes whole-array references and nested structures.

[Español · Fase 07 — Arreglos planos entre frames, 0.65.0](../engine/docs/FASE07_ARREGLOS_FRAMES_0.65.0.md) · [Index](README.md)
