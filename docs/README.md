# JAH Engine · Technical notes / Notas técnicas

[README](../README.md) · [Rules / Reglas](../REGLAS_DE_TRABAJO_PHP_RUST.md) · [R87 benchmarks / Rendimiento de R87](../benchmark/INFORME.md)

**English.** Choose a language for each of the 81 historical notes. The English technical digests cover the design and scope of each revision. The original records preserve detailed validation logs, thresholds and historical limitations. R30 was written in English. For current results see the [R114 report](r114-performance.md#english).

**Español.** Elige un idioma para cada una de las 81 notas históricas. Las síntesis técnicas en inglés recogen el diseño y alcance de cada revisión. Los originales conservan los detalles de validación, umbrales y límites de cada etapa. R30 se escribió en inglés y se incluye su traducción al español. Para consultar los resultados actuales, abre el [informe de R114](r114-performance.md#español).

[Public R105 verification / Verificación pública de R105](r105-public-verification.md)

[R106 compatibility / Compatibilidad](r106-php-compatibility.md) · [R107 timings / Tiempos](r107-optimization.md) · [R108 dispatch / Despacho](r108-performance.md) · [R109 dispatch / Despacho](r109-performance.md)

[R110 closures / Cierres](r110-performance.md) · [R111 includes / Inclusiones](r111-performance.md) · [R112 mixed arrays / Arrays mixtos](r112-performance.md) · [R113 dense reads / Lecturas densas](r113-performance.md) · [R114 relative includes / Inclusiones relativas](r114-performance.md)

## Compiler and language / Compilador y lenguaje

| English | Español |
|---|---|
| [B36 R24 · Lexical name resolution](compiler.md#note-0) | [B36 R24 · Resolución léxica de nombres](../engine/docs/B36_R24_NAMESPACES.md) |
| [B36 R25 · Grouped imports and lexical names](compiler.md#note-1) | [B36 R25 · Importaciones agrupadas y nombres léxicos](../engine/docs/B36_R25_LEXICAL_IMPORTS.md) |
| [B36 R26 · Destructuring by value](compiler.md#note-2) | [B36 R26 · Desestructuración por valor](../engine/docs/B36_R26_DESTRUCTURING.md) |
| [B36 R27 · Heredoc and nowdoc](compiler.md#note-3) | [B36 R27 · Literales heredoc y nowdoc](../engine/docs/B36_R27_DOCUMENT_LITERALS.md) |
| [B36 R28 · Nullsafe navigation](compiler.md#note-4) | [B36 R28 · Navegación nullsafe](../engine/docs/B36_R28_NULLSAFE.md) |
| [B36 R29 · Alternative control syntax and templates](compiler.md#note-5) | [B36 R29 · Sintaxis alternativa de control y plantillas](../engine/docs/B36_R29_ALTERNATIVE_CONTROL.md) |
| [R30 · Scalar declaration expressions](../engine/docs/B36_R30_CONSTANT_EXPRESSIONS.md) | [R30 · Expresiones escalares en declaraciones](r30-es.md) |
| [R43 · Arrow functions and Closure integration](compiler.md#note-7) | [R43 — Funciones flecha e integración al runtime Closure](../engine/docs/B36_R43_ARROW_CLOSURES.md) |

## Runtime design / Diseño del motor

| English | Español |
|---|---|
| [Phase 04 · Deterministic core](runtime.md#note-12) | [PHP–Rust Engine — Fase 04, núcleo determinista inicial](../engine/docs/FASE04.md) |
| [Phase 05 · Value semantics](runtime.md#note-13) | [Fase 05 — primera integración de estructuras con semántica de valor (0.2.0)](../engine/docs/FASE05.md) |
| [Phase 05 · Identity and explicit roots](runtime.md#note-17) | [Fase 05 — 0.3.0: identidad y raíces explícitas](../engine/docs/FASE05_IDENTIDAD.md) |
| [Phase 05 · Stabilization candidate 0.3.1](runtime.md#note-15) | [Fase 05: estabilización 0.3.1 (candidata)](../engine/docs/FASE05_ESTABILIZACION.md) |
| [Phase 05 · Code generation and stabilization](runtime.md#note-14) | [Fase 05: estabilización por generación de código (0.3.2 candidata)](../engine/docs/FASE05_CODEGEN.md) |
| [Phase 05 · Finalization and weak references](runtime.md#note-16) | [F05 — protocolo de finalización y referencias débiles (0.4.0)](../engine/docs/FASE05_FINALIZACION.md) |
| [Phase 06 · Segmented arrays](runtime.md#note-19) | [Fase 06 — representación segmentada experimental (0.5.0)](../engine/docs/FASE06_SEGMENTOS.md) |
| [Phase 06 · Explicit layout preparation](runtime.md#note-18) | [Fase 06: preparación explícita y temporales homogéneos (0.6.0)](../engine/docs/FASE06_ORGANIZACION.md) |
| [C01-B01 R1 · Array root ownership](runtime.md#note-8) | [C01-B01-R1 — Subbloque A: autoridad de raíz de tabla](../engine/docs/C01_B01_R1_RAIZ_TABLA.md) |
| [C01-B01 R2 · Array roots and return values](runtime.md#note-9) | [C01-B01-R2 - Subbloques A+B (candidato, no publicado)](../engine/docs/C01_B01_R2_RETORNO_TABLA.md) |
| [C01-B01 R4 · Write costs after copy-on-write separation](runtime.md#note-10) | [C01-B01-R4 — Cobro de escritura posterior a colapso COW](../engine/docs/C01_B01_R4_PRESUPUESTO.md) |
| [C01-B05 R1 · User classes and instance methods](runtime.md#note-11) | [C01-B05-R1 — clases de usuario y métodos de instancia acotados](../engine/docs/C01_B05_R1_CLASES_USUARIO.md) |

## Phase 07 · Execution and values / Fase 07 · Ejecución y valores

| English | Español |
|---|---|
| [0.7.0 · First instruction executor](vm.md#note-45) | [F07 — Primer ejecutor de instrucciones 0.7.0](../engine/docs/FASE07_EJECUCION.md) |
| [0.8.0 · Executing source](vm.md#note-53) | [F07 — ejecución desde fuente 0.8.0 (candidata)](../engine/docs/FASE07_FUENTE.md) |
| [0.9.0 · Flat arrays in source code](vm.md#note-25) | [0.9.0 — Arreglos planos en código fuente](../engine/docs/FASE07_ARREGLOS.md) |
| [0.10.0 · Native iteration](vm.md#note-58) | [Fase 07 — Iteración nativa 0.10.0 (candidata)](../engine/docs/FASE07_ITERACION.md) |
| [0.11.0 · User-defined functions](vm.md#note-54) | [Fase 07: funciones nativas (0.11.0)](../engine/docs/FASE07_FUNCIONES.md) |
| [0.12.0 · Boolean control and for loops](vm.md#note-37) | [Fase 07 — control lógico y for (0.12.0)](../engine/docs/FASE07_CONTROL.md) |
| [0.13.0 · Identity and aliases from PHP](vm.md#note-57) | [Fase 07 — identidad y alias desde PHP, 0.13.0 (candidata)](../engine/docs/FASE07_IDENTIDAD_FUENTE.md) |
| [0.14.0 · Collection under allocation pressure](vm.md#note-55) | [Fase 07 — recuperación por presión de asignación, 0.14.0 candidata](../engine/docs/FASE07_GC_EJECUCION.md) |
| [0.15.0 · Reference parameters](vm.md#note-66) | [Fase 07 — parámetros por referencia, 0.15.0 (candidata)](../engine/docs/FASE07_PARAMETROS_REFERENCIA.md) |
| [0.16.0 · Compound structures](vm.md#note-36) | [Fase 07 — Estructuras compuestas, candidata 0.16.0](../engine/docs/FASE07_COMPUESTOS.md) |
| [0.16.1 · Exclusive write performance](vm.md#note-48) | [0.16.1 — recuperación de rendimiento de escritura exclusiva](../engine/docs/FASE07_ESCRITURA_EXCLUSIVA.md) |
| [0.17.0 · stdClass property aliases](vm.md#note-23) | [F07 — Alias de propiedades stdClass (0.17.0)](../engine/docs/FASE07_ALIAS_PROPIEDADES.md) |
| [0.18.0 · Nested writes and removal](vm.md#note-74) | [F07 — Rutas de escritura y eliminación (0.18.0)](../engine/docs/FASE07_RUTAS_ARREGLOS.md) |
| [0.19.1 · Numeric dispatch](vm.md#note-43) | [Fase 07 — Despacho numérico 0.19.1](../engine/docs/FASE07_DESPACHO_NUMERICO.md) |
| [0.20.0 · Variable updates and control flow](vm.md#note-22) | [Fase 07 — Actualizaciones de variables y control (0.20.0)](../engine/docs/FASE07_ACTUALIZACIONES_CONTROL.md) |
| [0.21.0 · Ternaries and optional parameters](vm.md#note-51) | [Fase 07 — Expresiones ternarias y parámetros opcionales (0.21.0)](../engine/docs/FASE07_EXPRESIONES_DEFAULTS.md) |
| [0.22.0 · Named arguments](vm.md#note-24) | [Fase 07 — Argumentos nombrados (0.22.0)](../engine/docs/FASE07_ARGUMENTOS_NOMBRADOS.md) |
| [0.23.0 · By-value variadic arguments](vm.md#note-80) | [Fase 07 — Argumentos variádicos por valor (0.23.0)](../engine/docs/FASE07_VARIADICOS.md) |
| [0.24.0 · Multilevel loop control](vm.md#note-63) | [Fase 07 — Control multinivel y condiciones de for (0.24.0)](../engine/docs/FASE07_NIVELES_BUCLES.md) |
| [0.25.0 · Strict match expressions](vm.md#note-62) | [Fase 07 — Match estricto (0.25.0)](../engine/docs/FASE07_MATCH.md) |
| [0.26.0 · Strict array identity](vm.md#note-56) | [Fase 07 — 0.26.0: comparación estricta de arreglos](../engine/docs/FASE07_IDENTIDAD_ARREGLOS.md) |
| [0.27.0 · Presence and null coalescing](vm.md#note-68) | [Fase 07 — presencia y coalescencia (0.27.0, candidata)](../engine/docs/FASE07_PRESENCIA.md) |
| [0.28.0 · Null coalescing assignment](vm.md#note-28) | [Fase 07 — asignación por coalescencia (0.28.0 candidata)](../engine/docs/FASE07_COALESCE_ASSIGN.md) |
| [0.29.0 · Numeric literals](vm.md#note-61) | [Fase 07 — Literales numéricos (0.29.0)](../engine/docs/FASE07_LITERALES_NUMERICOS.md) |
| [0.30.0 · Static string literals](vm.md#note-60) | [Fase 07 — Literales estáticos de cadenas (0.30.0 candidata)](../engine/docs/FASE07_LITERALES_CADENAS_0.30.0.md) |
| [0.31.0 · Unary numeric and bitwise operators](vm.md#note-65) | [Fase 07 — Operadores numéricos unarios y de bits (0.31.0)](../engine/docs/FASE07_OPERADORES_ENTEROS_0.31.0.md) |
| [0.32.0 · Bitwise string operators](vm.md#note-64) | [Fase 07 — Operadores binarios de cadenas 0.32.0](../engine/docs/FASE07_OPERADORES_CADENAS_0.32.0.md) |
| [0.33.0 · Exponentiation](vm.md#note-67) | [Fase 07 — Potencia numérica 0.33.0](../engine/docs/FASE07_POTENCIA_0.33.0.md) |
| [0.34.0 · Scalar comparison](vm.md#note-33) | [F07 — Comparación escalar 0.34.0](../engine/docs/FASE07_COMPARACION_ESCALAR_0.34.0.md) |
| [0.34.0 R1 · Exclusive write measurement](vm.md#note-49) | [0.34.0 R1 — Revisión del instrumento de escritura exclusiva](../engine/docs/FASE07_ESTABILIDAD_EXCLUSIVA_0.34.0_R1.md) |
| [0.35.0 · String comparison](vm.md#note-32) | [F07 — Comparación de cadenas 0.35.0](../engine/docs/FASE07_COMPARACION_CADENAS_0.35.0.md) |
| [0.36.0 · Scalar arithmetic coercion](vm.md#note-29) | [Fase 07 — Coerción aritmética escalar, 0.36.0](../engine/docs/FASE07_COERCION_ARITMETICA_0.36.0.md) |
| [0.37.0 · Integer contexts](vm.md#note-30) | [Fase 07 — Contexto entero 0.37.0](../engine/docs/FASE07_COERCION_ENTERA_0.37.0.md) |

## Phase 07 · Expressions and ownership / Fase 07 · Expresiones y propiedad

| English | Español |
|---|---|
| [0.38.0 · String updates](ownership.md#note-20) | [Fase 07 — Actualizaciones de cadenas 0.38.0](../engine/docs/FASE07_ACTUALIZACIONES_CADENAS_0.38.0.md) |
| [0.39.0 · Update expressions](ownership.md#note-50) | [Fase 07: expresiones de actualización, 0.39.0 (candidata)](../engine/docs/FASE07_EXPRESIONES_ACTUALIZACION_0.39.0.md) |
| [0.40.0 · Updates to compound targets](ownership.md#note-21) | [Fase 07 — Actualizaciones compuestas 0.40.0](../engine/docs/FASE07_ACTUALIZACIONES_COMPUESTAS_0.40.0.md) |
| [0.41.0 · Ordered array union](ownership.md#note-79) | [Fase 07 — Unión ordenada de arreglos (0.41.0)](../engine/docs/FASE07_UNION_ARREGLOS_0.41.0.md) |
| [0.42.0 · Loose array comparisons](ownership.md#note-31) | [Fase 07 — Comparación no estricta de arreglos 0.42.0](../engine/docs/FASE07_COMPARACION_ARREGLOS_0.42.0.md) |
| [0.43.0 · Structural stdClass comparisons](ownership.md#note-35) | [Fase 07: comparación estructural stdClass (0.43.0 candidata)](../engine/docs/FASE07_COMPARACION_OBJETOS_0.43.0.md) |
| [0.44.0 · Explicit casts and scalar concatenation](ownership.md#note-39) | [Fase 07 — 0.44.0: conversiones explícitas y concatenación escalar](../engine/docs/FASE07_CONVERSIONES_EXPLICITAS_0.44.0.md) |
| [0.45.0 · Explicit numeric conversion](ownership.md#note-40) | [Fase 07 — 0.45.0: conversiones numéricas explícitas](../engine/docs/FASE07_CONVERSIONES_NUMERICAS_0.45.0.md) |
| [0.46.0 · Formatting floats](ownership.md#note-52) | [Fase 07 — 0.46.0: formato textual de flotantes](../engine/docs/FASE07_FORMATO_FLOTANTES_0.46.0.md) |
| [0.47.0 · Comparing floats and strings](ownership.md#note-34) | [Fase 07 — 0.47.0: comparación entre flotantes y cadenas](../engine/docs/FASE07_COMPARACION_FLOTANTES_CADENAS_0.47.0.md) |
| [0.48.0 · Shared comparison budget](ownership.md#note-69) | [Fase 07 — Presupuesto unificado de comparaciones 0.48.0](../engine/docs/FASE07_PRESUPUESTO_COMPARACIONES_0.48.0.md) |
| [0.49.0 · Work for implicit string operations](ownership.md#note-70) | [Fase 07 — Trabajo de operaciones implícitas con cadenas (0.49.0)](../engine/docs/FASE07_PRESUPUESTO_OPERACIONES_CADENAS_0.49.0.md) |
| [0.50.0 · Reading string bytes](ownership.md#note-59) | [Fase 07 — lectura de bytes en cadenas, 0.50.0 candidata](../engine/docs/FASE07_LECTURA_BYTES_CADENAS_0.50.0.md) |
| [0.51.0 · Assignment to a dimension](ownership.md#note-44) | [F07 — Contexto de asignación simple por dimensión — candidata 0.51.0](../engine/docs/FASE07_DIMENSION_ASSIGN_0.51.0.md) |
| [0.52.0 · Existing exclusive paths](ownership.md#note-75) | [F07 — Rutas exclusivas existentes, 0.52.0](../engine/docs/FASE07_RUTAS_EXCLUSIVAS_0.52.0.md) |
| [0.53.0 · Assignment expressions and compound operators](ownership.md#note-27) | [0.53.0 — Asignaciones como expresiones y operadores compuestos](../engine/docs/FASE07_ASIGNACIONES_EXPRESIONES_0.53.0.md) |
| [0.54.0 · Precedence and control flow](ownership.md#note-38) | [0.54.0 — Precedencia y flujo de control](../engine/docs/FASE07_CONTROL_FLUJO_0.54.0.md) |
| [0.55.0 · Reference topology](ownership.md#note-78) | [Fase 07 — 0.55.0: topología de referencias y preparación de COW semántico](../engine/docs/FASE07_TOPOLOGIA_REFERENCIAS_0.55.0.md) |
| [0.56.0 · Direct binding lifetimes](ownership.md#note-46) | [Fase 07 — 0.56.0: ciclo de vida de enlaces directos](../engine/docs/FASE07_ENLACES_DIRECTOS_0.56.0.md) |
| [0.57.0 · Logical table bindings](ownership.md#note-47) | [Fase 07 — 0.57.0: propiedad de enlaces de tablas lógicas](../engine/docs/FASE07_ENLACES_TABLAS_0.57.0.md) |
| [0.58.0 · Local temporary ownership](ownership.md#note-76) | [F07 — 0.58.0: propiedad local de temporales](../engine/docs/FASE07_TEMPORALES_0.58.0.md) |
| [0.59.0 · Liveness across basic blocks](ownership.md#note-77) | [F07 — 0.59.0: vivacidad entre bloques y propiedad de temporales](../engine/docs/FASE07_TEMPORALES_CFG_0.59.0.md) |
| [0.60.0 · Copy-on-write with registered owners](ownership.md#note-41) | [F07 — 0.60.0: separación COW del dominio de propietarios registrados](../engine/docs/FASE07_COW_REGISTRADO_0.60.0.md) |
| [0.61.0 · Element references from PHP source](ownership.md#note-72) | [F07 — Referencias de elementos en fuente PHP, 0.61.0](../engine/docs/FASE07_REFERENCIAS_ELEMENTOS_0.61.0.md) |
| [0.62.0 · Element references in control flow](ownership.md#note-71) | [F07 — Referencias de elementos en flujo de control, 0.62.0](../engine/docs/FASE07_REFERENCIAS_CFG_0.62.0.md) |
| [0.63.0 · Reusing call frame storage](ownership.md#note-42) | [F07 0.63.0 — DataCore interno: reutilización de almacenamiento de frames](../engine/docs/FASE07_DATACORE_FRAMES_0.63.0.md) |
| [0.64.0 · Element references across frames](ownership.md#note-73) | [Fase 07 — Referencias a elementos entre frames, 0.64.0](../engine/docs/FASE07_REFERENCIAS_FRAMES_0.64.0.md) |
| [0.65.0 · Flat arrays across call frames](ownership.md#note-26) | [Fase 07 — Arreglos planos entre frames, 0.65.0](../engine/docs/FASE07_ARREGLOS_FRAMES_0.65.0.md) |
