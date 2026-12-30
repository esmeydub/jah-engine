# R106 · Compatibility checkpoints / Avances de compatibilidad

Base R105 `1df7a98` · R106 `7153920`

## English

**3,604 of 4,920 PHPT pass (73.25%).** R106 adds 158 cases so far. All 3,446 R105 passes were retained by identity and array mode. The 80% goal requires 3,936 passes. 332 remain.

Hooks run when iteration or get_object_vars reads a property. The iteration cursor also preserves property references. Inherited hooks check type variance and parent hook calls bind named arguments. Indirect variable access resolves computed names in the active frame. Computed class constant names follow class and expression evaluation order. Object-backed ArrayIterator preserves live typed property references. Compound generator expressions resume in order and preserve method scope. Ineffective global imports report their compile-time warning. Static properties check initialization, typed writes and aliases. Array walking updates live object fields, and generator traces retain the foreach call site. Coalescing assignment evaluates member names and offset expressions once. The unit runtime implements byte-oriented strtok and similar_text, mutable array cursors, and tick callbacks. Anonymous classes preserve lexical names and identity. SplObjectStorage serializes and restores its ordered payload with object identity intact. Native exception constructors validate arguments and honor property hooks. Foreach reference targets retain their binding rules, enum uniqueness keeps object identity, and streams can seek and read payloads at the compiler halt offset. Trait properties check compatible declarations before merging. MultipleIterator traverses generators together and direct assertions accept named arguments. Trait method composition resolves precedence, aliases, final methods and abstract obligations. Argument introspection reads live parameter values, and enum cases materialize when accessed. String offsets distinguish byte writes, invalid references and quiet reads. Throwable rendering converts the live message and handles exceptions raised by custom formatting. WeakMap validates object keys and supports live ordered iteration and indirect modification. SplObjectStorage keeps insertion order across serialization. R106 still passes all 72 framework observations. The Release Rust suite passed 2781 tests.

## Español

**3604 de 4920 PHPT aprobados (73.25 %).** R106 suma 158 casos y conserva los 3446 de R105 por identidad y modo de arrays. Faltan 332 para los 3936 del 80 %.

Los hooks se ejecutan al leer propiedades con foreach y get_object_vars. El cursor conserva las referencias a propiedades. Los hooks heredados comprueban la varianza de tipos y las llamadas al padre enlazan argumentos nombrados. El acceso indirecto resuelve los nombres calculados en el ámbito activo. Las constantes de clase con nombre calculado respetan el orden de evaluación. ArrayIterator conserva las referencias vivas de propiedades tipadas al recorrer objetos. Las expresiones compuestas de generadores conservan el orden al reanudarse y el ámbito del método. Las importaciones globales redundantes emiten su aviso durante la compilación. Las propiedades estáticas comprueban su inicialización, sus asignaciones tipadas y sus referencias. array_walk modifica campos vivos de objetos y las trazas de generadores conservan la ubicación del foreach. La asignación con ??= evalúa una sola vez los nombres de miembros y los índices. El motor de unidades implementa strtok y similar_text sobre bytes, cursores mutables de arrays y callbacks de ticks. Las clases anónimas conservan su nombre léxico e identidad. SplObjectStorage serializa y restaura sus entradas en orden y conserva la identidad de los objetos. Los constructores de excepciones validan sus argumentos y respetan los hooks de propiedades. Foreach aplica las reglas de enlace por referencia, la deduplicación de enums conserva su identidad y los streams permiten leer desde la posición de cierre del compilador. Las propiedades de traits comprueban si sus declaraciones son compatibles antes de combinarlas. MultipleIterator recorre generadores juntos y assert admite argumentos nombrados. La composición de métodos de traits resuelve precedencia, alias, métodos finales y obligaciones abstractas. La introspección lee los valores actuales de los parámetros y los casos de enum se materializan cuando se accede a ellos. Los índices de strings distinguen escrituras por byte, referencias inválidas y lecturas silenciosas. Al mostrar excepciones se convierte el mensaje actual y se procesan los errores que surjan durante el formato. WeakMap valida claves de objeto y permite iteración ordenada con cambios en curso y modificaciones indirectas. SplObjectStorage conserva el orden de inserción al serializar. Pasaron las 72 comprobaciones de frameworks y 2781 pruebas en Rust Release.

## Execution time / Tiempo de ejecución

The table reports median elapsed milliseconds for fresh CLI processes. Each load uses 48 samples per engine, checks output and applies a 5% A/A threshold on R105. Positive deltas indicate longer times.

La tabla muestra la mediana en milisegundos por proceso nuevo. Cada carga usa 48 muestras por motor, verifica la salida y aplica un umbral A/A del 5 % sobre R105. Las diferencias positivas indican mayor tiempo.

| CLI load / Carga | R105 | R106 | PHP 8.4.27 | R106 vs R105 | R106 vs PHP |
|---|---:|---:|---:|---:|---:|
| `control` | 1.959 | 1.928 | 5.025 | -1.58% | -61.63% |
| `suma` | 5.608 | 5.663 | 5.784 | +0.98% | -2.10% |
| `funcion` | 4.042 | 4.247 | 5.719 | +5.08% | -25.73% |
| `propiedad` | 4.964 | 4.994 | 5.552 | +0.61% | -10.06% |
| `array` | 5.941 | 6.031 | 5.550 | +1.51% | +8.66% |
| `anidada` | 3.251 | 3.246 | 5.524 | -0.15% | -41.24% |
| `compuesta` | 5.669 | 5.805 | 6.345 | +2.41% | -8.50% |
| `referencia` | 3.184 | 3.216 | 5.368 | +0.98% | -40.09% |
| `expresion_unidad` | 2.392 | 2.393 | 4.841 | +0.04% | -50.57% |
| `metodo_unidad` | 4.487 | 4.716 | 5.242 | +5.10% | -10.04% |
| `polimorfico` | 8.089 | 8.413 | 5.523 | +4.00% | +52.33% |
| `clases` | 5.903 | 6.144 | 5.260 | +4.08% | +16.80% |
| `alternancia` | 7.928 | 8.295 | 5.403 | +4.63% | +53.53% |
| `inclusiones` | 8.798 | 8.891 | 8.098 | +1.05% | +9.79% |
| `closure_directa` | 9.517 | 9.862 | 5.561 | +3.63% | +77.36% |
| `packed_unidad` | 5.071 | 5.265 | 5.395 | +2.83% | -2.40% |
| `mixed_unidad` | 5.348 | 5.550 | 5.429 | +3.54% | +2.82% |

### 95th percentile / Percentil 95

| CLI load / Carga | R105 (ms) | R106 (ms) | PHP 8.4.27 (ms) |
|---|---:|---:|---:|
| `control` | 2.640 | 2.366 | 6.199 |
| `suma` | 6.630 | 6.572 | 6.640 |
| `funcion` | 4.950 | 5.048 | 7.298 |
| `propiedad` | 6.829 | 7.577 | 7.771 |
| `array` | 6.787 | 7.016 | 6.452 |
| `anidada` | 4.160 | 4.211 | 6.600 |
| `compuesta` | 6.534 | 6.541 | 7.078 |
| `referencia` | 4.206 | 4.254 | 6.182 |
| `expresion_unidad` | 3.241 | 3.333 | 5.654 |
| `metodo_unidad` | 5.390 | 5.563 | 6.019 |
| `polimorfico` | 8.895 | 9.358 | 6.354 |
| `clases` | 6.944 | 7.134 | 6.206 |
| `alternancia` | 8.781 | 9.180 | 6.305 |
| `inclusiones` | 9.682 | 9.720 | 8.798 |
| `closure_directa` | 10.443 | 10.807 | 6.314 |
| `packed_unidad` | 6.036 | 6.004 | 6.277 |
| `mixed_unidad` | 6.213 | 6.469 | 6.362 |

In the lab, the benchmark evidence includes raw samples, A/A controls and peak RSS.

La evidencia del laboratorio conserva muestras, controles A/A y picos de RSS.

Release CLI SHA-256 / SHA-256 de la CLI Release `3501f7ad014769ebaeea100c7a7565bb530c424632496223eede0850e08d1a45`.
