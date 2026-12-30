# R106 · Compatibility checkpoints / Avances de compatibilidad

Base R105 `1df7a98` · R106 `54ed67e`

## English

**3,600 of 4,920 PHPT pass (73.17%).** R106 adds 154 cases so far. All 3,446 R105 passes were retained by identity and array mode. The 80% goal requires 3,936 passes. 336 remain.

Hooks run when iteration or get_object_vars reads a property. The iteration cursor also preserves property references. Inherited hooks check type variance and parent hook calls bind named arguments. Indirect variable access resolves computed names in the active frame. Computed class constant names follow class and expression evaluation order. Object-backed ArrayIterator preserves live typed property references. Compound generator expressions resume in order and preserve method scope. Ineffective global imports report their compile-time warning. Static properties check initialization, typed writes and aliases. Array walking updates live object fields, and generator traces retain the foreach call site. Coalescing assignment evaluates member names and offset expressions once. The unit runtime implements byte-oriented strtok and similar_text, mutable array cursors, and tick callbacks. Anonymous classes preserve lexical names and identity. SplObjectStorage serializes and restores its ordered payload with object identity intact. Native exception constructors validate arguments and honor property hooks. Foreach reference targets retain their binding rules, enum uniqueness keeps object identity, and streams can seek and read payloads at the compiler halt offset. Trait properties check compatible declarations before merging. MultipleIterator traverses generators together and direct assertions accept named arguments. Trait method composition resolves precedence, aliases, final methods and abstract obligations. Argument introspection reads live parameter values, and enum cases materialize when accessed. String offsets distinguish byte writes, invalid references and quiet reads. Throwable rendering converts the live message and handles exceptions raised by custom formatting. R106 still passes all 72 framework observations. The Release Rust suite passed 2781 tests.

## Español

**3600 de 4920 PHPT aprobados (73.17 %).** R106 suma 154 casos y conserva los 3446 de R105 por identidad y modo de arrays. Faltan 336 para los 3936 del 80 %.

Los hooks se ejecutan al leer propiedades con foreach y get_object_vars. El cursor conserva las referencias a propiedades. Los hooks heredados comprueban la varianza de tipos y las llamadas al padre enlazan argumentos nombrados. El acceso indirecto resuelve los nombres calculados en el ámbito activo. Las constantes de clase con nombre calculado respetan el orden de evaluación. ArrayIterator conserva las referencias vivas de propiedades tipadas al recorrer objetos. Las expresiones compuestas de generadores conservan el orden al reanudarse y el ámbito del método. Las importaciones globales redundantes emiten su aviso durante la compilación. Las propiedades estáticas comprueban su inicialización, sus asignaciones tipadas y sus referencias. array_walk modifica campos vivos de objetos y las trazas de generadores conservan la ubicación del foreach. La asignación con ??= evalúa una sola vez los nombres de miembros y los índices. El motor de unidades implementa strtok y similar_text sobre bytes, cursores mutables de arrays y callbacks de ticks. Las clases anónimas conservan su nombre léxico e identidad. SplObjectStorage serializa y restaura sus entradas en orden y conserva la identidad de los objetos. Los constructores de excepciones validan sus argumentos y respetan los hooks de propiedades. Foreach aplica las reglas de enlace por referencia, la deduplicación de enums conserva su identidad y los streams permiten leer desde la posición de cierre del compilador. Las propiedades de traits comprueban si sus declaraciones son compatibles antes de combinarlas. MultipleIterator recorre generadores juntos y assert admite argumentos nombrados. La composición de métodos de traits resuelve precedencia, alias, métodos finales y obligaciones abstractas. La introspección lee los valores actuales de los parámetros y los casos de enum se materializan cuando se accede a ellos. Los índices de strings distinguen escrituras por byte, referencias inválidas y lecturas silenciosas. Al mostrar excepciones se convierte el mensaje actual y se procesan los errores que surjan durante el formato. Pasaron las 72 comprobaciones de frameworks y 2781 pruebas en Rust Release.

## Execution time / Tiempo de ejecución

The table reports median elapsed milliseconds for fresh CLI processes. Each load uses 48 samples per engine, checks output and applies a 5% A/A threshold on R105. Positive deltas indicate longer times.

La tabla muestra la mediana en milisegundos por proceso nuevo. Cada carga usa 48 muestras por motor, verifica la salida y aplica un umbral A/A del 5 % sobre R105. Las diferencias positivas indican mayor tiempo.

| CLI load / Carga | R105 | R106 | PHP 8.4.27 | R106 vs R105 | R106 vs PHP |
|---|---:|---:|---:|---:|---:|
| `control` | 1.930 | 1.967 | 5.577 | +1.92% | -64.74% |
| `suma` | 5.824 | 5.713 | 6.249 | -1.91% | -8.57% |
| `funcion` | 4.370 | 4.431 | 6.451 | +1.39% | -31.32% |
| `propiedad` | 5.172 | 5.277 | 6.090 | +2.03% | -13.35% |
| `array` | 6.231 | 6.171 | 5.933 | -0.97% | +4.00% |
| `anidada` | 3.312 | 3.447 | 6.171 | +4.08% | -44.14% |
| `compuesta` | 5.776 | 5.827 | 6.670 | +0.89% | -12.64% |
| `referencia` | 3.273 | 3.428 | 5.989 | +4.75% | -42.76% |
| `expresion_unidad` | 2.519 | 2.671 | 5.661 | +6.02% | -52.83% |
| `metodo_unidad` | 4.712 | 5.017 | 5.763 | +6.47% | -12.94% |
| `polimorfico` | 8.510 | 8.973 | 6.088 | +5.45% | +47.38% |
| `clases` | 6.323 | 6.797 | 6.186 | +7.50% | +9.87% |
| `alternancia` | 8.399 | 9.029 | 6.401 | +7.50% | +41.06% |
| `inclusiones` | 9.081 | 9.070 | 8.644 | -0.12% | +4.92% |
| `closure_directa` | 10.951 | 11.718 | 6.945 | +7.01% | +68.73% |
| `packed_unidad` | 5.342 | 5.456 | 6.060 | +2.44% | -7.10% |
| `mixed_unidad` | 5.592 | 5.684 | 6.035 | +1.64% | +0.26% |

### 95th percentile / Percentil 95

| CLI load / Carga | R105 (ms) | R106 (ms) | PHP 8.4.27 (ms) |
|---|---:|---:|---:|
| `control` | 2.774 | 2.739 | 7.577 |
| `suma` | 6.953 | 7.540 | 8.471 |
| `funcion` | 5.096 | 5.496 | 8.978 |
| `propiedad` | 6.162 | 6.168 | 8.453 |
| `array` | 8.154 | 6.860 | 7.757 |
| `anidada` | 4.314 | 4.233 | 8.719 |
| `compuesta` | 6.826 | 7.198 | 8.787 |
| `referencia` | 4.063 | 4.974 | 8.627 |
| `expresion_unidad` | 3.506 | 3.537 | 6.968 |
| `metodo_unidad` | 5.666 | 6.841 | 8.149 |
| `polimorfico` | 9.891 | 10.467 | 7.892 |
| `clases` | 7.173 | 8.029 | 8.323 |
| `alternancia` | 10.092 | 10.380 | 8.460 |
| `inclusiones` | 10.156 | 9.990 | 10.401 |
| `closure_directa` | 12.386 | 14.173 | 9.428 |
| `packed_unidad` | 6.122 | 6.368 | 8.065 |
| `mixed_unidad` | 6.784 | 6.587 | 7.876 |

In the lab, the benchmark evidence includes raw samples, A/A controls and peak RSS.

La evidencia del laboratorio conserva muestras, controles A/A y picos de RSS.

Release CLI SHA-256 / SHA-256 de la CLI Release `af6f4b9e4fd4f091922ee1d04aeeaf58fe07e9f72662a9d91002234650bf217a`.
