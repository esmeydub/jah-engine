# R106 · Compatibility checkpoints / Avances de compatibilidad

Base R105 `1df7a98` · R106 `6b6c3c4`

## English

**3,616 of 4,920 PHPT pass (73.50%).** R106 adds 170 cases so far. All 3,446 R105 passes were retained by identity and array mode. The 80% goal requires 3,936 passes. 320 remain.

Hooks run when iteration or get_object_vars reads a property. The iteration cursor also preserves property references. Inherited hooks check type variance and parent hook calls bind named arguments. Indirect variable access resolves computed names in the active frame. Computed class constant names follow class and expression evaluation order. Object-backed ArrayIterator preserves live typed property references. Compound generator expressions resume in order and preserve method scope. Ineffective global imports report their compile-time warning. Static properties check initialization, typed writes and aliases. Array walking updates live object fields, and generator traces retain the foreach call site. Coalescing assignment evaluates member names and offset expressions once. The unit runtime implements byte-oriented strtok and similar_text, mutable array cursors, and tick callbacks. Anonymous classes preserve lexical names and identity. SplObjectStorage serializes and restores its ordered payload with object identity intact. Native exception constructors validate arguments and honor property hooks. Foreach reference targets retain their binding rules, enum uniqueness keeps object identity, and streams can seek and read payloads at the compiler halt offset. Trait properties check compatible declarations before merging. MultipleIterator traverses generators together and direct assertions accept named arguments. Trait method composition resolves precedence, aliases, final methods and abstract obligations. Argument introspection reads live parameter values, and enum cases materialize when accessed. String offsets distinguish byte writes, invalid references and quiet reads. Throwable rendering converts the live message and handles exceptions raised by custom formatting. WeakMap validates object keys and supports live ordered iteration and indirect modification. SplObjectStorage keeps insertion order across serialization. Array callbacks validate arguments before iteration and filtering can pass values, keys or both. Compound append preserves ArrayAccess read and write order. The native ord contract preserves PHP error handling. R106 still passes all 72 framework observations. The Release Rust suite passed 2781 tests.

## Español

**3616 de 4920 PHPT aprobados (73.50 %).** R106 suma 170 casos y conserva los 3446 de R105 por identidad y modo de arrays. Faltan 320 para los 3936 del 80 %.

Los hooks se ejecutan al leer propiedades con foreach y get_object_vars. El cursor conserva las referencias a propiedades. Los hooks heredados comprueban la varianza de tipos y las llamadas al padre enlazan argumentos nombrados. El acceso indirecto resuelve los nombres calculados en el ámbito activo. Las constantes de clase con nombre calculado respetan el orden de evaluación. ArrayIterator conserva las referencias vivas de propiedades tipadas al recorrer objetos. Las expresiones compuestas de generadores conservan el orden al reanudarse y el ámbito del método. Las importaciones globales redundantes emiten su aviso durante la compilación. Las propiedades estáticas comprueban su inicialización, sus asignaciones tipadas y sus referencias. array_walk modifica campos vivos de objetos y las trazas de generadores conservan la ubicación del foreach. La asignación con ??= evalúa una sola vez los nombres de miembros y los índices. El motor de unidades implementa strtok y similar_text sobre bytes, cursores mutables de arrays y callbacks de ticks. Las clases anónimas conservan su nombre léxico e identidad. SplObjectStorage serializa y restaura sus entradas en orden y conserva la identidad de los objetos. Los constructores de excepciones validan sus argumentos y respetan los hooks de propiedades. Foreach aplica las reglas de enlace por referencia, la deduplicación de enums conserva su identidad y los streams permiten leer desde la posición de cierre del compilador. Las propiedades de traits comprueban si sus declaraciones son compatibles antes de combinarlas. MultipleIterator recorre generadores juntos y assert admite argumentos nombrados. La composición de métodos de traits resuelve precedencia, alias, métodos finales y obligaciones abstractas. La introspección lee los valores actuales de los parámetros y los casos de enum se materializan cuando se accede a ellos. Los índices de strings distinguen escrituras por byte, referencias inválidas y lecturas silenciosas. Al mostrar excepciones se convierte el mensaje actual y se procesan los errores que surjan durante el formato. WeakMap valida claves de objeto y permite iteración ordenada con cambios en curso y modificaciones indirectas. SplObjectStorage conserva el orden de inserción al serializar. Las funciones de arrays validan el callback antes de recorrerlos y el filtrado puede pasar valores, claves o ambos. Las asignaciones compuestas al anexar respetan el orden de lectura y escritura de ArrayAccess. Ord conserva el manejo de errores de PHP. Pasaron las 72 comprobaciones de frameworks y 2781 pruebas en Rust Release.

## Execution time / Tiempo de ejecución

The table reports median elapsed milliseconds for fresh CLI processes. Each load uses 48 samples per engine, checks output and applies a 5% A/A threshold on R105. Positive deltas indicate longer times.

La tabla muestra la mediana en milisegundos por proceso nuevo. Cada carga usa 48 muestras por motor, verifica la salida y aplica un umbral A/A del 5 % sobre R105. Las diferencias positivas indican mayor tiempo.

| CLI load / Carga | R105 | R106 | PHP 8.4.27 | R106 vs R105 | R106 vs PHP |
|---|---:|---:|---:|---:|---:|
| `control` | 1.977 | 2.072 | 5.584 | +4.80% | -62.89% |
| `suma` | 5.868 | 6.022 | 6.509 | +2.61% | -7.49% |
| `funcion` | 4.242 | 4.218 | 6.386 | -0.58% | -33.96% |
| `propiedad` | 5.104 | 5.170 | 6.293 | +1.29% | -17.84% |
| `array` | 6.106 | 6.159 | 6.295 | +0.86% | -2.15% |
| `anidada` | 3.541 | 3.559 | 6.190 | +0.50% | -42.50% |
| `compuesta` | 6.069 | 6.042 | 6.859 | -0.45% | -11.91% |
| `referencia` | 3.313 | 3.352 | 5.791 | +1.20% | -42.11% |
| `expresion_unidad` | 2.677 | 2.749 | 5.879 | +2.72% | -53.23% |
| `metodo_unidad` | 4.693 | 5.149 | 5.708 | +9.72% | -9.81% |
| `polimorfico` | 8.676 | 9.433 | 6.219 | +8.73% | +51.68% |
| `clases` | 6.097 | 6.340 | 6.406 | +3.99% | -1.03% |
| `alternancia` | 8.409 | 8.855 | 6.151 | +5.30% | +43.97% |
| `inclusiones` | 9.441 | 9.585 | 8.723 | +1.52% | +9.88% |
| `closure_directa` | 9.832 | 10.373 | 6.059 | +5.51% | +71.19% |
| `packed_unidad` | 5.350 | 5.440 | 6.012 | +3.20% | -9.24% |
| `mixed_unidad` | 5.700 | 5.809 | 5.770 | +0.95% | +1.13% |

### 95th percentile / Percentil 95

| CLI load / Carga | R105 (ms) | R106 (ms) | PHP 8.4.27 (ms) |
|---|---:|---:|---:|
| `control` | 2.861 | 3.026 | 7.040 |
| `suma` | 7.058 | 6.687 | 8.197 |
| `funcion` | 5.212 | 5.210 | 8.676 |
| `propiedad` | 6.394 | 6.131 | 9.204 |
| `array` | 6.885 | 7.094 | 8.107 |
| `anidada` | 4.481 | 4.212 | 8.141 |
| `compuesta` | 7.326 | 7.124 | 9.646 |
| `referencia` | 4.047 | 4.201 | 8.847 |
| `expresion_unidad` | 3.543 | 3.527 | 7.940 |
| `metodo_unidad` | 5.656 | 6.516 | 7.776 |
| `polimorfico` | 9.944 | 10.933 | 8.354 |
| `clases` | 7.315 | 7.101 | 8.656 |
| `alternancia` | 9.534 | 9.803 | 8.483 |
| `inclusiones` | 13.348 | 13.280 | 12.655 |
| `closure_directa` | 10.929 | 11.328 | 8.358 |
| `packed_unidad` | 6.278 | 6.555 | 8.463 |
| `mixed_unidad` | 6.611 | 6.820 | 8.504 |

In the lab, the benchmark evidence includes raw samples, A/A controls and peak RSS.

La evidencia del laboratorio conserva muestras, controles A/A y picos de RSS.

Release CLI SHA-256 / SHA-256 de la CLI Release `9c42591875aa2e365cb3db9d93b88db21e6e7c77c11f4e123d552c1e1f36ffd5`.
