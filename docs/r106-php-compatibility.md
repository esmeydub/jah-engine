# R106 · Compatibility checkpoints / Avances de compatibilidad

Base R105 `1df7a98` · R106 `bd9dec8`

## English

**3,895 of 4,920 PHPT pass (79.17%).** R106 adds 449 cases so far. All 3,446 R105 passes were retained by identity and array mode. The 80% goal requires 3,936 passes. 41 remain.

Hooks run when iteration or get_object_vars reads a property. The iteration cursor also preserves property references. Inherited hooks check type variance and parent hook calls bind named arguments. Indirect variable access resolves computed names in the active frame. Computed class constant names follow class and expression evaluation order. Object-backed ArrayIterator preserves live typed property references. Compound generator expressions resume in order and preserve method scope. Ineffective global imports report their compile-time warning. Static properties check initialization, typed writes and aliases. Array walking updates live object fields, and generator traces retain the foreach call site. Coalescing assignment evaluates member names and offset expressions once. The unit runtime implements byte-oriented strtok and similar_text, mutable array cursors, and tick callbacks. Anonymous classes preserve lexical names and identity. SplObjectStorage serializes and restores its ordered payload with object identity intact. Native exception constructors validate arguments and honor property hooks. Foreach reference targets retain their binding rules, enum uniqueness keeps object identity, and streams can seek and read payloads at the compiler halt offset. Trait properties check compatible declarations before merging. MultipleIterator traverses generators together and direct assertions accept named arguments. Trait method composition resolves precedence, aliases, final methods and abstract obligations. Argument introspection reads live parameter values, and enum cases materialize when accessed. String offsets distinguish byte writes, invalid references and quiet reads. Throwable rendering converts the live message and handles exceptions raised by custom formatting. WeakMap validates object keys and supports live ordered iteration and indirect modification. SplObjectStorage keeps insertion order across serialization. Array callbacks validate arguments before iteration and filtering can pass values, keys or both. Compound append preserves ArrayAccess read and write order. The native ord contract preserves PHP error handling. Property writes evaluate names and operands in order and raise catchable PHP errors for invalid receivers. Array write paths can allocate nested append slots and preserve object identity through indexed receivers. Callable diagnostics use PHP's union and intersection ordering, and trait methods report their installed class. Literal parameter defaults are validated at declaration time. Nested property writes retain the receiver and member names across operand evaluation. By-reference calls evaluate unbindable arguments before raising PHP errors. Computed property names use PHP string conversion, and nested append can traverse an ArrayAccess offset returned by reference. Ordinary class constants and instance defaults retain their declaration scope until resolution. Circular constant lookups produce PHP errors and resolved values are cached. Non-instantiable declarations raise PHP errors through direct and reflective construction. Label jumps can enter a try or catch arm and retain exception handling and finally cleanup when leaving the protected region. Dynamic method callbacks preserve the selected inherited declaration, receiver identity and late static binding. Array forwarding binds named arguments and references to the resolved method. Shutdown callbacks retain the validated class scope and the live receiver when required. Protected calls use the inherited declaration for access checks, and indirect call failures report the matching PHP diagnostic. Writes to dimensions of call results evaluate the call and its keys before the right-hand side. Returned references update the original cell, and by-value arrays keep copy-on-write behavior. Reference returns bind static properties directly. A call result used as a reference argument evaluates its index before binding the selected cell, preserving aliases when the call returns by reference. Coalescing, compound assignment and increment operations evaluate call results and index expressions once, including overloaded offsets. Fibers retain evaluated arguments and resume with the original binder. Delegated iterators keep their pending operation through suspension. References in foreach use the unit interpreter when the bytecode path cannot prove that its source and destinations are independent. R106 still passes all 72 framework observations. The Release Rust suite passed 2781 tests.

## Español

**3895 de 4920 PHPT aprobados (79.17 %).** R106 suma 449 casos y conserva los 3446 de R105 por identidad y modo de arrays. Faltan 41 para los 3936 del 80 %.

Los hooks se ejecutan al leer propiedades con foreach y get_object_vars. El cursor conserva las referencias a propiedades. Los hooks heredados comprueban la varianza de tipos y las llamadas al padre enlazan argumentos nombrados. El acceso indirecto resuelve los nombres calculados en el ámbito activo. Las constantes de clase con nombre calculado respetan el orden de evaluación. ArrayIterator conserva las referencias vivas de propiedades tipadas al recorrer objetos. Las expresiones compuestas de generadores conservan el orden al reanudarse y el ámbito del método. Las importaciones globales redundantes emiten su aviso durante la compilación. Las propiedades estáticas comprueban su inicialización, sus asignaciones tipadas y sus referencias. array_walk modifica campos vivos de objetos y las trazas de generadores conservan la ubicación del foreach. La asignación con ??= evalúa una sola vez los nombres de miembros y los índices. El motor de unidades implementa strtok y similar_text sobre bytes, cursores mutables de arrays y callbacks de ticks. Las clases anónimas conservan su nombre léxico e identidad. SplObjectStorage serializa y restaura sus entradas en orden y conserva la identidad de los objetos. Los constructores de excepciones validan sus argumentos y respetan los hooks de propiedades. Foreach aplica las reglas de enlace por referencia, la deduplicación de enums conserva su identidad y los streams permiten leer desde la posición de cierre del compilador. Las propiedades de traits comprueban si sus declaraciones son compatibles antes de combinarlas. MultipleIterator recorre generadores juntos y assert admite argumentos nombrados. La composición de métodos de traits resuelve precedencia, alias, métodos finales y obligaciones abstractas. La introspección lee los valores actuales de los parámetros y los casos de enum se materializan cuando se accede a ellos. Los índices de strings distinguen escrituras por byte, referencias inválidas y lecturas silenciosas. Al mostrar excepciones se convierte el mensaje actual y se procesan los errores que surjan durante el formato. WeakMap valida claves de objeto y permite iteración ordenada con cambios en curso y modificaciones indirectas. SplObjectStorage conserva el orden de inserción al serializar. Las funciones de arrays validan el callback antes de recorrerlos y el filtrado puede pasar valores, claves o ambos. Las asignaciones compuestas al anexar respetan el orden de lectura y escritura de ArrayAccess. Ord conserva el manejo de errores de PHP. Las escrituras de propiedades evalúan sus nombres y operandos en orden y emiten errores de PHP capturables si el receptor es inválido. Las rutas de arrays pueden anexar índices anidados y conservan la identidad del objeto al acceder por índice. Los diagnósticos de llamadas usan el orden de uniones e intersecciones de PHP y los métodos de traits identifican la clase que los incorpora. Los valores literales predeterminados se comprueban al declarar la función. Las escrituras en propiedades anidadas conservan el receptor y los nombres durante la evaluación de operandos. Las llamadas por referencia evalúan los argumentos que no se pueden enlazar antes de emitir el error de PHP. Los nombres calculados de propiedades usan la conversión a string de PHP y las escrituras anidadas pueden anexar a un índice que ArrayAccess devuelve por referencia. Las constantes de clase y los valores predeterminados de instancia conservan el ámbito de declaración hasta que se resuelven. Las referencias circulares emiten errores de PHP y los valores resueltos se reutilizan. Las declaraciones que no admiten instancias emiten errores de PHP al construirlas directamente o mediante reflexión. Los saltos por etiqueta pueden entrar en try o catch y conservan el manejo de excepciones y la ejecución de finally al salir del bloque protegido. Las llamadas dinámicas conservan el método heredado elegido, la identidad del receptor y la resolución estática tardía. El reenvío desde un array vincula los argumentos nombrados y las referencias al método resuelto. Los callbacks de cierre conservan el ámbito validado y el receptor vivo cuando hace falta. Las llamadas protegidas comprueban el acceso en la declaración heredada y las llamadas indirectas emiten el diagnóstico de PHP correspondiente. Las escrituras en índices de resultados de llamadas evalúan la llamada y sus índices antes del lado derecho. Las referencias devueltas actualizan la celda original y los arrays devueltos por valor conservan la copia al escribir. Los retornos por referencia enlazan directamente las propiedades estáticas. Al pasar un índice de un valor devuelto por una llamada como argumento por referencia, se evalúa el índice antes de enlazar la celda y se conservan los alias del retorno. La asignación por coalescencia, las asignaciones compuestas y los incrementos evalúan una sola vez la llamada y sus índices, incluidos los accesos sobrecargados. Las fibers conservan los argumentos evaluados y reanudan la llamada con el enlazador original. Los iteradores delegados retienen la operación pendiente durante la suspensión. El intérprete ejecuta foreach por referencia cuando el bytecode no puede demostrar la independencia entre origen y destinos. Pasaron las 72 comprobaciones de frameworks y 2781 pruebas en Rust Release.

## Additional INI settings / Ajustes INI adicionales

The expanded harness reproduces 49 further cases with PHP 8.4.27 before running each case in both array modes. R106 and R105 pass 38 and 31 respectively under the expanded profile. These passes cover the additional harness profile. The comparison against the original R105 run still retains all 3,446 passing cases.

El arnés ampliado reproduce 49 casos adicionales con PHP 8.4.27 antes de ejecutarlos en ambos modos de arrays. R106 y R105 aprueban 38 y 31, respectivamente, con el perfil ampliado. Estas aprobaciones corresponden al perfil adicional del arnés. Se conservan los 3.446 casos aprobados en la ejecución original de R105.

## Preconditions / Condiciones de ejecución

The harness runs the original SKIPIF of 38 cases under PHP 8.4.27 and both array modes before running FILE. R106 passes 24 of these cases. R105 passed 14 of the previously verified architecture cases.

El arnés ejecuta el SKIPIF original de 38 casos en PHP 8.4.27 y en ambos modos de arrays antes de ejecutar FILE. R106 aprueba 24 de esos casos. R105 aprobó 14 de los casos de arquitectura verificados previamente.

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
| `control` | 2.063 | 2.072 | 5.882 | +0.47% | -64.77% |
| `suma` | 5.816 | 5.917 | 6.558 | +1.74% | -9.78% |
| `funcion` | 4.322 | 4.328 | 6.446 | +0.15% | -32.85% |
| `propiedad` | 5.115 | 5.192 | 6.224 | +1.50% | -16.58% |
| `array` | 6.266 | 6.329 | 6.434 | +1.01% | -1.64% |
| `anidada` | 3.835 | 3.869 | 7.387 | +0.89% | -47.63% |
| `compuesta` | 7.527 | 7.664 | 8.981 | +1.82% | -14.66% |
| `referencia` | 4.321 | 4.435 | 8.288 | +2.65% | -46.48% |
| `expresion_unidad` | 3.205 | 3.241 | 7.840 | +1.12% | -58.66% |
| `metodo_unidad` | 6.301 | 7.098 | 7.970 | +12.65% | -10.94% |
| `polimorfico` | 11.175 | 13.241 | 7.857 | +18.49% | +68.53% |
| `clases` | 8.286 | 9.117 | 7.629 | +10.04% | +19.50% |
| `alternancia` | 11.310 | 13.233 | 7.898 | +17.01% | +67.56% |
| `inclusiones` | 11.912 | 12.208 | 10.952 | +2.48% | +11.47% |
| `closure_directa` | 12.947 | 13.858 | 7.844 | +7.04% | +76.67% |
| `packed_unidad` | 5.621 | 5.899 | 6.444 | +7.69% | -8.46% |
| `mixed_unidad` | 5.678 | 6.087 | 6.194 | +7.31% | -1.71% |

### 95th percentile / Percentil 95

| CLI load / Carga | R105 (ms) | R106 (ms) | PHP 8.4.27 (ms) |
|---|---:|---:|---:|
| `control` | 2.626 | 2.551 | 6.641 |
| `suma` | 6.525 | 7.892 | 7.101 |
| `funcion` | 5.002 | 4.977 | 6.988 |
| `propiedad` | 5.750 | 5.930 | 6.800 |
| `array` | 6.883 | 6.961 | 6.972 |
| `anidada` | 4.343 | 4.419 | 8.775 |
| `compuesta` | 7.845 | 8.257 | 9.489 |
| `referencia` | 5.004 | 4.897 | 9.571 |
| `expresion_unidad` | 3.764 | 3.521 | 8.494 |
| `metodo_unidad` | 7.011 | 8.363 | 8.939 |
| `polimorfico` | 12.799 | 14.614 | 8.821 |
| `clases` | 9.102 | 9.911 | 8.148 |
| `alternancia` | 12.194 | 13.910 | 8.416 |
| `inclusiones` | 13.033 | 12.725 | 11.826 |
| `closure_directa` | 14.367 | 15.141 | 8.463 |
| `packed_unidad` | 6.165 | 6.655 | 7.080 |
| `mixed_unidad` | 6.343 | 6.768 | 6.907 |

In the lab, the benchmark evidence includes raw samples, A/A controls and peak RSS.

La evidencia del laboratorio conserva muestras, controles A/A y picos de RSS.

Release CLI SHA-256 / SHA-256 de la CLI Release `61dafe3eb15771a10d6265c89a1d09335f0d9fdae86bee58a9370c52072b0aa0`.
