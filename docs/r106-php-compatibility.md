# R106 · Compatibility checkpoints / Avances de compatibilidad

Base R105 `1df7a98` · R106 `0bd9406`

## English

**3,828 of 4,920 PHPT pass (77.80%).** R106 adds 382 cases so far. All 3,446 R105 passes were retained by identity and array mode. The 80% goal requires 3,936 passes. 108 remain.

Hooks run when iteration or get_object_vars reads a property. The iteration cursor also preserves property references. Inherited hooks check type variance and parent hook calls bind named arguments. Indirect variable access resolves computed names in the active frame. Computed class constant names follow class and expression evaluation order. Object-backed ArrayIterator preserves live typed property references. Compound generator expressions resume in order and preserve method scope. Ineffective global imports report their compile-time warning. Static properties check initialization, typed writes and aliases. Array walking updates live object fields, and generator traces retain the foreach call site. Coalescing assignment evaluates member names and offset expressions once. The unit runtime implements byte-oriented strtok and similar_text, mutable array cursors, and tick callbacks. Anonymous classes preserve lexical names and identity. SplObjectStorage serializes and restores its ordered payload with object identity intact. Native exception constructors validate arguments and honor property hooks. Foreach reference targets retain their binding rules, enum uniqueness keeps object identity, and streams can seek and read payloads at the compiler halt offset. Trait properties check compatible declarations before merging. MultipleIterator traverses generators together and direct assertions accept named arguments. Trait method composition resolves precedence, aliases, final methods and abstract obligations. Argument introspection reads live parameter values, and enum cases materialize when accessed. String offsets distinguish byte writes, invalid references and quiet reads. Throwable rendering converts the live message and handles exceptions raised by custom formatting. WeakMap validates object keys and supports live ordered iteration and indirect modification. SplObjectStorage keeps insertion order across serialization. Array callbacks validate arguments before iteration and filtering can pass values, keys or both. Compound append preserves ArrayAccess read and write order. The native ord contract preserves PHP error handling. Property writes evaluate names and operands in order and raise catchable PHP errors for invalid receivers. Array write paths can allocate nested append slots and preserve object identity through indexed receivers. Callable diagnostics use PHP's union and intersection ordering, and trait methods report their installed class. Literal parameter defaults are validated at declaration time. Nested property writes retain the receiver and member names across operand evaluation. By-reference calls evaluate unbindable arguments before raising PHP errors. Computed property names use PHP string conversion, and nested append can traverse an ArrayAccess offset returned by reference. Ordinary class constants and instance defaults retain their declaration scope until resolution. Circular constant lookups produce PHP errors and resolved values are cached. Non-instantiable declarations raise PHP errors through direct and reflective construction. Label jumps can enter a try or catch arm and retain exception handling and finally cleanup when leaving the protected region. Dynamic method callbacks preserve the selected inherited declaration, receiver identity and late static binding. Array forwarding binds named arguments and references to the resolved method. Shutdown callbacks retain the validated class scope and the live receiver when required. Protected calls use the inherited declaration for access checks, and indirect call failures report the matching PHP diagnostic. Writes to dimensions of call results evaluate the call and its keys before the right-hand side. Returned references update the original cell, and by-value arrays keep copy-on-write behavior. Reference returns bind static properties directly. A call result used as a reference argument evaluates its index before binding the selected cell, preserving aliases when the call returns by reference. Coalescing, compound assignment and increment operations evaluate call results and index expressions once, including overloaded offsets. Lazy proxies preserve the receiver and recursion guard when dispatching magic accessors. Class linking checks forward ancestry, inherited abstract constructors, and the availability of types required by variance. Repeated diagnostic filters preserve calls to error handlers. R106 still passes all 72 framework observations. The Release Rust suite passed 2781 tests.

## Español

**3828 de 4920 PHPT aprobados (77.80 %).** R106 suma 382 casos y conserva los 3446 de R105 por identidad y modo de arrays. Faltan 108 para los 3936 del 80 %.

Los hooks se ejecutan al leer propiedades con foreach y get_object_vars. El cursor conserva las referencias a propiedades. Los hooks heredados comprueban la varianza de tipos y las llamadas al padre enlazan argumentos nombrados. El acceso indirecto resuelve los nombres calculados en el ámbito activo. Las constantes de clase con nombre calculado respetan el orden de evaluación. ArrayIterator conserva las referencias vivas de propiedades tipadas al recorrer objetos. Las expresiones compuestas de generadores conservan el orden al reanudarse y el ámbito del método. Las importaciones globales redundantes emiten su aviso durante la compilación. Las propiedades estáticas comprueban su inicialización, sus asignaciones tipadas y sus referencias. array_walk modifica campos vivos de objetos y las trazas de generadores conservan la ubicación del foreach. La asignación con ??= evalúa una sola vez los nombres de miembros y los índices. El motor de unidades implementa strtok y similar_text sobre bytes, cursores mutables de arrays y callbacks de ticks. Las clases anónimas conservan su nombre léxico e identidad. SplObjectStorage serializa y restaura sus entradas en orden y conserva la identidad de los objetos. Los constructores de excepciones validan sus argumentos y respetan los hooks de propiedades. Foreach aplica las reglas de enlace por referencia, la deduplicación de enums conserva su identidad y los streams permiten leer desde la posición de cierre del compilador. Las propiedades de traits comprueban si sus declaraciones son compatibles antes de combinarlas. MultipleIterator recorre generadores juntos y assert admite argumentos nombrados. La composición de métodos de traits resuelve precedencia, alias, métodos finales y obligaciones abstractas. La introspección lee los valores actuales de los parámetros y los casos de enum se materializan cuando se accede a ellos. Los índices de strings distinguen escrituras por byte, referencias inválidas y lecturas silenciosas. Al mostrar excepciones se convierte el mensaje actual y se procesan los errores que surjan durante el formato. WeakMap valida claves de objeto y permite iteración ordenada con cambios en curso y modificaciones indirectas. SplObjectStorage conserva el orden de inserción al serializar. Las funciones de arrays validan el callback antes de recorrerlos y el filtrado puede pasar valores, claves o ambos. Las asignaciones compuestas al anexar respetan el orden de lectura y escritura de ArrayAccess. Ord conserva el manejo de errores de PHP. Las escrituras de propiedades evalúan sus nombres y operandos en orden y emiten errores de PHP capturables si el receptor es inválido. Las rutas de arrays pueden anexar índices anidados y conservan la identidad del objeto al acceder por índice. Los diagnósticos de llamadas usan el orden de uniones e intersecciones de PHP y los métodos de traits identifican la clase que los incorpora. Los valores literales predeterminados se comprueban al declarar la función. Las escrituras en propiedades anidadas conservan el receptor y los nombres durante la evaluación de operandos. Las llamadas por referencia evalúan los argumentos que no se pueden enlazar antes de emitir el error de PHP. Los nombres calculados de propiedades usan la conversión a string de PHP y las escrituras anidadas pueden anexar a un índice que ArrayAccess devuelve por referencia. Las constantes de clase y los valores predeterminados de instancia conservan el ámbito de declaración hasta que se resuelven. Las referencias circulares emiten errores de PHP y los valores resueltos se reutilizan. Las declaraciones que no admiten instancias emiten errores de PHP al construirlas directamente o mediante reflexión. Los saltos por etiqueta pueden entrar en try o catch y conservan el manejo de excepciones y la ejecución de finally al salir del bloque protegido. Las llamadas dinámicas conservan el método heredado elegido, la identidad del receptor y la resolución estática tardía. El reenvío desde un array vincula los argumentos nombrados y las referencias al método resuelto. Los callbacks de cierre conservan el ámbito validado y el receptor vivo cuando hace falta. Las llamadas protegidas comprueban el acceso en la declaración heredada y las llamadas indirectas emiten el diagnóstico de PHP correspondiente. Las escrituras en índices de resultados de llamadas evalúan la llamada y sus índices antes del lado derecho. Las referencias devueltas actualizan la celda original y los arrays devueltos por valor conservan la copia al escribir. Los retornos por referencia enlazan directamente las propiedades estáticas. Al pasar un índice de un valor devuelto por una llamada como argumento por referencia, se evalúa el índice antes de enlazar la celda y se conservan los alias del retorno. La asignación por coalescencia, las asignaciones compuestas y los incrementos evalúan una sola vez la llamada y sus índices, incluidos los accesos sobrecargados. Los proxies lazy conservan el receptor y la protección contra recursión al invocar accesores mágicos. El enlace de clases comprueba ancestros declarados más adelante, constructores abstractos heredados y la disponibilidad de los tipos que exige la varianza. Los filtros de diagnósticos repetidos conservan las llamadas al manejador de errores. Pasaron las 72 comprobaciones de frameworks y 2781 pruebas en Rust Release.

## Additional INI settings / Ajustes INI adicionales

The expanded harness reproduces 49 further cases with PHP 8.4.27 before running each case in both array modes. R106 and R105 pass 31 and 31 respectively under the expanded profile. These passes cover the additional harness profile. The comparison against the original R105 run still retains all 3,446 passing cases.

El arnés ampliado reproduce 49 casos adicionales con PHP 8.4.27 antes de ejecutarlos en ambos modos de arrays. R106 y R105 aprueban 31 y 31, respectivamente, con el perfil ampliado. Estas aprobaciones corresponden al perfil adicional del arnés. Se conservan los 3.446 casos aprobados en la ejecución original de R105.

## Preconditions / Condiciones de ejecución

The harness runs the original SKIPIF of 34 cases under PHP 8.4.27 and both array modes before running FILE. R106 passes 18 of these cases. R105 passed 14 of the previously verified architecture cases.

El arnés ejecuta el SKIPIF original de 34 casos en PHP 8.4.27 y en ambos modos de arrays antes de ejecutar FILE. R106 aprueba 18 de esos casos. R105 aprobó 14 de los casos de arquitectura verificados previamente.

## Startup collection / Recolección al arrancar

With explicit startup collection, R106 passes 30 of 54 additional original PHPT in both array modes. PHP 8.4.27 reproduced the expectations and supplied the exit status for those cases. Startup with collection disabled is outside this profile.

Con recolección explícita al arrancar, R106 aprueba 30 de 54 PHPT originales adicionales en ambos modos. PHP 8.4.27 reprodujo las expectativas y aportó el código de salida de esos casos. El perfil cubre el arranque con la recolección activada.

## Repeated diagnostics / Diagnósticos repetidos

R106 passes 2 of 2 original PHPT in both array modes with the original filters independently verified with PHP 8.4.27.

R106 aprueba 2 de 2 PHPT originales en ambos modos de arrays con los filtros originales verificados de forma independiente con PHP 8.4.27.

A separate repetition confirmed slower writes against R105, with +19.36% for packed arrays and +22.13% for mixed arrays.

Una repetición independiente confirmó mayor tiempo de escritura frente a R105, con +19.36 % en arrays contiguos y +22.13 % en arrays mixtos.

## PHPT harness time / Tiempo del arnés PHPT

In the controlled trial with the preceding R106 binary, the serial catalog run took 41.505 s and the isolated four-worker run took 8.790 s. The 5,050 rows agreed on verdict, expectation match and exit code in both array modes.

En la prueba controlada con la CLI del corte anterior de R106, ejecutar el catálogo tardó 41,505 s en serie y 8,790 s con cuatro trabajadores aislados. Las 5.050 filas coincidieron en veredicto, expectativa y código de salida en ambos modos.

[Parallel PHPT tools / Herramientas PHPT en paralelo](../tools/phpt/README.md)

## Execution time / Tiempo de ejecución

The table reports median elapsed milliseconds for fresh CLI processes. Each load uses 48 samples per engine, checks output and applies a 5% A/A threshold on R105. Positive deltas indicate longer times.

La tabla muestra la mediana en milisegundos por proceso nuevo. Cada carga usa 48 muestras por motor, verifica la salida y aplica un umbral A/A del 5 % sobre R105. Las diferencias positivas indican mayor tiempo.

| CLI load / Carga | R105 | R106 | PHP 8.4.27 | R106 vs R105 | R106 vs PHP |
|---|---:|---:|---:|---:|---:|
| `control` | 2.060 | 2.181 | 6.099 | +5.88% | -64.24% |
| `suma` | 6.031 | 5.930 | 7.046 | -1.68% | -15.84% |
| `funcion` | 4.348 | 4.316 | 6.549 | -0.75% | -34.10% |
| `propiedad` | 5.122 | 5.132 | 6.810 | +0.18% | -24.64% |
| `array` | 6.224 | 6.503 | 6.928 | +4.47% | -6.13% |
| `anidada` | 3.390 | 3.431 | 6.535 | +1.18% | -47.51% |
| `compuesta` | 5.974 | 6.078 | 7.274 | +1.75% | -16.45% |
| `referencia` | 3.573 | 3.566 | 6.476 | -0.21% | -44.94% |
| `expresion_unidad` | 2.730 | 2.735 | 6.621 | +0.19% | -58.69% |
| `metodo_unidad` | 4.891 | 5.242 | 6.702 | +7.17% | -21.78% |
| `polimorfico` | 8.700 | 9.296 | 6.815 | +6.85% | +36.41% |
| `clases` | 6.096 | 6.650 | 6.891 | +9.08% | -3.50% |
| `alternancia` | 8.520 | 9.358 | 6.808 | +9.84% | +37.46% |
| `inclusiones` | 9.208 | 9.206 | 9.187 | -0.02% | +0.21% |
| `closure_directa` | 9.949 | 10.352 | 6.982 | +4.05% | +48.27% |
| `packed_unidad` | 5.366 | 6.602 | 6.769 | +23.03% | -2.46% |
| `mixed_unidad` | 5.691 | 7.046 | 6.450 | +25.18% | +9.25% |

### 95th percentile / Percentil 95

| CLI load / Carga | R105 (ms) | R106 (ms) | PHP 8.4.27 (ms) |
|---|---:|---:|---:|
| `control` | 2.883 | 2.992 | 8.131 |
| `suma` | 6.847 | 7.084 | 9.968 |
| `funcion` | 5.323 | 5.271 | 8.856 |
| `propiedad` | 6.290 | 6.267 | 9.204 |
| `array` | 7.325 | 7.396 | 9.168 |
| `anidada` | 4.458 | 4.133 | 10.013 |
| `compuesta` | 7.363 | 6.869 | 10.117 |
| `referencia` | 4.611 | 4.913 | 8.408 |
| `expresion_unidad` | 3.526 | 3.971 | 8.281 |
| `metodo_unidad` | 5.793 | 6.193 | 10.074 |
| `polimorfico` | 9.649 | 10.408 | 8.707 |
| `clases` | 6.873 | 7.409 | 9.654 |
| `alternancia` | 9.271 | 10.090 | 9.937 |
| `inclusiones` | 10.043 | 10.456 | 11.692 |
| `closure_directa` | 11.733 | 11.338 | 9.001 |
| `packed_unidad` | 6.364 | 7.365 | 9.346 |
| `mixed_unidad` | 6.747 | 8.202 | 9.194 |

In the lab, the benchmark evidence includes raw samples, A/A controls and peak RSS.

La evidencia del laboratorio conserva muestras, controles A/A y picos de RSS.

Release CLI SHA-256 / SHA-256 de la CLI Release `e5b255313dafdec15c1c50f2c342ec53455ec62babe4438d1b4c1c61c9535c33`.
