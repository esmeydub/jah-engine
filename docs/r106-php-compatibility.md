# R106 · Compatibility checkpoints / Avances de compatibilidad

Base R105 `1df7a98` · R106 `425afac`

## English

**3,691 of 4,920 PHPT pass (75.02%).** R106 adds 245 cases so far. All 3,446 R105 passes were retained by identity and array mode. The 80% goal requires 3,936 passes. 245 remain.

Hooks run when iteration or get_object_vars reads a property. The iteration cursor also preserves property references. Inherited hooks check type variance and parent hook calls bind named arguments. Indirect variable access resolves computed names in the active frame. Computed class constant names follow class and expression evaluation order. Object-backed ArrayIterator preserves live typed property references. Compound generator expressions resume in order and preserve method scope. Ineffective global imports report their compile-time warning. Static properties check initialization, typed writes and aliases. Array walking updates live object fields, and generator traces retain the foreach call site. Coalescing assignment evaluates member names and offset expressions once. The unit runtime implements byte-oriented strtok and similar_text, mutable array cursors, and tick callbacks. Anonymous classes preserve lexical names and identity. SplObjectStorage serializes and restores its ordered payload with object identity intact. Native exception constructors validate arguments and honor property hooks. Foreach reference targets retain their binding rules, enum uniqueness keeps object identity, and streams can seek and read payloads at the compiler halt offset. Trait properties check compatible declarations before merging. MultipleIterator traverses generators together and direct assertions accept named arguments. Trait method composition resolves precedence, aliases, final methods and abstract obligations. Argument introspection reads live parameter values, and enum cases materialize when accessed. String offsets distinguish byte writes, invalid references and quiet reads. Throwable rendering converts the live message and handles exceptions raised by custom formatting. WeakMap validates object keys and supports live ordered iteration and indirect modification. SplObjectStorage keeps insertion order across serialization. Array callbacks validate arguments before iteration and filtering can pass values, keys or both. Compound append preserves ArrayAccess read and write order. The native ord contract preserves PHP error handling. Property writes evaluate names and operands in order and raise catchable PHP errors for invalid receivers. Array write paths can allocate nested append slots and preserve object identity through indexed receivers. Callable diagnostics use PHP's union and intersection ordering, and trait methods report their installed class. Literal parameter defaults are validated at declaration time. Nested property writes retain the receiver and member names across operand evaluation. By-reference calls evaluate unbindable arguments before raising PHP errors. Computed property names use PHP string conversion, and nested append can traverse an ArrayAccess offset returned by reference. Ordinary class constants and instance defaults retain their declaration scope until resolution. Circular constant lookups produce PHP errors and resolved values are cached. Non-instantiable declarations raise PHP errors through direct and reflective construction. Label jumps can enter a try or catch arm and retain exception handling and finally cleanup when leaving the protected region. Dynamic method callbacks preserve the selected inherited declaration, receiver identity and late static binding. Array forwarding binds named arguments and references to the resolved method. Shutdown callbacks retain the validated class scope and the live receiver when required. Protected calls use the inherited declaration for access checks, and indirect call failures report the matching PHP diagnostic. Writes to dimensions of call results evaluate the call and its keys before the right-hand side. Returned references update the original cell, and by-value arrays keep copy-on-write behavior. Reference returns bind static properties directly. A call result used as a reference argument evaluates its index before binding the selected cell, preserving aliases when the call returns by reference. Coalescing, compound assignment and increment operations evaluate call results and index expressions once, including overloaded offsets. Scoped class literals resolve at runtime in closures and report catchable scope errors. Reference arguments reject dimensions of temporary constants with the matching PHP diagnostic. R106 still passes all 72 framework observations. The Release Rust suite passed 2781 tests.

## Español

**3691 de 4920 PHPT aprobados (75.02 %).** R106 suma 245 casos y conserva los 3446 de R105 por identidad y modo de arrays. Faltan 245 para los 3936 del 80 %.

Los hooks se ejecutan al leer propiedades con foreach y get_object_vars. El cursor conserva las referencias a propiedades. Los hooks heredados comprueban la varianza de tipos y las llamadas al padre enlazan argumentos nombrados. El acceso indirecto resuelve los nombres calculados en el ámbito activo. Las constantes de clase con nombre calculado respetan el orden de evaluación. ArrayIterator conserva las referencias vivas de propiedades tipadas al recorrer objetos. Las expresiones compuestas de generadores conservan el orden al reanudarse y el ámbito del método. Las importaciones globales redundantes emiten su aviso durante la compilación. Las propiedades estáticas comprueban su inicialización, sus asignaciones tipadas y sus referencias. array_walk modifica campos vivos de objetos y las trazas de generadores conservan la ubicación del foreach. La asignación con ??= evalúa una sola vez los nombres de miembros y los índices. El motor de unidades implementa strtok y similar_text sobre bytes, cursores mutables de arrays y callbacks de ticks. Las clases anónimas conservan su nombre léxico e identidad. SplObjectStorage serializa y restaura sus entradas en orden y conserva la identidad de los objetos. Los constructores de excepciones validan sus argumentos y respetan los hooks de propiedades. Foreach aplica las reglas de enlace por referencia, la deduplicación de enums conserva su identidad y los streams permiten leer desde la posición de cierre del compilador. Las propiedades de traits comprueban si sus declaraciones son compatibles antes de combinarlas. MultipleIterator recorre generadores juntos y assert admite argumentos nombrados. La composición de métodos de traits resuelve precedencia, alias, métodos finales y obligaciones abstractas. La introspección lee los valores actuales de los parámetros y los casos de enum se materializan cuando se accede a ellos. Los índices de strings distinguen escrituras por byte, referencias inválidas y lecturas silenciosas. Al mostrar excepciones se convierte el mensaje actual y se procesan los errores que surjan durante el formato. WeakMap valida claves de objeto y permite iteración ordenada con cambios en curso y modificaciones indirectas. SplObjectStorage conserva el orden de inserción al serializar. Las funciones de arrays validan el callback antes de recorrerlos y el filtrado puede pasar valores, claves o ambos. Las asignaciones compuestas al anexar respetan el orden de lectura y escritura de ArrayAccess. Ord conserva el manejo de errores de PHP. Las escrituras de propiedades evalúan sus nombres y operandos en orden y emiten errores de PHP capturables si el receptor es inválido. Las rutas de arrays pueden anexar índices anidados y conservan la identidad del objeto al acceder por índice. Los diagnósticos de llamadas usan el orden de uniones e intersecciones de PHP y los métodos de traits identifican la clase que los incorpora. Los valores literales predeterminados se comprueban al declarar la función. Las escrituras en propiedades anidadas conservan el receptor y los nombres durante la evaluación de operandos. Las llamadas por referencia evalúan los argumentos que no se pueden enlazar antes de emitir el error de PHP. Los nombres calculados de propiedades usan la conversión a string de PHP y las escrituras anidadas pueden anexar a un índice que ArrayAccess devuelve por referencia. Las constantes de clase y los valores predeterminados de instancia conservan el ámbito de declaración hasta que se resuelven. Las referencias circulares emiten errores de PHP y los valores resueltos se reutilizan. Las declaraciones que no admiten instancias emiten errores de PHP al construirlas directamente o mediante reflexión. Los saltos por etiqueta pueden entrar en try o catch y conservan el manejo de excepciones y la ejecución de finally al salir del bloque protegido. Las llamadas dinámicas conservan el método heredado elegido, la identidad del receptor y la resolución estática tardía. El reenvío desde un array vincula los argumentos nombrados y las referencias al método resuelto. Los callbacks de cierre conservan el ámbito validado y el receptor vivo cuando hace falta. Las llamadas protegidas comprueban el acceso en la declaración heredada y las llamadas indirectas emiten el diagnóstico de PHP correspondiente. Las escrituras en índices de resultados de llamadas evalúan la llamada y sus índices antes del lado derecho. Las referencias devueltas actualizan la celda original y los arrays devueltos por valor conservan la copia al escribir. Los retornos por referencia enlazan directamente las propiedades estáticas. Al pasar un índice de un valor devuelto por una llamada como argumento por referencia, se evalúa el índice antes de enlazar la celda y se conservan los alias del retorno. La asignación por coalescencia, las asignaciones compuestas y los incrementos evalúan una sola vez la llamada y sus índices, incluidos los accesos sobrecargados. Los literales de clase con ámbito se resuelven durante la ejecución de closures y emiten errores de ámbito capturables. Los argumentos por referencia rechazan índices de constantes temporales con el diagnóstico de PHP. Pasaron las 72 comprobaciones de frameworks y 2781 pruebas en Rust Release.

## PHPT harness time / Tiempo del arnés PHPT

In the controlled trial with the preceding R106 binary, the serial catalog run took 41.505 s and the isolated four-worker run took 8.790 s. The 5,050 rows agreed on verdict, expectation match and exit code in both array modes. The current Release binary was audited against a second serial catalog run.

En la prueba controlada con la CLI del corte anterior de R106, ejecutar el catálogo tardó 41,505 s en serie y 8,790 s con cuatro trabajadores aislados. Las 5.050 filas coincidieron en veredicto, expectativa y código de salida en ambos modos. La CLI Release de este corte se cotejó con otra ejecución secuencial del catálogo.

[Parallel PHPT tools / Herramientas PHPT en paralelo](../tools/phpt/README.md)

## Execution time / Tiempo de ejecución

The table reports median elapsed milliseconds for fresh CLI processes. Each load uses 48 samples per engine, checks output and applies a 5% A/A threshold on R105. Positive deltas indicate longer times.

La tabla muestra la mediana en milisegundos por proceso nuevo. Cada carga usa 48 muestras por motor, verifica la salida y aplica un umbral A/A del 5 % sobre R105. Las diferencias positivas indican mayor tiempo.

| CLI load / Carga | R105 | R106 | PHP 8.4.27 | R106 vs R105 | R106 vs PHP |
|---|---:|---:|---:|---:|---:|
| `control` | 3.043 | 3.026 | 8.599 | -0.56% | -64.81% |
| `suma` | 6.693 | 6.798 | 9.070 | +1.57% | -25.05% |
| `funcion` | 5.108 | 5.172 | 9.140 | +1.26% | -43.41% |
| `propiedad` | 5.988 | 6.033 | 9.210 | +0.74% | -34.50% |
| `array` | 7.024 | 7.332 | 9.069 | +4.39% | -19.15% |
| `anidada` | 4.375 | 4.361 | 9.646 | -0.34% | -54.79% |
| `compuesta` | 6.632 | 6.899 | 9.878 | +4.03% | -30.15% |
| `referencia` | 4.403 | 4.377 | 9.160 | -0.58% | -52.22% |
| `expresion_unidad` | 3.542 | 3.512 | 8.259 | -0.84% | -57.48% |
| `metodo_unidad` | 5.435 | 5.724 | 7.123 | +5.30% | -19.64% |
| `polimorfico` | 9.410 | 10.166 | 9.086 | +8.04% | +11.90% |
| `clases` | 7.047 | 7.714 | 9.109 | +9.46% | -15.32% |
| `alternancia` | 9.324 | 10.013 | 9.444 | +7.39% | +6.02% |
| `inclusiones` | 9.823 | 10.260 | 11.869 | +4.45% | -13.56% |
| `closure_directa` | 10.846 | 11.334 | 8.733 | +4.50% | +29.79% |
| `packed_unidad` | 6.217 | 6.302 | 8.633 | +1.37% | -29.16% |
| `mixed_unidad` | 6.606 | 6.846 | 8.633 | +4.07% | -21.29% |

### 95th percentile / Percentil 95

| CLI load / Carga | R105 (ms) | R106 (ms) | PHP 8.4.27 (ms) |
|---|---:|---:|---:|
| `control` | 4.074 | 4.149 | 11.407 |
| `suma` | 7.525 | 7.663 | 13.198 |
| `funcion` | 6.281 | 6.061 | 14.552 |
| `propiedad` | 7.260 | 7.368 | 13.414 |
| `array` | 8.256 | 8.500 | 13.361 |
| `anidada` | 5.835 | 5.716 | 13.245 |
| `compuesta` | 8.464 | 8.053 | 18.795 |
| `referencia` | 5.392 | 5.519 | 11.884 |
| `expresion_unidad` | 4.614 | 4.644 | 13.158 |
| `metodo_unidad` | 6.905 | 7.217 | 11.978 |
| `polimorfico` | 14.344 | 12.620 | 13.279 |
| `clases` | 8.118 | 9.895 | 14.785 |
| `alternancia` | 10.971 | 11.019 | 19.702 |
| `inclusiones` | 11.059 | 14.675 | 20.366 |
| `closure_directa` | 12.704 | 12.370 | 15.695 |
| `packed_unidad` | 7.576 | 7.575 | 11.661 |
| `mixed_unidad` | 9.401 | 8.229 | 11.821 |

In the lab, the benchmark evidence includes raw samples, A/A controls and peak RSS.

La evidencia del laboratorio conserva muestras, controles A/A y picos de RSS.

Release CLI SHA-256 / SHA-256 de la CLI Release `7e12b08dd12c27ddc05a0a9f52febc52bf49a2a194a17daaad8b27a04a6137f9`.
