# R106 · Compatibility checkpoints / Avances de compatibilidad

Base R105 `1df7a98` · R106 `cc6b478`

## English

**3,580 of 4,920 PHPT pass (72.76%).** R106 adds 134 cases so far. All 3,446 R105 passes were retained by identity and array mode. The 80% goal requires 3,936 passes. 356 remain.

Hooks run when iteration or get_object_vars reads a property. The iteration cursor also preserves property references. Inherited hooks check type variance and parent hook calls bind named arguments. Indirect variable access resolves computed names in the active frame. Computed class constant names follow class and expression evaluation order. Object-backed ArrayIterator preserves live typed property references. Compound generator expressions resume in order and preserve method scope. Ineffective global imports report their compile-time warning. Static properties check initialization, typed writes and aliases. Array walking updates live object fields, and generator traces retain the foreach call site. Coalescing assignment evaluates member names and offset expressions once. The unit runtime implements byte-oriented strtok and similar_text, mutable array cursors, and tick callbacks. Anonymous classes preserve lexical names and identity. SplObjectStorage serializes and restores its ordered payload with object identity intact. Native exception constructors validate arguments and honor property hooks. Foreach reference targets retain their binding rules, enum uniqueness keeps object identity, and streams can seek and read payloads at the compiler halt offset. Trait properties check compatible declarations before merging. MultipleIterator traverses generators together and direct assertions accept named arguments. R106 still passes all 72 framework observations. The Release Rust suite passed 2781 tests.

## Español

**3580 de 4920 PHPT aprobados (72.76 %).** R106 suma 134 casos y conserva los 3446 de R105 por identidad y modo de arrays. Faltan 356 para los 3936 del 80 %.

Los hooks se ejecutan al leer propiedades con foreach y get_object_vars. El cursor conserva las referencias a propiedades. Los hooks heredados comprueban la varianza de tipos y las llamadas al padre enlazan argumentos nombrados. El acceso indirecto resuelve los nombres calculados en el ámbito activo. Las constantes de clase con nombre calculado respetan el orden de evaluación. ArrayIterator conserva las referencias vivas de propiedades tipadas al recorrer objetos. Las expresiones compuestas de generadores conservan el orden al reanudarse y el ámbito del método. Las importaciones globales redundantes emiten su aviso durante la compilación. Las propiedades estáticas comprueban su inicialización, sus asignaciones tipadas y sus referencias. array_walk modifica campos vivos de objetos y las trazas de generadores conservan la ubicación del foreach. La asignación con ??= evalúa una sola vez los nombres de miembros y los índices. El motor de unidades implementa strtok y similar_text sobre bytes, cursores mutables de arrays y callbacks de ticks. Las clases anónimas conservan su nombre léxico e identidad. SplObjectStorage serializa y restaura sus entradas en orden y conserva la identidad de los objetos. Los constructores de excepciones validan sus argumentos y respetan los hooks de propiedades. Foreach aplica las reglas de enlace por referencia, la deduplicación de enums conserva su identidad y los streams permiten leer desde la posición de cierre del compilador. Las propiedades de traits comprueban si sus declaraciones son compatibles antes de combinarlas. MultipleIterator recorre generadores juntos y assert admite argumentos nombrados. Pasaron las 72 comprobaciones de frameworks y 2781 pruebas en Rust Release.

## Execution time / Tiempo de ejecución

The table reports median elapsed milliseconds for fresh CLI processes. Each load uses 48 samples per engine, checks output and applies a 5% A/A threshold on R105. Positive deltas indicate longer times.

La tabla muestra la mediana en milisegundos por proceso nuevo. Cada carga usa 48 muestras por motor, verifica la salida y aplica un umbral A/A del 5 % sobre R105. Las diferencias positivas indican mayor tiempo.

| CLI load / Carga | R105 | R106 | PHP 8.4.27 | R106 vs R105 | R106 vs PHP |
|---|---:|---:|---:|---:|---:|
| `control` | 1.993 | 2.009 | 5.617 | +0.82% | -64.23% |
| `suma` | 5.919 | 6.125 | 6.718 | +3.48% | -8.83% |
| `funcion` | 4.620 | 4.450 | 7.094 | -3.68% | -37.27% |
| `propiedad` | 5.589 | 5.278 | 6.267 | -5.57% | -15.78% |
| `array` | 6.449 | 6.484 | 6.447 | +0.53% | +0.57% |
| `anidada` | 3.371 | 3.550 | 6.338 | +5.32% | -43.98% |
| `compuesta` | 6.050 | 6.363 | 6.618 | +5.18% | -3.84% |
| `referencia` | 3.521 | 3.715 | 6.354 | +5.51% | -41.54% |
| `expresion_unidad` | 2.787 | 2.650 | 5.939 | -4.91% | -55.39% |
| `metodo_unidad` | 5.013 | 5.121 | 5.956 | +2.16% | -14.02% |
| `polimorfico` | 8.738 | 8.787 | 6.420 | +0.55% | +36.86% |
| `clases` | 6.420 | 6.659 | 6.098 | +3.71% | +9.21% |
| `alternancia` | 8.683 | 8.736 | 5.999 | +0.61% | +45.63% |
| `inclusiones` | 9.297 | 9.383 | 8.959 | +0.92% | +4.72% |
| `closure_directa` | 10.201 | 10.488 | 6.404 | +2.82% | +63.77% |
| `packed_unidad` | 5.408 | 5.471 | 6.095 | +1.16% | -10.22% |
| `mixed_unidad` | 5.831 | 5.861 | 6.366 | +0.51% | -7.94% |

### 95th percentile / Percentil 95

| CLI load / Carga | R105 (ms) | R106 (ms) | PHP 8.4.27 (ms) |
|---|---:|---:|---:|
| `control` | 2.620 | 2.738 | 7.329 |
| `suma` | 7.426 | 7.383 | 9.139 |
| `funcion` | 5.887 | 5.746 | 9.383 |
| `propiedad` | 6.773 | 6.625 | 8.387 |
| `array` | 7.708 | 7.480 | 8.772 |
| `anidada` | 4.257 | 4.621 | 8.049 |
| `compuesta` | 7.555 | 7.182 | 8.706 |
| `referencia` | 4.508 | 4.848 | 8.565 |
| `expresion_unidad` | 3.572 | 4.441 | 7.523 |
| `metodo_unidad` | 5.992 | 6.327 | 8.768 |
| `polimorfico` | 9.786 | 9.678 | 9.089 |
| `clases` | 7.391 | 8.163 | 8.497 |
| `alternancia` | 10.050 | 10.065 | 8.423 |
| `inclusiones` | 10.530 | 10.934 | 11.280 |
| `closure_directa` | 11.471 | 11.906 | 9.520 |
| `packed_unidad` | 6.784 | 6.471 | 9.005 |
| `mixed_unidad` | 7.152 | 7.284 | 8.967 |

In the lab, the benchmark evidence includes raw samples, A/A controls and peak RSS.

La evidencia del laboratorio conserva muestras, controles A/A y picos de RSS.

Release CLI SHA-256 / SHA-256 de la CLI Release `5779aa1519a0a727a6da0cbffa934db53eef4a703f885c9bd736ee2159eed7e5`.
