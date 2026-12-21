# Phase 07 · Execution and values

[Technical notes / Notas técnicas](README.md) · [JAH Engine](../README.md)

These are condensed English editions of the historical records. Each link opens the corresponding Spanish original. Version numbers and scope refer to the revision described.

<a id="note-45"></a>

## 0.7.0 · First instruction executor

This step connects the existing value and temporary-storage types to a bounded instruction executor. It provides an execution probe and contract tests alongside the executor. The build uses Fat LTO, one code generation unit and overflow checks. Parsing source, broadening operator support and connecting live roots to real execution were separate follow-up tasks.

[Español · F07 — Primer ejecutor de instrucciones 0.7.0](../engine/docs/FASE07_EJECUCION.md) · [Index](README.md)

<a id="note-53"></a>

## 0.8.0 · Executing source

A byte lexer, recursive statement parser and Pratt expression parser emit instructions directly for the scalar VM. This first end-to-end implementation avoids a separate global syntax tree. Official PHP is used for reference comparisons. The Rust executable handles source and execution itself. The original note describes the supported subset, bounded inputs and validation on the target machine.

[Español · F07 — ejecución desde fuente 0.8.0 (candidata)](../engine/docs/FASE07_FUENTE.md) · [Index](README.md)

<a id="note-25"></a>

## 0.9.0 · Flat arrays in source code

The frontend uses the existing PhpArray and ArrayKey representation through ArrayNew, ArrayGet, ArraySet and ArrayCount. The initial subset includes square-bracket literals, explicit keys, append, one-dimensional reads and writes, count, truth testing, copy-on-write assignments and flat returns. Return inspection emits per-entry diagnostics separately from ordinary echo output and is intended for controlled tests.

[Español · 0.9.0 — Arreglos planos en código fuente](../engine/docs/FASE07_ARREGLOS.md) · [Index](README.md)

<a id="note-58"></a>

## 0.10.0 · Native iteration

Foreach supports flat arrays by value with either a value variable or a key and value pair. Iteration follows array order and uses the engine's existing array layouts and lifetime mechanisms. The original contract limits the supported iteration domain and distinguishes positive examples from deliberate rejections. By-reference iteration requires additional alias handling.

[Español · Fase 07 — Iteración nativa 0.10.0 (candidata)](../engine/docs/FASE07_ITERACION.md) · [Index](README.md)

<a id="note-54"></a>

## 0.11.0 · User-defined functions

The compiler accepts unconditional top-level declarations and calls using nonreserved ASCII names that do not collide with PHP built-ins. Local function names resolve without regard to case. Signatures and call frames define how arguments and return values move between caller and callee. Existing storage and lifetime rules remain in force.

[Español · Fase 07: funciones nativas (0.11.0)](../engine/docs/FASE07_FUNCIONES.md) · [Index](README.md)

<a id="note-37"></a>

## 0.12.0 · Boolean control and for loops

The lexer and compiler add logical negation, short-circuit conjunction and disjunction, strict inequality, relational operators and for loops. Truth uses the existing conversion, including array truthiness. The left operand is evaluated once, and jumps avoid evaluating the right operand when the result is determined. Existing execution limits still apply.

[Español · Fase 07 — control lógico y for (0.12.0)](../engine/docs/FASE07_CONTROL.md) · [Index](README.md)

<a id="note-57"></a>

## 0.13.0 · Identity and aliases from PHP

Each execution owns a heap. Registers refer to objects and reference cells using the existing identifiers. BindAlias links variables through a heap cell, avoiding Rust references to registers that may move. Copy and by-value arguments read the payload. Assigning through an alias updates the shared cell. The initial scope is narrower than full PHP reference semantics.

[Español · Fase 07 — identidad y alias desde PHP, 0.13.0 (candidata)](../engine/docs/FASE07_IDENTIDAD_FUENTE.md) · [Index](README.md)

<a id="note-55"></a>

## 0.14.0 · Collection under allocation pressure

The VM invokes the identity collector before allocating another object or reference cell when the live-node threshold is reached. It enumerates raw registers in the current frame and suspended callers. Aliases must remain visible as cells during root discovery. Dereferencing them prematurely could lose the edge that keeps a reference alive.

[Español · Fase 07 — recuperación por presión de asignación, 0.14.0 candidata](../engine/docs/FASE07_GC_EJECUCION.md) · [Index](README.md)

<a id="note-66"></a>

## 0.15.0 · Reference parameters

The initial signature pass records up to 32 by-reference positions in a mask. The full parser checks declarations, arity, names and scope. A by-reference argument must be a simple variable. BindAlias links it to an internal temporary at the argument's evaluation point. The R1 revalidation kept the Rust code unchanged and reran the earlier comparison procedure.

[Español · Fase 07 — parámetros por referencia, 0.15.0 (candidata)](../engine/docs/FASE07_PARAMETROS_REFERENCIA.md) · [Index](README.md)

<a id="note-36"></a>

## 0.16.0 · Compound structures

The supported domain expands to nested arrays, objects stored in arrays, array-valued properties and references to array variables, including by-reference parameters. Reads can chain indexes and properties. Writes through indexed paths impose existence requirements on intermediate values. Copy-on-write arrays, object identity and reference cells retain their separate semantics.

[Español · Fase 07 — Estructuras compuestas, candidata 0.16.0](../engine/docs/FASE07_COMPUESTOS.md) · [Index](README.md)

<a id="note-48"></a>

## 0.16.1 · Exclusive write performance

The optimization targets an integer replacing another integer at an existing position in exclusively owned packed storage. Shared or structural writes retain the general path. The earlier regression appeared at 4,096, 65,536 and 262,144 entries. The test plan compares equivalent operations at those sizes while retaining the earlier result for diagnosis.

[Español · 0.16.1 — recuperación de rendimiento de escritura exclusiva](../engine/docs/FASE07_ESCRITURA_EXCLUSIVA.md) · [Index](README.md)

<a id="note-23"></a>

## 0.17.0 · stdClass property aliases

A reference can connect a variable and a property in either direction, connect two properties, or supply a property to a reference parameter. Taking a reference to a missing property initializes it to null. The receiver must be a live object and the property name must be statically known. Unsetting a property removes its binding. Typed properties, magic methods and compound paths were deferred.

[Español · F07 — Alias de propiedades stdClass (0.17.0)](../engine/docs/FASE07_ALIAS_PROPIEDADES.md) · [Index](README.md)

<a id="note-74"></a>

## 0.18.0 · Nested writes and removal

Writes support variable roots and simple stdClass properties with nested indexes or a final append. An undefined or null root, missing property or absent or null ancestor may require creating an array. New arrays follow the selected storage mode. Unsetting a nested entry must preserve the semantics of existing parent values and other owners.

[Español · F07 — Rutas de escritura y eliminación (0.18.0)](../engine/docs/FASE07_RUTAS_ARREGLOS.md) · [Index](README.md)

<a id="note-43"></a>

## 0.19.1 · Numeric dispatch

A specialized path handles validated single-frame modules without identity operations, arrays, strings or concatenation. Other modules retain general execution. The earlier 0.19.0 attempt failed the performance and repeatability requirements, so this candidate starts from 0.18.0. It retains the same thresholds and checks behavior before attributing differences to generated code.

[Español · Fase 07 — Despacho numérico 0.19.1](../engine/docs/FASE07_DESPACHO_NUMERICO.md) · [Index](README.md)

<a id="note-22"></a>

## 0.20.0 · Variable updates and control flow

Simple variables and aliases accept numeric compound assignment and binary string concatenation. Prefix and postfix updates on numbers are supported as statements and in the initialization or update part of a for loop. Their result is discarded. The frontend also adds elseif, else if and do-while blocks. In a do-while loop, continue reaches the condition and break skips it.

[Español · Fase 07 — Actualizaciones de variables y control (0.20.0)](../engine/docs/FASE07_ACTUALIZACIONES_CONTROL.md) · [Index](README.md)

<a id="note-51"></a>

## 0.21.0 · Ternaries and optional parameters

Full and abbreviated ternaries use conditional jumps and yield values. They bind below logical OR, and only the selected expression runs. This first implementation rejects unparenthesized chains conservatively. Function signatures can supply supported defaults when optional arguments are omitted. The R1 measurement procedure uses batches, so its medians require a separate baseline from earlier individual processes.

[Español · Fase 07 — Expresiones ternarias y parámetros opcionales (0.21.0)](../engine/docs/FASE07_EXPRESIONES_DEFAULTS.md) · [Index](README.md)

<a id="note-24"></a>

## 0.22.0 · Named arguments

Signatures retain parameter names, arity and reference positions. Argument expressions evaluate in written order, then Call receives their registers in declaration order. Omitted arguments use the signature's scalar defaults. Parameter names are case sensitive. The compiler performs the mapping while the existing numeric and general executors retain their calling conventions.

[Español · Fase 07 — Argumentos nombrados (0.22.0)](../engine/docs/FASE07_ARGUMENTOS_NOMBRADOS.md) · [Index](README.md)

<a id="note-80"></a>

## 0.23.0 · By-value variadic arguments

A variadic parameter must come last and cannot have a default or a reference modifier in this revision. The compiler creates an array at each variadic call and inserts surplus arguments in source order. Extra positional arguments receive consecutive integer keys. Unmatched named arguments retain their literal keys, including a key equal to the variadic parameter name. Duplicate names are rejected.

[Español · Fase 07 — Argumentos variádicos por valor (0.23.0)](../engine/docs/FASE07_VARIADICOS.md) · [Index](README.md)

<a id="note-63"></a>

## 0.24.0 · Multilevel loop control

Break and continue accept a positive decimal integer literal up to the current loop depth, optionally inside one pair of parentheses. Zero, negative, dynamic, noninteger and out-of-context levels are rejected. Each loop type keeps its own continue target. Crossing nested scopes must also handle the state owned by any abandoned iteration.

[Español · Fase 07 — Control multinivel y condiciones de for (0.24.0)](../engine/docs/FASE07_NIVELES_BUCLES.md) · [Index](README.md)

<a id="note-62"></a>

## 0.25.0 · Strict match expressions

Match arms accept multiple conditions, nesting and trailing commas. A default may appear anywhere or be absent. Conditions run in order, and the first strict equality selects exactly one result expression. A match expression can also stand alone as a statement. Unselected result expressions must not execute.

[Español · Fase 07 — Match estricto (0.25.0)](../engine/docs/FASE07_MATCH.md) · [Index](README.md)

<a id="note-56"></a>

## 0.26.0 · Strict array identity

Strict equality, strict inequality and match compare ordered array entries, binary keys, exact value types, nested arrays and object identity. Contiguous and segmented layouts can compare equal. The next automatic index does not participate. Identical storage provides a fast path. Revision R1 records the correction of a historical test expectation while preserving the failed candidate's evidence.

[Español · Fase 07 — 0.26.0: comparación estricta de arreglos](../engine/docs/FASE07_IDENTIDAD_ARREGLOS.md) · [Index](README.md)

<a id="note-68"></a>

## 0.27.0 · Presence and null coalescing

The compiler supports short-circuit isset lists, empty on expressions and silent reads, and right-associative null coalescing. Coalescing binds below logical OR and above the ternary operator. Only the chain producing the final accessed value receives silent reads. Calculations used to determine indexes retain their ordinary evaluation rules.

[Español · Fase 07 — presencia y coalescencia (0.27.0, candidata)](../engine/docs/FASE07_PRESENCIA.md) · [Index](README.md)

<a id="note-28"></a>

## 0.28.0 · Null coalescing assignment

The compiler lowers `??=` into a silent read, a presence test and jumps. The right operand and write execute only if the current value is absent or null. The target can be a variable, an explicit indexed path, a simple named property or an array belonging to such a property. Variables may also use this form in supported for-loop assignment lists.

[Español · Fase 07 — asignación por coalescencia (0.28.0 candidata)](../engine/docs/FASE07_COALESCE_ASSIGN.md) · [Index](README.md)

<a id="note-61"></a>

## 0.29.0 · Numeric literals

Expressions and default parameters share literal conversion. The lexer accepts hexadecimal, binary, explicit and traditional octal notation, digit separators, signed exponents and decimal fractions with digits on only one side of the point. It recognizes radix prefixes before considering exponent syntax and validates separators within digit groups. Invalid combinations must preserve their source positions.

[Español · Fase 07 — Literales numéricos (0.29.0)](../engine/docs/FASE07_LITERALES_NUMERICOS.md) · [Index](README.md)

<a id="note-60"></a>

## 0.30.0 · Static string literals

A shared compiler module scans borrowed literal tokens and decodes static strings for expressions and defaults. Single and double quotes have distinct escape rules. The scanner is bounded by the source limit and reserves at most the input length for decoding. Active or potentially active interpolation, including ambiguous braced forms, was deliberately rejected in this revision.

[Español · Fase 07 — Literales estáticos de cadenas (0.30.0 candidata)](../engine/docs/FASE07_LITERALES_CADENAS_0.30.0.md) · [Index](README.md)

<a id="note-65"></a>

## 0.31.0 · Unary numeric and bitwise operators

Unary signs accept integers and floats from literals, variables, calls, parenthesized expressions, properties and elements. The result retains the appropriate numeric type and signed zero. Negating the smallest signed 64-bit integer promotes it to a float. The historical contract also covers integer bitwise operations and their precedence. String bitwise operations arrived separately.

[Español · Fase 07 — Operadores numéricos unarios y de bits (0.31.0)](../engine/docs/FASE07_OPERADORES_ENTEROS_0.31.0.md) · [Index](README.md)

<a id="note-64"></a>

## 0.32.0 · Bitwise string operators

Binary strings support complement, AND, OR and XOR, including the supported compound variable assignments. AND and XOR stop at the shorter length. OR retains the longer operand's tail. Complement preserves length. Embedded zero bytes and non-UTF-8 results are valid. The byte-oriented path stays distinct from numeric conversion.

[Español · Fase 07 — Operadores binarios de cadenas 0.32.0](../engine/docs/FASE07_OPERADORES_CADENAS_0.32.0.md) · [Index](README.md)

<a id="note-67"></a>

## 0.33.0 · Exponentiation

Power associates to the right and binds more tightly than unary sign and complement. Power assignment reuses the compound assignment path for simple variables and supported loop updates. The numeric and general VMs share the operation, including checked integer multiplication. The old test that rejected power was replaced by a positive contract.

[Español · Fase 07 — Potencia numérica 0.33.0](../engine/docs/FASE07_POTENCIA_0.33.0.md) · [Index](README.md)

<a id="note-33"></a>

## 0.34.0 · Scalar comparison

Loose equality, both inequality spellings and the spaceship operator occupy the nonassociative equality level. Relational operators bind more tightly. The initial domain consists of integers, floats, booleans and null. When a boolean or null participates, the comparison uses truth conversion. Arrays, objects and the wider string comparison rules were left to later revisions.

[Español · F07 — Comparación escalar 0.34.0](../engine/docs/FASE07_COMPARACION_ESCALAR_0.34.0.md) · [Index](README.md)

<a id="note-49"></a>

## 0.34.0 R1 · Exclusive write measurement

The original candidate passed 506 differential checks and 22 rejection cases twice. Its performance evidence required a separate review. Revision R1 keeps production sources, contracts and Cargo version unchanged and revises only the measurement procedure and installer. The fixed-batch protocol separates timing variability from changes in PHP semantics.

[Español · 0.34.0 R1 — Revisión del instrumento de escritura exclusiva](../engine/docs/FASE07_ESTABILIDAD_EXCLUSIVA_0.34.0_R1.md) · [Index](README.md)

<a id="note-32"></a>

## 0.35.0 · String comparison

The comparison path checks byte equality first. When both strings are numeric, their numeric forms determine the result within the supported range. Other strings use binary ordering. Mixed number and string comparisons must preserve the direction of the operands. The historical test plan compares outputs and diagnostics against PHP and keeps performance measurements separate from functional validation.

[Español · F07 — Comparación de cadenas 0.35.0](../engine/docs/FASE07_COMPARACION_CADENAS_0.35.0.md) · [Index](README.md)

<a id="note-29"></a>

## 0.36.0 · Scalar arithmetic coercion

Binary addition, subtraction, multiplication, division and power, unary signs and supported compound assignments share the arithmetic conversion logic. Integers and floats retain their numeric behavior. Booleans become zero or one, null becomes zero and complete ASCII decimal strings are classified as numbers. The original note specifies exclusions and the PHP comparison cases used to check coercion.

[Español · Fase 07 — Coerción aritmética escalar, 0.36.0](../engine/docs/FASE07_COERCION_ARITMETICA_0.36.0.md) · [Index](README.md)

<a id="note-30"></a>

## 0.37.0 · Integer contexts

Remainder, bitwise operations and shifts gain integer conversion, as does complement on a float. When both operands are strings, AND, OR and XOR retain binary string semantics. Complementing a string operates byte by byte. Complementing a boolean or null is rejected. Other arithmetic contexts reuse the previous conversion rules.

[Español · Fase 07 — Contexto entero 0.37.0](../engine/docs/FASE07_COERCION_ENTERA_0.37.0.md) · [Index](README.md)
