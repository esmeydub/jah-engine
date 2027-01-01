# R106 · Compatibility checkpoints / Avances de compatibilidad

Base R105 `1df7a98` · R106 `8a75e71`

## English

**3,840 of 4,920 PHPT pass (78.05%).** R106 adds 394 cases so far. All 3,446 R105 passes were retained by identity and array mode. The 80% goal requires 3,936 passes. 96 remain.

Hooks run when iteration or get_object_vars reads a property. The iteration cursor also preserves property references. Inherited hooks check type variance and parent hook calls bind named arguments. Indirect variable access resolves computed names in the active frame. Computed class constant names follow class and expression evaluation order. Object-backed ArrayIterator preserves live typed property references. Compound generator expressions resume in order and preserve method scope. Ineffective global imports report their compile-time warning. Static properties check initialization, typed writes and aliases. Array walking updates live object fields, and generator traces retain the foreach call site. Coalescing assignment evaluates member names and offset expressions once. The unit runtime implements byte-oriented strtok and similar_text, mutable array cursors, and tick callbacks. Anonymous classes preserve lexical names and identity. SplObjectStorage serializes and restores its ordered payload with object identity intact. Native exception constructors validate arguments and honor property hooks. Foreach reference targets retain their binding rules, enum uniqueness keeps object identity, and streams can seek and read payloads at the compiler halt offset. Trait properties check compatible declarations before merging. MultipleIterator traverses generators together and direct assertions accept named arguments. Trait method composition resolves precedence, aliases, final methods and abstract obligations. Argument introspection reads live parameter values, and enum cases materialize when accessed. String offsets distinguish byte writes, invalid references and quiet reads. Throwable rendering converts the live message and handles exceptions raised by custom formatting. WeakMap validates object keys and supports live ordered iteration and indirect modification. SplObjectStorage keeps insertion order across serialization. Array callbacks validate arguments before iteration and filtering can pass values, keys or both. Compound append preserves ArrayAccess read and write order. The native ord contract preserves PHP error handling. Property writes evaluate names and operands in order and raise catchable PHP errors for invalid receivers. Array write paths can allocate nested append slots and preserve object identity through indexed receivers. Callable diagnostics use PHP's union and intersection ordering, and trait methods report their installed class. Literal parameter defaults are validated at declaration time. Nested property writes retain the receiver and member names across operand evaluation. By-reference calls evaluate unbindable arguments before raising PHP errors. Computed property names use PHP string conversion, and nested append can traverse an ArrayAccess offset returned by reference. Ordinary class constants and instance defaults retain their declaration scope until resolution. Circular constant lookups produce PHP errors and resolved values are cached. Non-instantiable declarations raise PHP errors through direct and reflective construction. Label jumps can enter a try or catch arm and retain exception handling and finally cleanup when leaving the protected region. Dynamic method callbacks preserve the selected inherited declaration, receiver identity and late static binding. Array forwarding binds named arguments and references to the resolved method. Shutdown callbacks retain the validated class scope and the live receiver when required. Protected calls use the inherited declaration for access checks, and indirect call failures report the matching PHP diagnostic. Writes to dimensions of call results evaluate the call and its keys before the right-hand side. Returned references update the original cell, and by-value arrays keep copy-on-write behavior. Reference returns bind static properties directly. A call result used as a reference argument evaluates its index before binding the selected cell, preserving aliases when the call returns by reference. Coalescing, compound assignment and increment operations evaluate call results and index expressions once, including overloaded offsets. Suspended generator frames and pending operands are reached through their owning generator during cycle collection. Pending finally blocks run before a collected generator releases its frame. PHP 8.4 exit/die callable expressions use the native signature, and assertion diagnostics render the lowered exit call. R106 still passes all 72 framework observations. The Release Rust suite passed 2781 tests.

## Español

**3840 de 4920 PHPT aprobados (78.05 %).** R106 suma 394 casos y conserva los 3446 de R105 por identidad y modo de arrays. Faltan 96 para los 3936 del 80 %.

Los hooks se ejecutan al leer propiedades con foreach y get_object_vars. El cursor conserva las referencias a propiedades. Los hooks heredados comprueban la varianza de tipos y las llamadas al padre enlazan argumentos nombrados. El acceso indirecto resuelve los nombres calculados en el ámbito activo. Las constantes de clase con nombre calculado respetan el orden de evaluación. ArrayIterator conserva las referencias vivas de propiedades tipadas al recorrer objetos. Las expresiones compuestas de generadores conservan el orden al reanudarse y el ámbito del método. Las importaciones globales redundantes emiten su aviso durante la compilación. Las propiedades estáticas comprueban su inicialización, sus asignaciones tipadas y sus referencias. array_walk modifica campos vivos de objetos y las trazas de generadores conservan la ubicación del foreach. La asignación con ??= evalúa una sola vez los nombres de miembros y los índices. El motor de unidades implementa strtok y similar_text sobre bytes, cursores mutables de arrays y callbacks de ticks. Las clases anónimas conservan su nombre léxico e identidad. SplObjectStorage serializa y restaura sus entradas en orden y conserva la identidad de los objetos. Los constructores de excepciones validan sus argumentos y respetan los hooks de propiedades. Foreach aplica las reglas de enlace por referencia, la deduplicación de enums conserva su identidad y los streams permiten leer desde la posición de cierre del compilador. Las propiedades de traits comprueban si sus declaraciones son compatibles antes de combinarlas. MultipleIterator recorre generadores juntos y assert admite argumentos nombrados. La composición de métodos de traits resuelve precedencia, alias, métodos finales y obligaciones abstractas. La introspección lee los valores actuales de los parámetros y los casos de enum se materializan cuando se accede a ellos. Los índices de strings distinguen escrituras por byte, referencias inválidas y lecturas silenciosas. Al mostrar excepciones se convierte el mensaje actual y se procesan los errores que surjan durante el formato. WeakMap valida claves de objeto y permite iteración ordenada con cambios en curso y modificaciones indirectas. SplObjectStorage conserva el orden de inserción al serializar. Las funciones de arrays validan el callback antes de recorrerlos y el filtrado puede pasar valores, claves o ambos. Las asignaciones compuestas al anexar respetan el orden de lectura y escritura de ArrayAccess. Ord conserva el manejo de errores de PHP. Las escrituras de propiedades evalúan sus nombres y operandos en orden y emiten errores de PHP capturables si el receptor es inválido. Las rutas de arrays pueden anexar índices anidados y conservan la identidad del objeto al acceder por índice. Los diagnósticos de llamadas usan el orden de uniones e intersecciones de PHP y los métodos de traits identifican la clase que los incorpora. Los valores literales predeterminados se comprueban al declarar la función. Las escrituras en propiedades anidadas conservan el receptor y los nombres durante la evaluación de operandos. Las llamadas por referencia evalúan los argumentos que no se pueden enlazar antes de emitir el error de PHP. Los nombres calculados de propiedades usan la conversión a string de PHP y las escrituras anidadas pueden anexar a un índice que ArrayAccess devuelve por referencia. Las constantes de clase y los valores predeterminados de instancia conservan el ámbito de declaración hasta que se resuelven. Las referencias circulares emiten errores de PHP y los valores resueltos se reutilizan. Las declaraciones que no admiten instancias emiten errores de PHP al construirlas directamente o mediante reflexión. Los saltos por etiqueta pueden entrar en try o catch y conservan el manejo de excepciones y la ejecución de finally al salir del bloque protegido. Las llamadas dinámicas conservan el método heredado elegido, la identidad del receptor y la resolución estática tardía. El reenvío desde un array vincula los argumentos nombrados y las referencias al método resuelto. Los callbacks de cierre conservan el ámbito validado y el receptor vivo cuando hace falta. Las llamadas protegidas comprueban el acceso en la declaración heredada y las llamadas indirectas emiten el diagnóstico de PHP correspondiente. Las escrituras en índices de resultados de llamadas evalúan la llamada y sus índices antes del lado derecho. Las referencias devueltas actualizan la celda original y los arrays devueltos por valor conservan la copia al escribir. Los retornos por referencia enlazan directamente las propiedades estáticas. Al pasar un índice de un valor devuelto por una llamada como argumento por referencia, se evalúa el índice antes de enlazar la celda y se conservan los alias del retorno. La asignación por coalescencia, las asignaciones compuestas y los incrementos evalúan una sola vez la llamada y sus índices, incluidos los accesos sobrecargados. La recolección de ciclos recorre los marcos suspendidos y operandos pendientes a partir de su generador. Los bloques finally pendientes se ejecutan antes de liberar el marco. Las expresiones que obtienen un callable de exit/die usan la firma nativa de PHP 8.4 y los diagnósticos de assert muestran la llamada resultante. Pasaron las 72 comprobaciones de frameworks y 2781 pruebas en Rust Release.

## Additional INI settings / Ajustes INI adicionales

The expanded harness reproduces 49 further cases with PHP 8.4.27 before running each case in both array modes. R106 and R105 pass 35 and 31 respectively under the expanded profile. These passes cover the additional harness profile. The comparison against the original R105 run still retains all 3,446 passing cases.

El arnés ampliado reproduce 49 casos adicionales con PHP 8.4.27 antes de ejecutarlos en ambos modos de arrays. R106 y R105 aprueban 35 y 31, respectivamente, con el perfil ampliado. Estas aprobaciones corresponden al perfil adicional del arnés. Se conservan los 3.446 casos aprobados en la ejecución original de R105.

## Preconditions / Condiciones de ejecución

The harness runs the original SKIPIF of 34 cases under PHP 8.4.27 and both array modes before running FILE. R106 passes 18 of these cases. R105 passed 14 of the previously verified architecture cases.

El arnés ejecuta el SKIPIF original de 34 casos en PHP 8.4.27 y en ambos modos de arrays antes de ejecutar FILE. R106 aprueba 18 de esos casos. R105 aprobó 14 de los casos de arquitectura verificados previamente.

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
| `control` | 2.038 | 2.157 | 6.162 | +5.82% | -65.00% |
| `suma` | 5.864 | 5.962 | 7.659 | +1.66% | -22.16% |
| `funcion` | 4.328 | 4.370 | 7.216 | +0.97% | -39.44% |
| `propiedad` | 5.322 | 5.359 | 6.864 | +0.70% | -21.92% |
| `array` | 6.300 | 6.523 | 6.866 | +3.53% | -5.01% |
| `anidada` | 3.472 | 3.601 | 6.896 | +3.72% | -47.77% |
| `compuesta` | 5.874 | 5.996 | 7.500 | +2.08% | -20.05% |
| `referencia` | 3.464 | 3.547 | 6.741 | +2.39% | -47.38% |
| `expresion_unidad` | 2.561 | 2.635 | 6.443 | +2.88% | -59.10% |
| `metodo_unidad` | 4.887 | 5.376 | 6.789 | +9.99% | -20.81% |
| `polimorfico` | 8.577 | 9.271 | 7.044 | +8.08% | +31.62% |
| `clases` | 6.354 | 6.807 | 6.975 | +7.12% | -2.41% |
| `alternancia` | 8.476 | 9.279 | 6.929 | +9.47% | +33.91% |
| `inclusiones` | 9.330 | 9.528 | 9.442 | +2.13% | +0.91% |
| `closure_directa` | 9.911 | 10.891 | 7.294 | +9.90% | +49.33% |
| `packed_unidad` | 5.360 | 5.918 | 6.726 | +10.40% | -13.01% |
| `mixed_unidad` | 5.668 | 6.079 | 6.769 | +8.06% | -10.19% |

### 95th percentile / Percentil 95

| CLI load / Carga | R105 (ms) | R106 (ms) | PHP 8.4.27 (ms) |
|---|---:|---:|---:|
| `control` | 2.903 | 3.232 | 8.318 |
| `suma` | 6.947 | 6.713 | 9.328 |
| `funcion` | 5.479 | 5.264 | 9.873 |
| `propiedad` | 6.333 | 6.136 | 9.064 |
| `array` | 7.469 | 7.764 | 9.465 |
| `anidada` | 4.368 | 4.516 | 8.763 |
| `compuesta` | 6.969 | 7.307 | 10.151 |
| `referencia` | 4.308 | 4.557 | 9.180 |
| `expresion_unidad` | 3.186 | 3.655 | 9.813 |
| `metodo_unidad` | 6.216 | 6.805 | 9.514 |
| `polimorfico` | 9.887 | 10.508 | 9.383 |
| `clases` | 7.416 | 7.453 | 10.115 |
| `alternancia` | 9.899 | 10.267 | 10.301 |
| `inclusiones` | 10.075 | 10.327 | 11.744 |
| `closure_directa` | 11.343 | 12.279 | 9.602 |
| `packed_unidad` | 6.320 | 7.026 | 9.157 |
| `mixed_unidad` | 6.585 | 7.151 | 9.307 |

In the lab, the benchmark evidence includes raw samples, A/A controls and peak RSS.

La evidencia del laboratorio conserva muestras, controles A/A y picos de RSS.

Release CLI SHA-256 / SHA-256 de la CLI Release `7acee8ed69c6b7beb4677ce037d2d5e9d24920b466217b963d989215fc7fa817`.
