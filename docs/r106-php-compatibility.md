# R106 · Compatibility checkpoints / Avances de compatibilidad

Base R105 `1df7a98` · R106 `4d58bba`

## English

**3,682 of 4,920 PHPT pass (74.84%).** R106 adds 236 cases so far. All 3,446 R105 passes were retained by identity and array mode. The 80% goal requires 3,936 passes. 254 remain.

Hooks run when iteration or get_object_vars reads a property. The iteration cursor also preserves property references. Inherited hooks check type variance and parent hook calls bind named arguments. Indirect variable access resolves computed names in the active frame. Computed class constant names follow class and expression evaluation order. Object-backed ArrayIterator preserves live typed property references. Compound generator expressions resume in order and preserve method scope. Ineffective global imports report their compile-time warning. Static properties check initialization, typed writes and aliases. Array walking updates live object fields, and generator traces retain the foreach call site. Coalescing assignment evaluates member names and offset expressions once. The unit runtime implements byte-oriented strtok and similar_text, mutable array cursors, and tick callbacks. Anonymous classes preserve lexical names and identity. SplObjectStorage serializes and restores its ordered payload with object identity intact. Native exception constructors validate arguments and honor property hooks. Foreach reference targets retain their binding rules, enum uniqueness keeps object identity, and streams can seek and read payloads at the compiler halt offset. Trait properties check compatible declarations before merging. MultipleIterator traverses generators together and direct assertions accept named arguments. Trait method composition resolves precedence, aliases, final methods and abstract obligations. Argument introspection reads live parameter values, and enum cases materialize when accessed. String offsets distinguish byte writes, invalid references and quiet reads. Throwable rendering converts the live message and handles exceptions raised by custom formatting. WeakMap validates object keys and supports live ordered iteration and indirect modification. SplObjectStorage keeps insertion order across serialization. Array callbacks validate arguments before iteration and filtering can pass values, keys or both. Compound append preserves ArrayAccess read and write order. The native ord contract preserves PHP error handling. Property writes evaluate names and operands in order and raise catchable PHP errors for invalid receivers. Array write paths can allocate nested append slots and preserve object identity through indexed receivers. Callable diagnostics use PHP's union and intersection ordering, and trait methods report their installed class. Literal parameter defaults are validated at declaration time. Nested property writes retain the receiver and member names across operand evaluation. By-reference calls evaluate unbindable arguments before raising PHP errors. Computed property names use PHP string conversion, and nested append can traverse an ArrayAccess offset returned by reference. Ordinary class constants and instance defaults retain their declaration scope until resolution. Circular constant lookups produce PHP errors and resolved values are cached. Non-instantiable declarations raise PHP errors through direct and reflective construction. Label jumps can enter a try or catch arm and retain exception handling and finally cleanup when leaving the protected region. Dynamic method callbacks preserve the selected inherited declaration, receiver identity and late static binding. Array forwarding binds named arguments and references to the resolved method. Shutdown callbacks retain the validated class scope and the live receiver when required. Protected calls use the inherited declaration for access checks, and indirect call failures report the matching PHP diagnostic. Writes to dimensions of call results evaluate the call and its keys before the right-hand side. Returned references update the original cell, and by-value arrays keep copy-on-write behavior. R106 still passes all 72 framework observations. The Release Rust suite passed 2781 tests.

## Español

**3682 de 4920 PHPT aprobados (74.84 %).** R106 suma 236 casos y conserva los 3446 de R105 por identidad y modo de arrays. Faltan 254 para los 3936 del 80 %.

Los hooks se ejecutan al leer propiedades con foreach y get_object_vars. El cursor conserva las referencias a propiedades. Los hooks heredados comprueban la varianza de tipos y las llamadas al padre enlazan argumentos nombrados. El acceso indirecto resuelve los nombres calculados en el ámbito activo. Las constantes de clase con nombre calculado respetan el orden de evaluación. ArrayIterator conserva las referencias vivas de propiedades tipadas al recorrer objetos. Las expresiones compuestas de generadores conservan el orden al reanudarse y el ámbito del método. Las importaciones globales redundantes emiten su aviso durante la compilación. Las propiedades estáticas comprueban su inicialización, sus asignaciones tipadas y sus referencias. array_walk modifica campos vivos de objetos y las trazas de generadores conservan la ubicación del foreach. La asignación con ??= evalúa una sola vez los nombres de miembros y los índices. El motor de unidades implementa strtok y similar_text sobre bytes, cursores mutables de arrays y callbacks de ticks. Las clases anónimas conservan su nombre léxico e identidad. SplObjectStorage serializa y restaura sus entradas en orden y conserva la identidad de los objetos. Los constructores de excepciones validan sus argumentos y respetan los hooks de propiedades. Foreach aplica las reglas de enlace por referencia, la deduplicación de enums conserva su identidad y los streams permiten leer desde la posición de cierre del compilador. Las propiedades de traits comprueban si sus declaraciones son compatibles antes de combinarlas. MultipleIterator recorre generadores juntos y assert admite argumentos nombrados. La composición de métodos de traits resuelve precedencia, alias, métodos finales y obligaciones abstractas. La introspección lee los valores actuales de los parámetros y los casos de enum se materializan cuando se accede a ellos. Los índices de strings distinguen escrituras por byte, referencias inválidas y lecturas silenciosas. Al mostrar excepciones se convierte el mensaje actual y se procesan los errores que surjan durante el formato. WeakMap valida claves de objeto y permite iteración ordenada con cambios en curso y modificaciones indirectas. SplObjectStorage conserva el orden de inserción al serializar. Las funciones de arrays validan el callback antes de recorrerlos y el filtrado puede pasar valores, claves o ambos. Las asignaciones compuestas al anexar respetan el orden de lectura y escritura de ArrayAccess. Ord conserva el manejo de errores de PHP. Las escrituras de propiedades evalúan sus nombres y operandos en orden y emiten errores de PHP capturables si el receptor es inválido. Las rutas de arrays pueden anexar índices anidados y conservan la identidad del objeto al acceder por índice. Los diagnósticos de llamadas usan el orden de uniones e intersecciones de PHP y los métodos de traits identifican la clase que los incorpora. Los valores literales predeterminados se comprueban al declarar la función. Las escrituras en propiedades anidadas conservan el receptor y los nombres durante la evaluación de operandos. Las llamadas por referencia evalúan los argumentos que no se pueden enlazar antes de emitir el error de PHP. Los nombres calculados de propiedades usan la conversión a string de PHP y las escrituras anidadas pueden anexar a un índice que ArrayAccess devuelve por referencia. Las constantes de clase y los valores predeterminados de instancia conservan el ámbito de declaración hasta que se resuelven. Las referencias circulares emiten errores de PHP y los valores resueltos se reutilizan. Las declaraciones que no admiten instancias emiten errores de PHP al construirlas directamente o mediante reflexión. Los saltos por etiqueta pueden entrar en try o catch y conservan el manejo de excepciones y la ejecución de finally al salir del bloque protegido. Las llamadas dinámicas conservan el método heredado elegido, la identidad del receptor y la resolución estática tardía. El reenvío desde un array vincula los argumentos nombrados y las referencias al método resuelto. Los callbacks de cierre conservan el ámbito validado y el receptor vivo cuando hace falta. Las llamadas protegidas comprueban el acceso en la declaración heredada y las llamadas indirectas emiten el diagnóstico de PHP correspondiente. Las escrituras en índices de resultados de llamadas evalúan la llamada y sus índices antes del lado derecho. Las referencias devueltas actualizan la celda original y los arrays devueltos por valor conservan la copia al escribir. Pasaron las 72 comprobaciones de frameworks y 2781 pruebas en Rust Release.

## Execution time / Tiempo de ejecución

The table reports median elapsed milliseconds for fresh CLI processes. Each load uses 48 samples per engine, checks output and applies a 5% A/A threshold on R105. Positive deltas indicate longer times.

La tabla muestra la mediana en milisegundos por proceso nuevo. Cada carga usa 48 muestras por motor, verifica la salida y aplica un umbral A/A del 5 % sobre R105. Las diferencias positivas indican mayor tiempo.

| CLI load / Carga | R105 | R106 | PHP 8.4.27 | R106 vs R105 | R106 vs PHP |
|---|---:|---:|---:|---:|---:|
| `control` | 1.953 | 1.928 | 5.581 | -1.27% | -65.45% |
| `suma` | 6.226 | 6.207 | 7.030 | -0.30% | -11.70% |
| `funcion` | 5.310 | 5.357 | 7.691 | +0.89% | -30.35% |
| `propiedad` | 5.293 | 5.297 | 6.583 | +0.09% | -19.53% |
| `array` | 6.641 | 6.586 | 6.839 | -0.84% | -3.70% |
| `anidada` | 3.531 | 3.654 | 6.685 | +3.51% | -45.34% |
| `compuesta` | 5.913 | 5.822 | 7.094 | -1.53% | -17.93% |
| `referencia` | 3.412 | 3.570 | 6.744 | +4.64% | -47.06% |
| `expresion_unidad` | 2.629 | 2.597 | 5.713 | -1.20% | -54.54% |
| `metodo_unidad` | 5.395 | 5.545 | 6.610 | +2.79% | -16.11% |
| `polimorfico` | 8.956 | 9.579 | 6.663 | +6.96% | +43.77% |
| `clases` | 6.564 | 7.054 | 6.250 | +7.48% | +12.87% |
| `alternancia` | 8.722 | 9.562 | 6.056 | +9.63% | +57.89% |
| `inclusiones` | 9.522 | 9.858 | 9.420 | +3.52% | +4.65% |
| `closure_directa` | 11.022 | 11.716 | 7.356 | +6.30% | +59.28% |
| `packed_unidad` | 5.779 | 6.012 | 7.245 | +1.55% | -14.42% |
| `mixed_unidad` | 5.808 | 6.057 | 6.522 | +2.96% | -9.13% |

### 95th percentile / Percentil 95

| CLI load / Carga | R105 (ms) | R106 (ms) | PHP 8.4.27 (ms) |
|---|---:|---:|---:|
| `control` | 3.055 | 3.051 | 9.083 |
| `suma` | 7.285 | 7.509 | 10.623 |
| `funcion` | 6.384 | 7.502 | 10.848 |
| `propiedad` | 6.437 | 6.149 | 9.016 |
| `array` | 8.301 | 8.744 | 9.993 |
| `anidada` | 4.815 | 4.549 | 9.110 |
| `compuesta` | 6.725 | 6.657 | 10.110 |
| `referencia` | 4.344 | 4.360 | 9.309 |
| `expresion_unidad` | 4.623 | 3.499 | 8.064 |
| `metodo_unidad` | 7.606 | 8.711 | 9.863 |
| `polimorfico` | 10.208 | 11.249 | 10.104 |
| `clases` | 7.911 | 9.030 | 8.840 |
| `alternancia` | 9.864 | 10.695 | 8.444 |
| `inclusiones` | 11.849 | 12.064 | 13.463 |
| `closure_directa` | 13.406 | 14.275 | 9.278 |
| `packed_unidad` | 6.872 | 7.061 | 9.393 |
| `mixed_unidad` | 6.906 | 6.888 | 8.853 |

In the lab, the benchmark evidence includes raw samples, A/A controls and peak RSS.

La evidencia del laboratorio conserva muestras, controles A/A y picos de RSS.

Release CLI SHA-256 / SHA-256 de la CLI Release `79ceb337f0029c9bbfcf549171aafe26ff627cdb02a5d7d3d377f3bc86f1ea4c`.
