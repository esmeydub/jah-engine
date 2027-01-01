# R106 · Compatibility checkpoints / Avances de compatibilidad

Base R105 `1df7a98` · R106 `b1a80cc`

## English

**3,699 of 4,920 PHPT pass (75.18%).** R106 adds 253 cases so far. All 3,446 R105 passes were retained by identity and array mode. The 80% goal requires 3,936 passes. 237 remain.

Hooks run when iteration or get_object_vars reads a property. The iteration cursor also preserves property references. Inherited hooks check type variance and parent hook calls bind named arguments. Indirect variable access resolves computed names in the active frame. Computed class constant names follow class and expression evaluation order. Object-backed ArrayIterator preserves live typed property references. Compound generator expressions resume in order and preserve method scope. Ineffective global imports report their compile-time warning. Static properties check initialization, typed writes and aliases. Array walking updates live object fields, and generator traces retain the foreach call site. Coalescing assignment evaluates member names and offset expressions once. The unit runtime implements byte-oriented strtok and similar_text, mutable array cursors, and tick callbacks. Anonymous classes preserve lexical names and identity. SplObjectStorage serializes and restores its ordered payload with object identity intact. Native exception constructors validate arguments and honor property hooks. Foreach reference targets retain their binding rules, enum uniqueness keeps object identity, and streams can seek and read payloads at the compiler halt offset. Trait properties check compatible declarations before merging. MultipleIterator traverses generators together and direct assertions accept named arguments. Trait method composition resolves precedence, aliases, final methods and abstract obligations. Argument introspection reads live parameter values, and enum cases materialize when accessed. String offsets distinguish byte writes, invalid references and quiet reads. Throwable rendering converts the live message and handles exceptions raised by custom formatting. WeakMap validates object keys and supports live ordered iteration and indirect modification. SplObjectStorage keeps insertion order across serialization. Array callbacks validate arguments before iteration and filtering can pass values, keys or both. Compound append preserves ArrayAccess read and write order. The native ord contract preserves PHP error handling. Property writes evaluate names and operands in order and raise catchable PHP errors for invalid receivers. Array write paths can allocate nested append slots and preserve object identity through indexed receivers. Callable diagnostics use PHP's union and intersection ordering, and trait methods report their installed class. Literal parameter defaults are validated at declaration time. Nested property writes retain the receiver and member names across operand evaluation. By-reference calls evaluate unbindable arguments before raising PHP errors. Computed property names use PHP string conversion, and nested append can traverse an ArrayAccess offset returned by reference. Ordinary class constants and instance defaults retain their declaration scope until resolution. Circular constant lookups produce PHP errors and resolved values are cached. Non-instantiable declarations raise PHP errors through direct and reflective construction. Label jumps can enter a try or catch arm and retain exception handling and finally cleanup when leaving the protected region. Dynamic method callbacks preserve the selected inherited declaration, receiver identity and late static binding. Array forwarding binds named arguments and references to the resolved method. Shutdown callbacks retain the validated class scope and the live receiver when required. Protected calls use the inherited declaration for access checks, and indirect call failures report the matching PHP diagnostic. Writes to dimensions of call results evaluate the call and its keys before the right-hand side. Returned references update the original cell, and by-value arrays keep copy-on-write behavior. Reference returns bind static properties directly. A call result used as a reference argument evaluates its index before binding the selected cell, preserving aliases when the call returns by reference. Coalescing, compound assignment and increment operations evaluate call results and index expressions once, including overloaded offsets. Closure::fromCallable resolves relative class scopes using the callable validation path. Loose closure comparison uses the callable and its binding, and top-level namespace statements use the request's ordinary collection boundaries. R106 still passes all 72 framework observations. The Release Rust suite passed 2781 tests.

## Español

**3699 de 4920 PHPT aprobados (75.18 %).** R106 suma 253 casos y conserva los 3446 de R105 por identidad y modo de arrays. Faltan 237 para los 3936 del 80 %.

Los hooks se ejecutan al leer propiedades con foreach y get_object_vars. El cursor conserva las referencias a propiedades. Los hooks heredados comprueban la varianza de tipos y las llamadas al padre enlazan argumentos nombrados. El acceso indirecto resuelve los nombres calculados en el ámbito activo. Las constantes de clase con nombre calculado respetan el orden de evaluación. ArrayIterator conserva las referencias vivas de propiedades tipadas al recorrer objetos. Las expresiones compuestas de generadores conservan el orden al reanudarse y el ámbito del método. Las importaciones globales redundantes emiten su aviso durante la compilación. Las propiedades estáticas comprueban su inicialización, sus asignaciones tipadas y sus referencias. array_walk modifica campos vivos de objetos y las trazas de generadores conservan la ubicación del foreach. La asignación con ??= evalúa una sola vez los nombres de miembros y los índices. El motor de unidades implementa strtok y similar_text sobre bytes, cursores mutables de arrays y callbacks de ticks. Las clases anónimas conservan su nombre léxico e identidad. SplObjectStorage serializa y restaura sus entradas en orden y conserva la identidad de los objetos. Los constructores de excepciones validan sus argumentos y respetan los hooks de propiedades. Foreach aplica las reglas de enlace por referencia, la deduplicación de enums conserva su identidad y los streams permiten leer desde la posición de cierre del compilador. Las propiedades de traits comprueban si sus declaraciones son compatibles antes de combinarlas. MultipleIterator recorre generadores juntos y assert admite argumentos nombrados. La composición de métodos de traits resuelve precedencia, alias, métodos finales y obligaciones abstractas. La introspección lee los valores actuales de los parámetros y los casos de enum se materializan cuando se accede a ellos. Los índices de strings distinguen escrituras por byte, referencias inválidas y lecturas silenciosas. Al mostrar excepciones se convierte el mensaje actual y se procesan los errores que surjan durante el formato. WeakMap valida claves de objeto y permite iteración ordenada con cambios en curso y modificaciones indirectas. SplObjectStorage conserva el orden de inserción al serializar. Las funciones de arrays validan el callback antes de recorrerlos y el filtrado puede pasar valores, claves o ambos. Las asignaciones compuestas al anexar respetan el orden de lectura y escritura de ArrayAccess. Ord conserva el manejo de errores de PHP. Las escrituras de propiedades evalúan sus nombres y operandos en orden y emiten errores de PHP capturables si el receptor es inválido. Las rutas de arrays pueden anexar índices anidados y conservan la identidad del objeto al acceder por índice. Los diagnósticos de llamadas usan el orden de uniones e intersecciones de PHP y los métodos de traits identifican la clase que los incorpora. Los valores literales predeterminados se comprueban al declarar la función. Las escrituras en propiedades anidadas conservan el receptor y los nombres durante la evaluación de operandos. Las llamadas por referencia evalúan los argumentos que no se pueden enlazar antes de emitir el error de PHP. Los nombres calculados de propiedades usan la conversión a string de PHP y las escrituras anidadas pueden anexar a un índice que ArrayAccess devuelve por referencia. Las constantes de clase y los valores predeterminados de instancia conservan el ámbito de declaración hasta que se resuelven. Las referencias circulares emiten errores de PHP y los valores resueltos se reutilizan. Las declaraciones que no admiten instancias emiten errores de PHP al construirlas directamente o mediante reflexión. Los saltos por etiqueta pueden entrar en try o catch y conservan el manejo de excepciones y la ejecución de finally al salir del bloque protegido. Las llamadas dinámicas conservan el método heredado elegido, la identidad del receptor y la resolución estática tardía. El reenvío desde un array vincula los argumentos nombrados y las referencias al método resuelto. Los callbacks de cierre conservan el ámbito validado y el receptor vivo cuando hace falta. Las llamadas protegidas comprueban el acceso en la declaración heredada y las llamadas indirectas emiten el diagnóstico de PHP correspondiente. Las escrituras en índices de resultados de llamadas evalúan la llamada y sus índices antes del lado derecho. Las referencias devueltas actualizan la celda original y los arrays devueltos por valor conservan la copia al escribir. Los retornos por referencia enlazan directamente las propiedades estáticas. Al pasar un índice de un valor devuelto por una llamada como argumento por referencia, se evalúa el índice antes de enlazar la celda y se conservan los alias del retorno. La asignación por coalescencia, las asignaciones compuestas y los incrementos evalúan una sola vez la llamada y sus índices, incluidos los accesos sobrecargados. Closure::fromCallable resuelve los ámbitos relativos mediante la validación de callables. La comparación débil de closures usa la función y su enlace. Los bloques namespace de nivel superior usan los mismos puntos de recolección que el resto de la petición. Pasaron las 72 comprobaciones de frameworks y 2781 pruebas en Rust Release.

## PHPT harness time / Tiempo del arnés PHPT

In the controlled trial with the preceding R106 binary, the serial catalog run took 41.505 s and the isolated four-worker run took 8.790 s. The 5,050 rows agreed on verdict, expectation match and exit code in both array modes.

En la prueba controlada con la CLI del corte anterior de R106, ejecutar el catálogo tardó 41,505 s en serie y 8,790 s con cuatro trabajadores aislados. Las 5.050 filas coincidieron en veredicto, expectativa y código de salida en ambos modos.

[Parallel PHPT tools / Herramientas PHPT en paralelo](../tools/phpt/README.md)

## Execution time / Tiempo de ejecución

The table reports median elapsed milliseconds for fresh CLI processes. Each load uses 48 samples per engine, checks output and applies a 5% A/A threshold on R105. Positive deltas indicate longer times.

La tabla muestra la mediana en milisegundos por proceso nuevo. Cada carga usa 48 muestras por motor, verifica la salida y aplica un umbral A/A del 5 % sobre R105. Las diferencias positivas indican mayor tiempo.

| CLI load / Carga | R105 | R106 | PHP 8.4.27 | R106 vs R105 | R106 vs PHP |
|---|---:|---:|---:|---:|---:|
| `control` | — | — | — | Inconclusive / Inconclusa | — |
| `suma` | 6.755 | 6.805 | 9.618 | +0.74% | -29.25% |
| `funcion` | 5.139 | 5.403 | 9.351 | +5.14% | -42.23% |
| `propiedad` | 5.916 | 5.947 | 8.973 | +0.52% | -33.72% |
| `array` | 7.073 | 7.123 | 9.927 | +0.71% | -28.25% |
| `anidada` | 4.310 | 4.435 | 9.082 | +2.90% | -51.17% |
| `compuesta` | 6.906 | 6.955 | 10.159 | +0.71% | -31.54% |
| `referencia` | 4.412 | 4.314 | 9.232 | -2.22% | -53.27% |
| `expresion_unidad` | 3.444 | 3.585 | 8.475 | +4.10% | -57.71% |
| `metodo_unidad` | 5.448 | 5.834 | 8.028 | +7.08% | -27.34% |
| `polimorfico` | 9.529 | 10.212 | 9.617 | +7.17% | +6.18% |
| `clases` | 7.495 | 7.847 | 9.313 | +4.69% | -15.75% |
| `alternancia` | 9.352 | 10.327 | 10.339 | +10.42% | -0.11% |
| `inclusiones` | 9.872 | 10.083 | 11.961 | +2.14% | -15.70% |
| `closure_directa` | 10.762 | 11.577 | 9.114 | +7.57% | +27.03% |
| `packed_unidad` | 6.123 | 6.343 | 8.682 | +5.05% | -27.56% |
| `mixed_unidad` | 6.491 | 6.823 | 8.879 | +3.99% | -22.87% |

### 95th percentile / Percentil 95

| CLI load / Carga | R105 (ms) | R106 (ms) | PHP 8.4.27 (ms) |
|---|---:|---:|---:|
| `control` | — | — | — |
| `suma` | 8.655 | 8.115 | 13.467 |
| `funcion` | 6.134 | 6.641 | 16.772 |
| `propiedad` | 8.295 | 7.203 | 17.805 |
| `array` | 10.265 | 7.833 | 20.889 |
| `anidada` | 5.359 | 5.618 | 11.037 |
| `compuesta` | 8.608 | 8.726 | 16.632 |
| `referencia` | 6.157 | 5.677 | 11.846 |
| `expresion_unidad` | 4.686 | 4.610 | 11.612 |
| `metodo_unidad` | 6.534 | 7.773 | 12.182 |
| `polimorfico` | 10.628 | 11.593 | 19.412 |
| `clases` | 11.485 | 9.949 | 19.008 |
| `alternancia` | 11.337 | 11.916 | 17.506 |
| `inclusiones` | 13.250 | 12.383 | 17.926 |
| `closure_directa` | 13.559 | 13.470 | 16.063 |
| `packed_unidad` | 7.221 | 7.801 | 11.938 |
| `mixed_unidad` | 8.193 | 8.040 | 12.918 |

In the lab, the benchmark evidence includes raw samples, A/A controls and peak RSS.

La evidencia del laboratorio conserva muestras, controles A/A y picos de RSS.

Release CLI SHA-256 / SHA-256 de la CLI Release `5d822c048df03073f3b98472f4ecf91b6cc0716de58de94b5ecacdf925e1b6ec`.
