# R106 · Compatibility checkpoints / Avances de compatibilidad

Base R105 `1df7a98` · R106 `d4a3a82`

## English

**3,620 of 4,920 PHPT pass (73.58%).** R106 adds 174 cases so far. All 3,446 R105 passes were retained by identity and array mode. The 80% goal requires 3,936 passes. 316 remain.

Hooks run when iteration or get_object_vars reads a property. The iteration cursor also preserves property references. Inherited hooks check type variance and parent hook calls bind named arguments. Indirect variable access resolves computed names in the active frame. Computed class constant names follow class and expression evaluation order. Object-backed ArrayIterator preserves live typed property references. Compound generator expressions resume in order and preserve method scope. Ineffective global imports report their compile-time warning. Static properties check initialization, typed writes and aliases. Array walking updates live object fields, and generator traces retain the foreach call site. Coalescing assignment evaluates member names and offset expressions once. The unit runtime implements byte-oriented strtok and similar_text, mutable array cursors, and tick callbacks. Anonymous classes preserve lexical names and identity. SplObjectStorage serializes and restores its ordered payload with object identity intact. Native exception constructors validate arguments and honor property hooks. Foreach reference targets retain their binding rules, enum uniqueness keeps object identity, and streams can seek and read payloads at the compiler halt offset. Trait properties check compatible declarations before merging. MultipleIterator traverses generators together and direct assertions accept named arguments. Trait method composition resolves precedence, aliases, final methods and abstract obligations. Argument introspection reads live parameter values, and enum cases materialize when accessed. String offsets distinguish byte writes, invalid references and quiet reads. Throwable rendering converts the live message and handles exceptions raised by custom formatting. WeakMap validates object keys and supports live ordered iteration and indirect modification. SplObjectStorage keeps insertion order across serialization. Array callbacks validate arguments before iteration and filtering can pass values, keys or both. Compound append preserves ArrayAccess read and write order. The native ord contract preserves PHP error handling. Property writes evaluate names and operands in order and raise catchable PHP errors for invalid receivers. Array write paths can allocate nested append slots and preserve object identity through indexed receivers. R106 still passes all 72 framework observations. The Release Rust suite passed 2781 tests.

## Español

**3620 de 4920 PHPT aprobados (73.58 %).** R106 suma 174 casos y conserva los 3446 de R105 por identidad y modo de arrays. Faltan 316 para los 3936 del 80 %.

Los hooks se ejecutan al leer propiedades con foreach y get_object_vars. El cursor conserva las referencias a propiedades. Los hooks heredados comprueban la varianza de tipos y las llamadas al padre enlazan argumentos nombrados. El acceso indirecto resuelve los nombres calculados en el ámbito activo. Las constantes de clase con nombre calculado respetan el orden de evaluación. ArrayIterator conserva las referencias vivas de propiedades tipadas al recorrer objetos. Las expresiones compuestas de generadores conservan el orden al reanudarse y el ámbito del método. Las importaciones globales redundantes emiten su aviso durante la compilación. Las propiedades estáticas comprueban su inicialización, sus asignaciones tipadas y sus referencias. array_walk modifica campos vivos de objetos y las trazas de generadores conservan la ubicación del foreach. La asignación con ??= evalúa una sola vez los nombres de miembros y los índices. El motor de unidades implementa strtok y similar_text sobre bytes, cursores mutables de arrays y callbacks de ticks. Las clases anónimas conservan su nombre léxico e identidad. SplObjectStorage serializa y restaura sus entradas en orden y conserva la identidad de los objetos. Los constructores de excepciones validan sus argumentos y respetan los hooks de propiedades. Foreach aplica las reglas de enlace por referencia, la deduplicación de enums conserva su identidad y los streams permiten leer desde la posición de cierre del compilador. Las propiedades de traits comprueban si sus declaraciones son compatibles antes de combinarlas. MultipleIterator recorre generadores juntos y assert admite argumentos nombrados. La composición de métodos de traits resuelve precedencia, alias, métodos finales y obligaciones abstractas. La introspección lee los valores actuales de los parámetros y los casos de enum se materializan cuando se accede a ellos. Los índices de strings distinguen escrituras por byte, referencias inválidas y lecturas silenciosas. Al mostrar excepciones se convierte el mensaje actual y se procesan los errores que surjan durante el formato. WeakMap valida claves de objeto y permite iteración ordenada con cambios en curso y modificaciones indirectas. SplObjectStorage conserva el orden de inserción al serializar. Las funciones de arrays validan el callback antes de recorrerlos y el filtrado puede pasar valores, claves o ambos. Las asignaciones compuestas al anexar respetan el orden de lectura y escritura de ArrayAccess. Ord conserva el manejo de errores de PHP. Las escrituras de propiedades evalúan sus nombres y operandos en orden y emiten errores de PHP capturables si el receptor es inválido. Las rutas de arrays pueden anexar índices anidados y conservan la identidad del objeto al acceder por índice. Pasaron las 72 comprobaciones de frameworks y 2781 pruebas en Rust Release.

## Execution time / Tiempo de ejecución

The table reports median elapsed milliseconds for fresh CLI processes. Each load uses 48 samples per engine, checks output and applies a 5% A/A threshold on R105. Positive deltas indicate longer times.

La tabla muestra la mediana en milisegundos por proceso nuevo. Cada carga usa 48 muestras por motor, verifica la salida y aplica un umbral A/A del 5 % sobre R105. Las diferencias positivas indican mayor tiempo.

| CLI load / Carga | R105 | R106 | PHP 8.4.27 | R106 vs R105 | R106 vs PHP |
|---|---:|---:|---:|---:|---:|
| `control` | 1.923 | 1.916 | 4.908 | -0.39% | -60.97% |
| `suma` | 5.682 | 5.809 | 6.196 | +2.24% | -6.23% |
| `funcion` | — | — | — | Inconclusive / Inconclusa | — |
| `propiedad` | 5.092 | 5.086 | 5.648 | -0.12% | -9.95% |
| `array` | 6.037 | 6.076 | 5.455 | +0.65% | +11.39% |
| `anidada` | 3.249 | 3.225 | 5.426 | -0.74% | -40.57% |
| `compuesta` | 5.517 | 5.598 | 5.947 | +1.46% | -5.88% |
| `referencia` | 3.179 | 3.232 | 5.315 | +1.65% | -39.19% |
| `expresion_unidad` | 2.389 | 2.449 | 4.878 | +2.49% | -49.79% |
| `metodo_unidad` | 4.489 | 4.842 | 5.106 | +7.87% | -5.17% |
| `polimorfico` | 8.068 | 8.914 | 5.846 | +10.49% | +52.48% |
| `clases` | 5.865 | 6.321 | 5.269 | +7.77% | +19.97% |
| `alternancia` | 8.004 | 8.811 | 5.327 | +10.09% | +65.42% |
| `inclusiones` | 8.564 | 8.812 | 7.849 | +2.89% | +12.26% |
| `closure_directa` | 9.448 | 9.965 | 5.499 | +5.47% | +81.22% |
| `packed_unidad` | 5.045 | 5.354 | 5.603 | +6.12% | -4.44% |
| `mixed_unidad` | 5.486 | 5.624 | 5.512 | +3.15% | +2.04% |

### 95th percentile / Percentil 95

| CLI load / Carga | R105 (ms) | R106 (ms) | PHP 8.4.27 (ms) |
|---|---:|---:|---:|
| `control` | 2.331 | 2.568 | 6.044 |
| `suma` | 6.911 | 6.671 | 7.307 |
| `funcion` | — | — | — |
| `propiedad` | 5.950 | 6.136 | 7.019 |
| `array` | 7.223 | 6.961 | 6.752 |
| `anidada` | 4.164 | 4.118 | 6.364 |
| `compuesta` | 6.533 | 6.453 | 6.927 |
| `referencia` | 4.140 | 4.211 | 6.582 |
| `expresion_unidad` | 3.393 | 3.385 | 6.051 |
| `metodo_unidad` | 5.505 | 5.875 | 6.189 |
| `polimorfico` | 9.259 | 9.933 | 6.755 |
| `clases` | 6.883 | 7.287 | 6.688 |
| `alternancia` | 9.061 | 9.618 | 6.521 |
| `inclusiones` | 9.521 | 9.683 | 8.901 |
| `closure_directa` | 10.320 | 10.852 | 6.939 |
| `packed_unidad` | 5.979 | 6.306 | 6.479 |
| `mixed_unidad` | 6.368 | 6.496 | 6.686 |

In the lab, the benchmark evidence includes raw samples, A/A controls and peak RSS.

La evidencia del laboratorio conserva muestras, controles A/A y picos de RSS.

Release CLI SHA-256 / SHA-256 de la CLI Release `5516048be05f6a71deb118a474d5f372c81de2c36009acf35346fa72c6ba7072`.
