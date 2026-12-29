# R106 · Compatibility checkpoints / Avances de compatibilidad

Base R105 `1df7a98` · R106 `95feed8`

## English

**3,590 of 4,920 PHPT pass (72.97%).** R106 adds 144 cases so far. All 3,446 R105 passes were retained by identity and array mode. The 80% goal requires 3,936 passes. 346 remain.

Hooks run when iteration or get_object_vars reads a property. The iteration cursor also preserves property references. Inherited hooks check type variance and parent hook calls bind named arguments. Indirect variable access resolves computed names in the active frame. Computed class constant names follow class and expression evaluation order. Object-backed ArrayIterator preserves live typed property references. Compound generator expressions resume in order and preserve method scope. Ineffective global imports report their compile-time warning. Static properties check initialization, typed writes and aliases. Array walking updates live object fields, and generator traces retain the foreach call site. Coalescing assignment evaluates member names and offset expressions once. The unit runtime implements byte-oriented strtok and similar_text, mutable array cursors, and tick callbacks. Anonymous classes preserve lexical names and identity. SplObjectStorage serializes and restores its ordered payload with object identity intact. Native exception constructors validate arguments and honor property hooks. Foreach reference targets retain their binding rules, enum uniqueness keeps object identity, and streams can seek and read payloads at the compiler halt offset. Trait properties check compatible declarations before merging. MultipleIterator traverses generators together and direct assertions accept named arguments. Trait method composition resolves precedence, aliases, final methods and abstract obligations. Argument introspection reads live parameter values, and enum cases materialize when accessed. R106 still passes all 72 framework observations. The Release Rust suite passed 2781 tests.

## Español

**3590 de 4920 PHPT aprobados (72.97 %).** R106 suma 144 casos y conserva los 3446 de R105 por identidad y modo de arrays. Faltan 346 para los 3936 del 80 %.

Los hooks se ejecutan al leer propiedades con foreach y get_object_vars. El cursor conserva las referencias a propiedades. Los hooks heredados comprueban la varianza de tipos y las llamadas al padre enlazan argumentos nombrados. El acceso indirecto resuelve los nombres calculados en el ámbito activo. Las constantes de clase con nombre calculado respetan el orden de evaluación. ArrayIterator conserva las referencias vivas de propiedades tipadas al recorrer objetos. Las expresiones compuestas de generadores conservan el orden al reanudarse y el ámbito del método. Las importaciones globales redundantes emiten su aviso durante la compilación. Las propiedades estáticas comprueban su inicialización, sus asignaciones tipadas y sus referencias. array_walk modifica campos vivos de objetos y las trazas de generadores conservan la ubicación del foreach. La asignación con ??= evalúa una sola vez los nombres de miembros y los índices. El motor de unidades implementa strtok y similar_text sobre bytes, cursores mutables de arrays y callbacks de ticks. Las clases anónimas conservan su nombre léxico e identidad. SplObjectStorage serializa y restaura sus entradas en orden y conserva la identidad de los objetos. Los constructores de excepciones validan sus argumentos y respetan los hooks de propiedades. Foreach aplica las reglas de enlace por referencia, la deduplicación de enums conserva su identidad y los streams permiten leer desde la posición de cierre del compilador. Las propiedades de traits comprueban si sus declaraciones son compatibles antes de combinarlas. MultipleIterator recorre generadores juntos y assert admite argumentos nombrados. La composición de métodos de traits resuelve precedencia, alias, métodos finales y obligaciones abstractas. La introspección lee los valores actuales de los parámetros y los casos de enum se materializan cuando se accede a ellos. Pasaron las 72 comprobaciones de frameworks y 2781 pruebas en Rust Release.

## Execution time / Tiempo de ejecución

The table reports median elapsed milliseconds for fresh CLI processes. Each load uses 48 samples per engine, checks output and applies a 5% A/A threshold on R105. Positive deltas indicate longer times.

La tabla muestra la mediana en milisegundos por proceso nuevo. Cada carga usa 48 muestras por motor, verifica la salida y aplica un umbral A/A del 5 % sobre R105. Las diferencias positivas indican mayor tiempo.

| CLI load / Carga | R105 | R106 | PHP 8.4.27 | R106 vs R105 | R106 vs PHP |
|---|---:|---:|---:|---:|---:|
| `control` | 2.070 | 2.096 | 5.771 | +1.28% | -63.67% |
| `suma` | 6.276 | 6.159 | 7.026 | -1.86% | -12.34% |
| `funcion` | 4.556 | 4.327 | 6.442 | -5.03% | -32.84% |
| `propiedad` | 5.402 | 5.608 | 6.369 | +3.80% | -11.95% |
| `array` | 6.376 | 6.585 | 6.608 | +3.28% | -0.34% |
| `anidada` | 3.765 | 3.634 | 6.201 | -3.49% | -41.40% |
| `compuesta` | 6.376 | 6.052 | 6.930 | -5.08% | -12.67% |
| `referencia` | 3.360 | 3.584 | 6.380 | +6.66% | -43.82% |
| `expresion_unidad` | 2.600 | 2.666 | 5.808 | +2.54% | -54.10% |
| `metodo_unidad` | 5.146 | 5.123 | 6.310 | -0.44% | -18.81% |
| `polimorfico` | 8.829 | 9.253 | 6.544 | +4.80% | +41.39% |
| `clases` | 6.479 | 6.619 | 6.033 | +2.17% | +9.71% |
| `alternancia` | 8.826 | 8.876 | 6.802 | +0.57% | +30.49% |
| `inclusiones` | 9.387 | 9.368 | 8.880 | -0.20% | +5.50% |
| `closure_directa` | 10.219 | 10.380 | 6.292 | +1.58% | +64.96% |
| `packed_unidad` | 5.619 | 5.562 | 6.314 | -1.01% | -11.68% |
| `mixed_unidad` | 5.803 | 5.958 | 6.003 | +1.65% | -0.01% |

### 95th percentile / Percentil 95

| CLI load / Carga | R105 (ms) | R106 (ms) | PHP 8.4.27 (ms) |
|---|---:|---:|---:|
| `control` | 3.219 | 3.257 | 7.631 |
| `suma` | 8.485 | 9.261 | 10.507 |
| `funcion` | 5.529 | 5.851 | 9.054 |
| `propiedad` | 6.818 | 6.830 | 8.828 |
| `array` | 7.613 | 7.683 | 9.033 |
| `anidada` | 5.048 | 5.102 | 9.188 |
| `compuesta` | 7.559 | 7.835 | 9.073 |
| `referencia` | 4.224 | 4.535 | 8.145 |
| `expresion_unidad` | 3.708 | 3.358 | 8.272 |
| `metodo_unidad` | 6.061 | 6.385 | 9.105 |
| `polimorfico` | 10.137 | 10.521 | 8.419 |
| `clases` | 7.528 | 8.009 | 8.081 |
| `alternancia` | 9.734 | 10.693 | 9.120 |
| `inclusiones` | 10.238 | 10.699 | 11.516 |
| `closure_directa` | 12.259 | 12.851 | 8.817 |
| `packed_unidad` | 6.810 | 6.766 | 8.837 |
| `mixed_unidad` | 6.826 | 6.840 | 8.752 |

In the lab, the benchmark evidence includes raw samples, A/A controls and peak RSS.

La evidencia del laboratorio conserva muestras, controles A/A y picos de RSS.

Release CLI SHA-256 / SHA-256 de la CLI Release `eada3513afdbf5102ea415b03420519fbe01ae99d740b03ae33c44e272602725`.
