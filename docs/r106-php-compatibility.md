# R106 · Compatibility checkpoints / Avances de compatibilidad

Base R105 `1df7a98` · R106 `83ecde5`

## English

**3,868 of 4,920 PHPT pass (78.62%).** R106 adds 422 cases so far. All 3,446 R105 passes were retained by identity and array mode. The 80% goal requires 3,936 passes. 68 remain.

Hooks run when iteration or get_object_vars reads a property. The iteration cursor also preserves property references. Inherited hooks check type variance and parent hook calls bind named arguments. Indirect variable access resolves computed names in the active frame. Computed class constant names follow class and expression evaluation order. Object-backed ArrayIterator preserves live typed property references. Compound generator expressions resume in order and preserve method scope. Ineffective global imports report their compile-time warning. Static properties check initialization, typed writes and aliases. Array walking updates live object fields, and generator traces retain the foreach call site. Coalescing assignment evaluates member names and offset expressions once. The unit runtime implements byte-oriented strtok and similar_text, mutable array cursors, and tick callbacks. Anonymous classes preserve lexical names and identity. SplObjectStorage serializes and restores its ordered payload with object identity intact. Native exception constructors validate arguments and honor property hooks. Foreach reference targets retain their binding rules, enum uniqueness keeps object identity, and streams can seek and read payloads at the compiler halt offset. Trait properties check compatible declarations before merging. MultipleIterator traverses generators together and direct assertions accept named arguments. Trait method composition resolves precedence, aliases, final methods and abstract obligations. Argument introspection reads live parameter values, and enum cases materialize when accessed. String offsets distinguish byte writes, invalid references and quiet reads. Throwable rendering converts the live message and handles exceptions raised by custom formatting. WeakMap validates object keys and supports live ordered iteration and indirect modification. SplObjectStorage keeps insertion order across serialization. Array callbacks validate arguments before iteration and filtering can pass values, keys or both. Compound append preserves ArrayAccess read and write order. The native ord contract preserves PHP error handling. Property writes evaluate names and operands in order and raise catchable PHP errors for invalid receivers. Array write paths can allocate nested append slots and preserve object identity through indexed receivers. Callable diagnostics use PHP's union and intersection ordering, and trait methods report their installed class. Literal parameter defaults are validated at declaration time. Nested property writes retain the receiver and member names across operand evaluation. By-reference calls evaluate unbindable arguments before raising PHP errors. Computed property names use PHP string conversion, and nested append can traverse an ArrayAccess offset returned by reference. Ordinary class constants and instance defaults retain their declaration scope until resolution. Circular constant lookups produce PHP errors and resolved values are cached. Non-instantiable declarations raise PHP errors through direct and reflective construction. Label jumps can enter a try or catch arm and retain exception handling and finally cleanup when leaving the protected region. Dynamic method callbacks preserve the selected inherited declaration, receiver identity and late static binding. Array forwarding binds named arguments and references to the resolved method. Shutdown callbacks retain the validated class scope and the live receiver when required. Protected calls use the inherited declaration for access checks, and indirect call failures report the matching PHP diagnostic. Writes to dimensions of call results evaluate the call and its keys before the right-hand side. Returned references update the original cell, and by-value arrays keep copy-on-write behavior. Reference returns bind static properties directly. A call result used as a reference argument evaluates its index before binding the selected cell, preserving aliases when the call returns by reference. Coalescing, compound assignment and increment operations evaluate call results and index expressions once, including overloaded offsets. The compiler and unit interpreter share numeric literal decoding, including PHP float promotion at integer boundaries. Construction reserves the receiver before arguments run. During cloning, a readonly field may be reinitialized once after type and access checks. R106 still passes all 72 framework observations. The Release Rust suite passed 2781 tests.

## Español

**3868 de 4920 PHPT aprobados (78.62 %).** R106 suma 422 casos y conserva los 3446 de R105 por identidad y modo de arrays. Faltan 68 para los 3936 del 80 %.

Los hooks se ejecutan al leer propiedades con foreach y get_object_vars. El cursor conserva las referencias a propiedades. Los hooks heredados comprueban la varianza de tipos y las llamadas al padre enlazan argumentos nombrados. El acceso indirecto resuelve los nombres calculados en el ámbito activo. Las constantes de clase con nombre calculado respetan el orden de evaluación. ArrayIterator conserva las referencias vivas de propiedades tipadas al recorrer objetos. Las expresiones compuestas de generadores conservan el orden al reanudarse y el ámbito del método. Las importaciones globales redundantes emiten su aviso durante la compilación. Las propiedades estáticas comprueban su inicialización, sus asignaciones tipadas y sus referencias. array_walk modifica campos vivos de objetos y las trazas de generadores conservan la ubicación del foreach. La asignación con ??= evalúa una sola vez los nombres de miembros y los índices. El motor de unidades implementa strtok y similar_text sobre bytes, cursores mutables de arrays y callbacks de ticks. Las clases anónimas conservan su nombre léxico e identidad. SplObjectStorage serializa y restaura sus entradas en orden y conserva la identidad de los objetos. Los constructores de excepciones validan sus argumentos y respetan los hooks de propiedades. Foreach aplica las reglas de enlace por referencia, la deduplicación de enums conserva su identidad y los streams permiten leer desde la posición de cierre del compilador. Las propiedades de traits comprueban si sus declaraciones son compatibles antes de combinarlas. MultipleIterator recorre generadores juntos y assert admite argumentos nombrados. La composición de métodos de traits resuelve precedencia, alias, métodos finales y obligaciones abstractas. La introspección lee los valores actuales de los parámetros y los casos de enum se materializan cuando se accede a ellos. Los índices de strings distinguen escrituras por byte, referencias inválidas y lecturas silenciosas. Al mostrar excepciones se convierte el mensaje actual y se procesan los errores que surjan durante el formato. WeakMap valida claves de objeto y permite iteración ordenada con cambios en curso y modificaciones indirectas. SplObjectStorage conserva el orden de inserción al serializar. Las funciones de arrays validan el callback antes de recorrerlos y el filtrado puede pasar valores, claves o ambos. Las asignaciones compuestas al anexar respetan el orden de lectura y escritura de ArrayAccess. Ord conserva el manejo de errores de PHP. Las escrituras de propiedades evalúan sus nombres y operandos en orden y emiten errores de PHP capturables si el receptor es inválido. Las rutas de arrays pueden anexar índices anidados y conservan la identidad del objeto al acceder por índice. Los diagnósticos de llamadas usan el orden de uniones e intersecciones de PHP y los métodos de traits identifican la clase que los incorpora. Los valores literales predeterminados se comprueban al declarar la función. Las escrituras en propiedades anidadas conservan el receptor y los nombres durante la evaluación de operandos. Las llamadas por referencia evalúan los argumentos que no se pueden enlazar antes de emitir el error de PHP. Los nombres calculados de propiedades usan la conversión a string de PHP y las escrituras anidadas pueden anexar a un índice que ArrayAccess devuelve por referencia. Las constantes de clase y los valores predeterminados de instancia conservan el ámbito de declaración hasta que se resuelven. Las referencias circulares emiten errores de PHP y los valores resueltos se reutilizan. Las declaraciones que no admiten instancias emiten errores de PHP al construirlas directamente o mediante reflexión. Los saltos por etiqueta pueden entrar en try o catch y conservan el manejo de excepciones y la ejecución de finally al salir del bloque protegido. Las llamadas dinámicas conservan el método heredado elegido, la identidad del receptor y la resolución estática tardía. El reenvío desde un array vincula los argumentos nombrados y las referencias al método resuelto. Los callbacks de cierre conservan el ámbito validado y el receptor vivo cuando hace falta. Las llamadas protegidas comprueban el acceso en la declaración heredada y las llamadas indirectas emiten el diagnóstico de PHP correspondiente. Las escrituras en índices de resultados de llamadas evalúan la llamada y sus índices antes del lado derecho. Las referencias devueltas actualizan la celda original y los arrays devueltos por valor conservan la copia al escribir. Los retornos por referencia enlazan directamente las propiedades estáticas. Al pasar un índice de un valor devuelto por una llamada como argumento por referencia, se evalúa el índice antes de enlazar la celda y se conservan los alias del retorno. La asignación por coalescencia, las asignaciones compuestas y los incrementos evalúan una sola vez la llamada y sus índices, incluidos los accesos sobrecargados. El compilador y el intérprete comparten la lectura de literales numéricos, incluida la conversión a float al rebasar el rango entero. La construcción reserva el receptor antes de evaluar argumentos. Durante la clonación, cada propiedad readonly puede reinicializarse una vez tras comprobar su tipo y ámbito de acceso. Pasaron las 72 comprobaciones de frameworks y 2781 pruebas en Rust Release.

## Additional INI settings / Ajustes INI adicionales

The expanded harness reproduces 49 further cases with PHP 8.4.27 before running each case in both array modes. R106 and R105 pass 38 and 31 respectively under the expanded profile. These passes cover the additional harness profile. The comparison against the original R105 run still retains all 3,446 passing cases.

El arnés ampliado reproduce 49 casos adicionales con PHP 8.4.27 antes de ejecutarlos en ambos modos de arrays. R106 y R105 aprueban 38 y 31, respectivamente, con el perfil ampliado. Estas aprobaciones corresponden al perfil adicional del arnés. Se conservan los 3.446 casos aprobados en la ejecución original de R105.

## Preconditions / Condiciones de ejecución

The harness runs the original SKIPIF of 38 cases under PHP 8.4.27 and both array modes before running FILE. R106 passes 23 of these cases. R105 passed 14 of the previously verified architecture cases.

El arnés ejecuta el SKIPIF original de 38 casos en PHP 8.4.27 y en ambos modos de arrays antes de ejecutar FILE. R106 aprueba 23 de esos casos. R105 aprobó 14 de los casos de arquitectura verificados previamente.

## Startup collection / Recolección al arrancar

With explicit startup collection, R106 passes 30 of 54 additional original PHPT in both array modes. PHP 8.4.27 reproduced the expectations and supplied the exit status for those cases. Startup with collection disabled is outside this profile.

Con recolección explícita al arrancar, R106 aprueba 30 de 54 PHPT originales adicionales en ambos modos. PHP 8.4.27 reprodujo las expectativas y aportó el código de salida de esos casos. El perfil cubre el arranque con la recolección activada.

## Repeated diagnostics / Diagnósticos repetidos

R106 passes 2 of 2 original PHPT in both array modes with the original filters independently verified with PHP 8.4.27.

R106 aprueba 2 de 2 PHPT originales en ambos modos de arrays con los filtros originales verificados de forma independiente con PHP 8.4.27.

## PHPT harness time / Tiempo del arnés PHPT

In the controlled trial with the preceding R106 binary, the serial catalog run took 41.505 s and the isolated four-worker run took 8.790 s. The 5,050 rows agreed on verdict, expectation match and exit code in both array modes.

En la prueba controlada con la CLI del corte anterior de R106, ejecutar el catálogo tardó 41,505 s en serie y 8,790 s con cuatro trabajadores aislados. Las 5.050 filas coincidieron en veredicto, expectativa y código de salida en ambos modos.

[Parallel PHPT tools / Herramientas PHPT en paralelo](../tools/phpt/README.md)

## Execution time / Tiempo de ejecución

The table reports median elapsed milliseconds for fresh CLI processes. Each load uses 48 samples per engine, checks output and applies a 5% A/A threshold on R105. Positive deltas indicate longer times.

La tabla muestra la mediana en milisegundos por proceso nuevo. Cada carga usa 48 muestras por motor, verifica la salida y aplica un umbral A/A del 5 % sobre R105. Las diferencias positivas indican mayor tiempo.

| CLI load / Carga | R105 | R106 | PHP 8.4.27 | R106 vs R105 | R106 vs PHP |
|---|---:|---:|---:|---:|---:|
| `control` | 1.779 | 1.811 | 4.761 | +1.77% | -61.96% |
| `suma` | 5.490 | 5.496 | 5.861 | +0.12% | -6.22% |
| `funcion` | 3.957 | 3.968 | 5.825 | +0.27% | -31.88% |
| `propiedad` | 4.650 | 4.685 | 5.299 | +0.75% | -11.59% |
| `array` | 5.859 | 5.851 | 5.610 | -0.14% | +4.30% |
| `anidada` | 3.234 | 3.135 | 5.427 | -3.08% | -42.24% |
| `compuesta` | 5.520 | 5.677 | 6.419 | +2.86% | -11.56% |
| `referencia` | 3.127 | 3.214 | 5.192 | +2.79% | -38.09% |
| `expresion_unidad` | 2.332 | 2.390 | 4.925 | +2.48% | -51.47% |
| `metodo_unidad` | 4.300 | 4.793 | 5.021 | +11.46% | -4.54% |
| `polimorfico` | 8.259 | 8.893 | 5.752 | +7.68% | +54.61% |
| `clases` | 6.164 | 6.839 | 5.976 | +10.95% | +14.44% |
| `alternancia` | 7.752 | 8.719 | 5.516 | +12.48% | +58.06% |
| `inclusiones` | 8.470 | 8.688 | 7.802 | +2.58% | +11.36% |
| `closure_directa` | 9.586 | 10.338 | 6.068 | +7.85% | +70.38% |
| `packed_unidad` | 4.997 | 5.018 | 5.285 | +0.40% | -5.00% |
| `mixed_unidad` | 5.708 | 6.202 | 6.039 | +8.65% | +2.71% |

### 95th percentile / Percentil 95

| CLI load / Carga | R105 (ms) | R106 (ms) | PHP 8.4.27 (ms) |
|---|---:|---:|---:|
| `control` | 2.075 | 2.215 | 5.412 |
| `suma` | 6.451 | 6.139 | 6.907 |
| `funcion` | 5.014 | 5.011 | 6.625 |
| `propiedad` | 5.752 | 5.843 | 6.344 |
| `array` | 7.168 | 6.860 | 6.765 |
| `anidada` | 4.175 | 4.038 | 6.799 |
| `compuesta` | 6.757 | 6.806 | 7.137 |
| `referencia` | 4.080 | 4.165 | 6.246 |
| `expresion_unidad` | 3.283 | 3.393 | 5.904 |
| `metodo_unidad` | 5.098 | 5.730 | 5.873 |
| `polimorfico` | 9.088 | 10.111 | 7.003 |
| `clases` | 6.820 | 8.060 | 6.598 |
| `alternancia` | 8.799 | 9.742 | 6.467 |
| `inclusiones` | 10.191 | 10.739 | 8.876 |
| `closure_directa` | 10.875 | 11.696 | 6.832 |
| `packed_unidad` | 6.074 | 5.945 | 6.352 |
| `mixed_unidad` | 7.869 | 7.405 | 8.292 |

In the lab, the benchmark evidence includes raw samples, A/A controls and peak RSS.

La evidencia del laboratorio conserva muestras, controles A/A y picos de RSS.

Release CLI SHA-256 / SHA-256 de la CLI Release `f73c2b36eff569a793bd1790ebe6d0e46f05d73c0623d62c951ee9f316fd5c01`.
