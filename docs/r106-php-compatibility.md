# R106 · Compatibility checkpoints / Avances de compatibilidad

Base R105 `1df7a98` · R106 `609a747`

## English

**3,629 of 4,920 PHPT pass (73.76%).** R106 adds 183 cases so far. All 3,446 R105 passes were retained by identity and array mode. The 80% goal requires 3,936 passes. 307 remain.

Hooks run when iteration or get_object_vars reads a property. The iteration cursor also preserves property references. Inherited hooks check type variance and parent hook calls bind named arguments. Indirect variable access resolves computed names in the active frame. Computed class constant names follow class and expression evaluation order. Object-backed ArrayIterator preserves live typed property references. Compound generator expressions resume in order and preserve method scope. Ineffective global imports report their compile-time warning. Static properties check initialization, typed writes and aliases. Array walking updates live object fields, and generator traces retain the foreach call site. Coalescing assignment evaluates member names and offset expressions once. The unit runtime implements byte-oriented strtok and similar_text, mutable array cursors, and tick callbacks. Anonymous classes preserve lexical names and identity. SplObjectStorage serializes and restores its ordered payload with object identity intact. Native exception constructors validate arguments and honor property hooks. Foreach reference targets retain their binding rules, enum uniqueness keeps object identity, and streams can seek and read payloads at the compiler halt offset. Trait properties check compatible declarations before merging. MultipleIterator traverses generators together and direct assertions accept named arguments. Trait method composition resolves precedence, aliases, final methods and abstract obligations. Argument introspection reads live parameter values, and enum cases materialize when accessed. String offsets distinguish byte writes, invalid references and quiet reads. Throwable rendering converts the live message and handles exceptions raised by custom formatting. WeakMap validates object keys and supports live ordered iteration and indirect modification. SplObjectStorage keeps insertion order across serialization. Array callbacks validate arguments before iteration and filtering can pass values, keys or both. Compound append preserves ArrayAccess read and write order. The native ord contract preserves PHP error handling. Property writes evaluate names and operands in order and raise catchable PHP errors for invalid receivers. Array write paths can allocate nested append slots and preserve object identity through indexed receivers. Callable diagnostics use PHP's union and intersection ordering, and trait methods report their installed class. Literal parameter defaults are validated at declaration time. Nested property writes retain the receiver and member names across operand evaluation. R106 still passes all 72 framework observations. The Release Rust suite passed 2781 tests.

## Español

**3629 de 4920 PHPT aprobados (73.76 %).** R106 suma 183 casos y conserva los 3446 de R105 por identidad y modo de arrays. Faltan 307 para los 3936 del 80 %.

Los hooks se ejecutan al leer propiedades con foreach y get_object_vars. El cursor conserva las referencias a propiedades. Los hooks heredados comprueban la varianza de tipos y las llamadas al padre enlazan argumentos nombrados. El acceso indirecto resuelve los nombres calculados en el ámbito activo. Las constantes de clase con nombre calculado respetan el orden de evaluación. ArrayIterator conserva las referencias vivas de propiedades tipadas al recorrer objetos. Las expresiones compuestas de generadores conservan el orden al reanudarse y el ámbito del método. Las importaciones globales redundantes emiten su aviso durante la compilación. Las propiedades estáticas comprueban su inicialización, sus asignaciones tipadas y sus referencias. array_walk modifica campos vivos de objetos y las trazas de generadores conservan la ubicación del foreach. La asignación con ??= evalúa una sola vez los nombres de miembros y los índices. El motor de unidades implementa strtok y similar_text sobre bytes, cursores mutables de arrays y callbacks de ticks. Las clases anónimas conservan su nombre léxico e identidad. SplObjectStorage serializa y restaura sus entradas en orden y conserva la identidad de los objetos. Los constructores de excepciones validan sus argumentos y respetan los hooks de propiedades. Foreach aplica las reglas de enlace por referencia, la deduplicación de enums conserva su identidad y los streams permiten leer desde la posición de cierre del compilador. Las propiedades de traits comprueban si sus declaraciones son compatibles antes de combinarlas. MultipleIterator recorre generadores juntos y assert admite argumentos nombrados. La composición de métodos de traits resuelve precedencia, alias, métodos finales y obligaciones abstractas. La introspección lee los valores actuales de los parámetros y los casos de enum se materializan cuando se accede a ellos. Los índices de strings distinguen escrituras por byte, referencias inválidas y lecturas silenciosas. Al mostrar excepciones se convierte el mensaje actual y se procesan los errores que surjan durante el formato. WeakMap valida claves de objeto y permite iteración ordenada con cambios en curso y modificaciones indirectas. SplObjectStorage conserva el orden de inserción al serializar. Las funciones de arrays validan el callback antes de recorrerlos y el filtrado puede pasar valores, claves o ambos. Las asignaciones compuestas al anexar respetan el orden de lectura y escritura de ArrayAccess. Ord conserva el manejo de errores de PHP. Las escrituras de propiedades evalúan sus nombres y operandos en orden y emiten errores de PHP capturables si el receptor es inválido. Las rutas de arrays pueden anexar índices anidados y conservan la identidad del objeto al acceder por índice. Los diagnósticos de llamadas usan el orden de uniones e intersecciones de PHP y los métodos de traits identifican la clase que los incorpora. Los valores literales predeterminados se comprueban al declarar la función. Las escrituras en propiedades anidadas conservan el receptor y los nombres durante la evaluación de operandos. Pasaron las 72 comprobaciones de frameworks y 2781 pruebas en Rust Release.

## Execution time / Tiempo de ejecución

The table reports median elapsed milliseconds for fresh CLI processes. Each load uses 48 samples per engine, checks output and applies a 5% A/A threshold on R105. Positive deltas indicate longer times.

La tabla muestra la mediana en milisegundos por proceso nuevo. Cada carga usa 48 muestras por motor, verifica la salida y aplica un umbral A/A del 5 % sobre R105. Las diferencias positivas indican mayor tiempo.

| CLI load / Carga | R105 | R106 | PHP 8.4.27 | R106 vs R105 | R106 vs PHP |
|---|---:|---:|---:|---:|---:|
| `control` | 3.088 | 3.206 | 7.717 | +3.83% | -58.46% |
| `suma` | 6.764 | 6.846 | 8.560 | +1.22% | -20.02% |
| `funcion` | 5.310 | 5.315 | 8.073 | +0.10% | -34.16% |
| `propiedad` | 6.082 | 6.091 | 7.930 | +0.14% | -23.19% |
| `array` | 7.156 | 7.483 | 8.052 | +4.58% | -7.06% |
| `anidada` | 4.444 | 4.484 | 8.387 | +0.91% | -46.53% |
| `compuesta` | 6.745 | 6.963 | 8.471 | +3.23% | -17.81% |
| `referencia` | 4.465 | 4.433 | 8.179 | -0.70% | -45.80% |
| `expresion_unidad` | 3.626 | 3.605 | 8.076 | -0.58% | -55.36% |
| `metodo_unidad` | 5.777 | 6.131 | 7.976 | +6.13% | -23.13% |
| `polimorfico` | 9.501 | 9.910 | 7.914 | +4.30% | +25.22% |
| `clases` | 7.326 | 7.475 | 7.826 | +2.04% | -4.48% |
| `alternancia` | 9.574 | 10.002 | 7.808 | +4.47% | +28.10% |
| `inclusiones` | 9.957 | 10.146 | 11.136 | +1.90% | -8.89% |
| `closure_directa` | 10.820 | 11.544 | 7.906 | +6.70% | +46.02% |
| `packed_unidad` | 6.252 | 6.394 | 7.939 | +2.74% | -20.01% |
| `mixed_unidad` | 6.587 | 6.783 | 7.990 | +3.78% | -16.07% |

### 95th percentile / Percentil 95

| CLI load / Carga | R105 (ms) | R106 (ms) | PHP 8.4.27 (ms) |
|---|---:|---:|---:|
| `control` | 4.205 | 3.777 | 10.480 |
| `suma` | 7.655 | 7.799 | 11.228 |
| `funcion` | 5.792 | 5.990 | 11.225 |
| `propiedad` | 6.904 | 6.999 | 11.911 |
| `array` | 8.233 | 8.385 | 10.997 |
| `anidada` | 5.146 | 5.574 | 11.174 |
| `compuesta` | 7.974 | 8.112 | 11.989 |
| `referencia` | 5.657 | 5.296 | 10.977 |
| `expresion_unidad` | 4.911 | 4.822 | 10.094 |
| `metodo_unidad` | 6.953 | 7.381 | 10.281 |
| `polimorfico` | 10.557 | 11.459 | 10.716 |
| `clases` | 8.069 | 8.193 | 10.411 |
| `alternancia` | 10.522 | 11.395 | 10.271 |
| `inclusiones` | 11.373 | 11.494 | 13.455 |
| `closure_directa` | 11.991 | 13.067 | 10.611 |
| `packed_unidad` | 7.459 | 7.299 | 10.275 |
| `mixed_unidad` | 7.393 | 7.748 | 10.269 |

In the lab, the benchmark evidence includes raw samples, A/A controls and peak RSS.

La evidencia del laboratorio conserva muestras, controles A/A y picos de RSS.

Release CLI SHA-256 / SHA-256 de la CLI Release `f2623f21cff1e7e0b24fe8cb54a6b738a58fef686b04f0ad9deec44614cdb8dd`.
