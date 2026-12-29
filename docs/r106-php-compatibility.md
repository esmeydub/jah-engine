# R106 · Compatibility checkpoints / Avances de compatibilidad

Base R105 `1df7a98` · R106 `e38dc93`

## English

**3,570 of 4,920 PHPT pass (72.56%).** R106 adds 124 cases so far. All 3,446 R105 passes were retained by identity and array mode. The 80% goal requires 3,936 passes. 366 remain.

Hooks run when iteration or get_object_vars reads a property. The iteration cursor also preserves property references. Inherited hooks check type variance and parent hook calls bind named arguments. Indirect variable access resolves computed names in the active frame. Computed class constant names follow class and expression evaluation order. Object-backed ArrayIterator preserves live typed property references. Compound generator expressions resume in order and preserve method scope. Ineffective global imports report their compile-time warning. Static properties check initialization, typed writes and aliases. Array walking updates live object fields, and generator traces retain the foreach call site. Coalescing assignment evaluates member names and offset expressions once. The unit runtime implements byte-oriented strtok and similar_text, mutable array cursors, and tick callbacks. Anonymous classes preserve lexical names and identity. SplObjectStorage serializes and restores its ordered payload with object identity intact. Native exception constructors validate arguments and honor property hooks. Foreach reference targets retain their binding rules, enum uniqueness keeps object identity, and streams can seek and read payloads at the compiler halt offset. R106 still passes all 72 framework observations. The Release Rust suite passed 2781 tests.

## Español

**3570 de 4920 PHPT aprobados (72.56 %).** R106 suma 124 casos y conserva los 3446 de R105 por identidad y modo de arrays. Faltan 366 para los 3936 del 80 %.

Los hooks se ejecutan al leer propiedades con foreach y get_object_vars. El cursor conserva las referencias a propiedades. Los hooks heredados comprueban la varianza de tipos y las llamadas al padre enlazan argumentos nombrados. El acceso indirecto resuelve los nombres calculados en el ámbito activo. Las constantes de clase con nombre calculado respetan el orden de evaluación. ArrayIterator conserva las referencias vivas de propiedades tipadas al recorrer objetos. Las expresiones compuestas de generadores conservan el orden al reanudarse y el ámbito del método. Las importaciones globales redundantes emiten su aviso durante la compilación. Las propiedades estáticas comprueban su inicialización, sus asignaciones tipadas y sus referencias. array_walk modifica campos vivos de objetos y las trazas de generadores conservan la ubicación del foreach. La asignación con ??= evalúa una sola vez los nombres de miembros y los índices. El motor de unidades implementa strtok y similar_text sobre bytes, cursores mutables de arrays y callbacks de ticks. Las clases anónimas conservan su nombre léxico e identidad. SplObjectStorage serializa y restaura sus entradas en orden y conserva la identidad de los objetos. Los constructores de excepciones validan sus argumentos y respetan los hooks de propiedades. Foreach aplica las reglas de enlace por referencia, la deduplicación de enums conserva su identidad y los streams permiten leer desde la posición de cierre del compilador. Pasaron las 72 comprobaciones de frameworks y 2781 pruebas en Rust Release.

## Execution time / Tiempo de ejecución

The table reports median elapsed milliseconds for fresh CLI processes. Each load uses 48 samples per engine, checks output and applies a 5% A/A threshold on R105. Positive deltas indicate longer times.

La tabla muestra la mediana en milisegundos por proceso nuevo. Cada carga usa 48 muestras por motor, verifica la salida y aplica un umbral A/A del 5 % sobre R105. Las diferencias positivas indican mayor tiempo.

| CLI load / Carga | R105 | R106 | PHP 8.4.27 | R106 vs R105 | R106 vs PHP |
|---|---:|---:|---:|---:|---:|
| `control` | 2.275 | 2.236 | 6.298 | -1.72% | -64.50% |
| `suma` | 6.605 | 6.575 | 6.892 | -0.45% | -4.60% |
| `funcion` | 4.451 | 4.443 | 6.430 | -0.19% | -30.90% |
| `propiedad` | 5.271 | 5.303 | 6.055 | +0.62% | -12.41% |
| `array` | 6.445 | 6.666 | 6.511 | +3.44% | +2.38% |
| `anidada` | 3.655 | 3.454 | 6.287 | -5.48% | -45.05% |
| `compuesta` | 6.076 | 6.200 | 6.831 | +2.04% | -9.23% |
| `referencia` | 3.487 | 3.442 | 6.081 | -1.30% | -43.40% |
| `expresion_unidad` | 2.636 | 2.600 | 5.733 | -1.36% | -54.65% |
| `metodo_unidad` | 4.964 | 4.946 | 6.100 | -0.36% | -18.91% |
| `polimorfico` | 8.859 | 8.956 | 6.406 | +1.09% | +39.81% |
| `clases` | 6.695 | 6.782 | 6.274 | +1.30% | +8.11% |
| `alternancia` | 8.770 | 8.835 | 6.398 | +0.74% | +38.08% |
| `inclusiones` | 9.623 | 9.653 | 8.458 | +0.31% | +14.14% |
| `closure_directa` | 10.508 | 10.561 | 6.229 | +0.50% | +69.54% |
| `packed_unidad` | 5.554 | 5.547 | 6.203 | -1.20% | -11.54% |
| `mixed_unidad` | 5.758 | 6.040 | 6.233 | +4.96% | -3.10% |

### 95th percentile / Percentil 95

| CLI load / Carga | R105 (ms) | R106 (ms) | PHP 8.4.27 (ms) |
|---|---:|---:|---:|
| `control` | 3.665 | 3.500 | 8.603 |
| `suma` | 8.065 | 8.110 | 9.614 |
| `funcion` | 5.165 | 5.239 | 8.807 |
| `propiedad` | 6.222 | 6.277 | 8.264 |
| `array` | 7.266 | 7.515 | 9.158 |
| `anidada` | 4.399 | 4.531 | 8.807 |
| `compuesta` | 7.140 | 7.421 | 8.968 |
| `referencia` | 4.449 | 4.241 | 8.702 |
| `expresion_unidad` | 3.465 | 3.509 | 8.012 |
| `metodo_unidad` | 5.938 | 6.349 | 8.605 |
| `polimorfico` | 9.856 | 10.824 | 8.294 |
| `clases` | 7.819 | 8.432 | 8.521 |
| `alternancia` | 10.283 | 10.022 | 9.122 |
| `inclusiones` | 10.715 | 10.738 | 10.802 |
| `closure_directa` | 11.890 | 11.330 | 8.983 |
| `packed_unidad` | 6.543 | 6.765 | 9.406 |
| `mixed_unidad` | 6.631 | 7.059 | 8.086 |

In the lab, the benchmark evidence includes raw samples, A/A controls and peak RSS.

La evidencia del laboratorio conserva muestras, controles A/A y picos de RSS.

Release CLI SHA-256 / SHA-256 de la CLI Release `8c4bc01ddd885846964d9838cab1bd31a8c20c1fe40270248af6a6ad750301e3`.
