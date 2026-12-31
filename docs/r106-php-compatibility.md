# R106 · Compatibility checkpoints / Avances de compatibilidad

Base R105 `1df7a98` · R106 `97e89f5`

## English

**3,640 of 4,920 PHPT pass (73.98%).** R106 adds 194 cases so far. All 3,446 R105 passes were retained by identity and array mode. The 80% goal requires 3,936 passes. 296 remain.

Hooks run when iteration or get_object_vars reads a property. The iteration cursor also preserves property references. Inherited hooks check type variance and parent hook calls bind named arguments. Indirect variable access resolves computed names in the active frame. Computed class constant names follow class and expression evaluation order. Object-backed ArrayIterator preserves live typed property references. Compound generator expressions resume in order and preserve method scope. Ineffective global imports report their compile-time warning. Static properties check initialization, typed writes and aliases. Array walking updates live object fields, and generator traces retain the foreach call site. Coalescing assignment evaluates member names and offset expressions once. The unit runtime implements byte-oriented strtok and similar_text, mutable array cursors, and tick callbacks. Anonymous classes preserve lexical names and identity. SplObjectStorage serializes and restores its ordered payload with object identity intact. Native exception constructors validate arguments and honor property hooks. Foreach reference targets retain their binding rules, enum uniqueness keeps object identity, and streams can seek and read payloads at the compiler halt offset. Trait properties check compatible declarations before merging. MultipleIterator traverses generators together and direct assertions accept named arguments. Trait method composition resolves precedence, aliases, final methods and abstract obligations. Argument introspection reads live parameter values, and enum cases materialize when accessed. String offsets distinguish byte writes, invalid references and quiet reads. Throwable rendering converts the live message and handles exceptions raised by custom formatting. WeakMap validates object keys and supports live ordered iteration and indirect modification. SplObjectStorage keeps insertion order across serialization. Array callbacks validate arguments before iteration and filtering can pass values, keys or both. Compound append preserves ArrayAccess read and write order. The native ord contract preserves PHP error handling. Property writes evaluate names and operands in order and raise catchable PHP errors for invalid receivers. Array write paths can allocate nested append slots and preserve object identity through indexed receivers. Callable diagnostics use PHP's union and intersection ordering, and trait methods report their installed class. Literal parameter defaults are validated at declaration time. Nested property writes retain the receiver and member names across operand evaluation. By-reference calls evaluate unbindable arguments before raising PHP errors. Computed property names use PHP string conversion, and nested append can traverse an ArrayAccess offset returned by reference. R106 still passes all 72 framework observations. The Release Rust suite passed 2781 tests.

## Español

**3640 de 4920 PHPT aprobados (73.98 %).** R106 suma 194 casos y conserva los 3446 de R105 por identidad y modo de arrays. Faltan 296 para los 3936 del 80 %.

Los hooks se ejecutan al leer propiedades con foreach y get_object_vars. El cursor conserva las referencias a propiedades. Los hooks heredados comprueban la varianza de tipos y las llamadas al padre enlazan argumentos nombrados. El acceso indirecto resuelve los nombres calculados en el ámbito activo. Las constantes de clase con nombre calculado respetan el orden de evaluación. ArrayIterator conserva las referencias vivas de propiedades tipadas al recorrer objetos. Las expresiones compuestas de generadores conservan el orden al reanudarse y el ámbito del método. Las importaciones globales redundantes emiten su aviso durante la compilación. Las propiedades estáticas comprueban su inicialización, sus asignaciones tipadas y sus referencias. array_walk modifica campos vivos de objetos y las trazas de generadores conservan la ubicación del foreach. La asignación con ??= evalúa una sola vez los nombres de miembros y los índices. El motor de unidades implementa strtok y similar_text sobre bytes, cursores mutables de arrays y callbacks de ticks. Las clases anónimas conservan su nombre léxico e identidad. SplObjectStorage serializa y restaura sus entradas en orden y conserva la identidad de los objetos. Los constructores de excepciones validan sus argumentos y respetan los hooks de propiedades. Foreach aplica las reglas de enlace por referencia, la deduplicación de enums conserva su identidad y los streams permiten leer desde la posición de cierre del compilador. Las propiedades de traits comprueban si sus declaraciones son compatibles antes de combinarlas. MultipleIterator recorre generadores juntos y assert admite argumentos nombrados. La composición de métodos de traits resuelve precedencia, alias, métodos finales y obligaciones abstractas. La introspección lee los valores actuales de los parámetros y los casos de enum se materializan cuando se accede a ellos. Los índices de strings distinguen escrituras por byte, referencias inválidas y lecturas silenciosas. Al mostrar excepciones se convierte el mensaje actual y se procesan los errores que surjan durante el formato. WeakMap valida claves de objeto y permite iteración ordenada con cambios en curso y modificaciones indirectas. SplObjectStorage conserva el orden de inserción al serializar. Las funciones de arrays validan el callback antes de recorrerlos y el filtrado puede pasar valores, claves o ambos. Las asignaciones compuestas al anexar respetan el orden de lectura y escritura de ArrayAccess. Ord conserva el manejo de errores de PHP. Las escrituras de propiedades evalúan sus nombres y operandos en orden y emiten errores de PHP capturables si el receptor es inválido. Las rutas de arrays pueden anexar índices anidados y conservan la identidad del objeto al acceder por índice. Los diagnósticos de llamadas usan el orden de uniones e intersecciones de PHP y los métodos de traits identifican la clase que los incorpora. Los valores literales predeterminados se comprueban al declarar la función. Las escrituras en propiedades anidadas conservan el receptor y los nombres durante la evaluación de operandos. Las llamadas por referencia evalúan los argumentos que no se pueden enlazar antes de emitir el error de PHP. Los nombres calculados de propiedades usan la conversión a string de PHP y las escrituras anidadas pueden anexar a un índice que ArrayAccess devuelve por referencia. Pasaron las 72 comprobaciones de frameworks y 2781 pruebas en Rust Release.

## Execution time / Tiempo de ejecución

The table reports median elapsed milliseconds for fresh CLI processes. Each load uses 48 samples per engine, checks output and applies a 5% A/A threshold on R105. Positive deltas indicate longer times.

La tabla muestra la mediana en milisegundos por proceso nuevo. Cada carga usa 48 muestras por motor, verifica la salida y aplica un umbral A/A del 5 % sobre R105. Las diferencias positivas indican mayor tiempo.

| CLI load / Carga | R105 | R106 | PHP 8.4.27 | R106 vs R105 | R106 vs PHP |
|---|---:|---:|---:|---:|---:|
| `control` | 2.249 | 1.928 | 5.207 | -14.27% | -62.96% |
| `suma` | 5.820 | 5.877 | 6.191 | +0.97% | -5.07% |
| `funcion` | 4.016 | 4.266 | 5.915 | +6.21% | -27.89% |
| `propiedad` | 4.960 | 4.691 | 5.264 | -5.43% | -10.89% |
| `array` | 5.872 | 6.130 | 5.918 | +4.39% | +3.58% |
| `anidada` | 3.098 | 3.121 | 5.169 | +0.74% | -39.62% |
| `compuesta` | 5.709 | 5.850 | 6.324 | +2.46% | -7.50% |
| `referencia` | 3.099 | 3.104 | 5.062 | +0.15% | -38.68% |
| `expresion_unidad` | 2.332 | 2.380 | 4.801 | +2.06% | -50.42% |
| `metodo_unidad` | 4.261 | 4.594 | 5.064 | +7.82% | -9.29% |
| `polimorfico` | 7.963 | 8.893 | 5.470 | +11.67% | +62.56% |
| `clases` | 5.566 | 6.130 | 5.137 | +10.13% | +19.34% |
| `alternancia` | 7.931 | 8.819 | 5.826 | +11.19% | +51.36% |
| `inclusiones` | 8.266 | 8.482 | 7.063 | +2.61% | +20.08% |
| `closure_directa` | 10.371 | 11.015 | 8.021 | +6.21% | +37.32% |
| `packed_unidad` | 4.876 | 5.036 | 5.156 | +4.30% | -2.95% |
| `mixed_unidad` | 5.716 | 5.905 | 5.777 | +2.27% | +0.44% |

### 95th percentile / Percentil 95

| CLI load / Carga | R105 (ms) | R106 (ms) | PHP 8.4.27 (ms) |
|---|---:|---:|---:|
| `control` | 2.686 | 2.735 | 5.995 |
| `suma` | 6.598 | 6.392 | 6.874 |
| `funcion` | 4.926 | 4.887 | 6.373 |
| `propiedad` | 5.876 | 6.027 | 8.022 |
| `array` | 6.925 | 6.908 | 6.662 |
| `anidada` | 4.084 | 4.054 | 6.099 |
| `compuesta` | 6.453 | 6.586 | 7.130 |
| `referencia` | 4.109 | 4.094 | 5.942 |
| `expresion_unidad` | 3.337 | 3.382 | 5.645 |
| `metodo_unidad` | 5.169 | 5.610 | 5.853 |
| `polimorfico` | 8.941 | 9.327 | 6.159 |
| `clases` | 6.693 | 6.830 | 6.009 |
| `alternancia` | 8.820 | 9.363 | 6.622 |
| `inclusiones` | 9.304 | 9.475 | 7.970 |
| `closure_directa` | 11.067 | 11.509 | 8.334 |
| `packed_unidad` | 5.805 | 6.032 | 6.585 |
| `mixed_unidad` | 6.264 | 6.274 | 6.215 |

In the lab, the benchmark evidence includes raw samples, A/A controls and peak RSS.

La evidencia del laboratorio conserva muestras, controles A/A y picos de RSS.

Release CLI SHA-256 / SHA-256 de la CLI Release `2d3c47b6ce2ee2a308074d09b86cba6385d8944467bf42df7303696ca19894f8`.
