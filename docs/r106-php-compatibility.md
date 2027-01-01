# R106 · Compatibility checkpoints / Avances de compatibilidad

Base R105 `1df7a98` · R106 `76cddb5`

## English

**3,661 of 4,920 PHPT pass (74.41%).** R106 adds 215 cases so far. All 3,446 R105 passes were retained by identity and array mode. The 80% goal requires 3,936 passes. 275 remain.

Hooks run when iteration or get_object_vars reads a property. The iteration cursor also preserves property references. Inherited hooks check type variance and parent hook calls bind named arguments. Indirect variable access resolves computed names in the active frame. Computed class constant names follow class and expression evaluation order. Object-backed ArrayIterator preserves live typed property references. Compound generator expressions resume in order and preserve method scope. Ineffective global imports report their compile-time warning. Static properties check initialization, typed writes and aliases. Array walking updates live object fields, and generator traces retain the foreach call site. Coalescing assignment evaluates member names and offset expressions once. The unit runtime implements byte-oriented strtok and similar_text, mutable array cursors, and tick callbacks. Anonymous classes preserve lexical names and identity. SplObjectStorage serializes and restores its ordered payload with object identity intact. Native exception constructors validate arguments and honor property hooks. Foreach reference targets retain their binding rules, enum uniqueness keeps object identity, and streams can seek and read payloads at the compiler halt offset. Trait properties check compatible declarations before merging. MultipleIterator traverses generators together and direct assertions accept named arguments. Trait method composition resolves precedence, aliases, final methods and abstract obligations. Argument introspection reads live parameter values, and enum cases materialize when accessed. String offsets distinguish byte writes, invalid references and quiet reads. Throwable rendering converts the live message and handles exceptions raised by custom formatting. WeakMap validates object keys and supports live ordered iteration and indirect modification. SplObjectStorage keeps insertion order across serialization. Array callbacks validate arguments before iteration and filtering can pass values, keys or both. Compound append preserves ArrayAccess read and write order. The native ord contract preserves PHP error handling. Property writes evaluate names and operands in order and raise catchable PHP errors for invalid receivers. Array write paths can allocate nested append slots and preserve object identity through indexed receivers. Callable diagnostics use PHP's union and intersection ordering, and trait methods report their installed class. Literal parameter defaults are validated at declaration time. Nested property writes retain the receiver and member names across operand evaluation. By-reference calls evaluate unbindable arguments before raising PHP errors. Computed property names use PHP string conversion, and nested append can traverse an ArrayAccess offset returned by reference. Ordinary class constants and instance defaults retain their declaration scope until resolution. Circular constant lookups produce PHP errors and resolved values are cached. Non-instantiable declarations raise PHP errors through direct and reflective construction. Label jumps can enter a try or catch arm and retain exception handling and finally cleanup when leaving the protected region. R106 still passes all 72 framework observations. The Release Rust suite passed 2781 tests.

## Español

**3661 de 4920 PHPT aprobados (74.41 %).** R106 suma 215 casos y conserva los 3446 de R105 por identidad y modo de arrays. Faltan 275 para los 3936 del 80 %.

Los hooks se ejecutan al leer propiedades con foreach y get_object_vars. El cursor conserva las referencias a propiedades. Los hooks heredados comprueban la varianza de tipos y las llamadas al padre enlazan argumentos nombrados. El acceso indirecto resuelve los nombres calculados en el ámbito activo. Las constantes de clase con nombre calculado respetan el orden de evaluación. ArrayIterator conserva las referencias vivas de propiedades tipadas al recorrer objetos. Las expresiones compuestas de generadores conservan el orden al reanudarse y el ámbito del método. Las importaciones globales redundantes emiten su aviso durante la compilación. Las propiedades estáticas comprueban su inicialización, sus asignaciones tipadas y sus referencias. array_walk modifica campos vivos de objetos y las trazas de generadores conservan la ubicación del foreach. La asignación con ??= evalúa una sola vez los nombres de miembros y los índices. El motor de unidades implementa strtok y similar_text sobre bytes, cursores mutables de arrays y callbacks de ticks. Las clases anónimas conservan su nombre léxico e identidad. SplObjectStorage serializa y restaura sus entradas en orden y conserva la identidad de los objetos. Los constructores de excepciones validan sus argumentos y respetan los hooks de propiedades. Foreach aplica las reglas de enlace por referencia, la deduplicación de enums conserva su identidad y los streams permiten leer desde la posición de cierre del compilador. Las propiedades de traits comprueban si sus declaraciones son compatibles antes de combinarlas. MultipleIterator recorre generadores juntos y assert admite argumentos nombrados. La composición de métodos de traits resuelve precedencia, alias, métodos finales y obligaciones abstractas. La introspección lee los valores actuales de los parámetros y los casos de enum se materializan cuando se accede a ellos. Los índices de strings distinguen escrituras por byte, referencias inválidas y lecturas silenciosas. Al mostrar excepciones se convierte el mensaje actual y se procesan los errores que surjan durante el formato. WeakMap valida claves de objeto y permite iteración ordenada con cambios en curso y modificaciones indirectas. SplObjectStorage conserva el orden de inserción al serializar. Las funciones de arrays validan el callback antes de recorrerlos y el filtrado puede pasar valores, claves o ambos. Las asignaciones compuestas al anexar respetan el orden de lectura y escritura de ArrayAccess. Ord conserva el manejo de errores de PHP. Las escrituras de propiedades evalúan sus nombres y operandos en orden y emiten errores de PHP capturables si el receptor es inválido. Las rutas de arrays pueden anexar índices anidados y conservan la identidad del objeto al acceder por índice. Los diagnósticos de llamadas usan el orden de uniones e intersecciones de PHP y los métodos de traits identifican la clase que los incorpora. Los valores literales predeterminados se comprueban al declarar la función. Las escrituras en propiedades anidadas conservan el receptor y los nombres durante la evaluación de operandos. Las llamadas por referencia evalúan los argumentos que no se pueden enlazar antes de emitir el error de PHP. Los nombres calculados de propiedades usan la conversión a string de PHP y las escrituras anidadas pueden anexar a un índice que ArrayAccess devuelve por referencia. Las constantes de clase y los valores predeterminados de instancia conservan el ámbito de declaración hasta que se resuelven. Las referencias circulares emiten errores de PHP y los valores resueltos se reutilizan. Las declaraciones que no admiten instancias emiten errores de PHP al construirlas directamente o mediante reflexión. Los saltos por etiqueta pueden entrar en try o catch y conservan el manejo de excepciones y la ejecución de finally al salir del bloque protegido. Pasaron las 72 comprobaciones de frameworks y 2781 pruebas en Rust Release.

## Execution time / Tiempo de ejecución

The table reports median elapsed milliseconds for fresh CLI processes. Each load uses 48 samples per engine, checks output and applies a 5% A/A threshold on R105. Positive deltas indicate longer times.

La tabla muestra la mediana en milisegundos por proceso nuevo. Cada carga usa 48 muestras por motor, verifica la salida y aplica un umbral A/A del 5 % sobre R105. Las diferencias positivas indican mayor tiempo.

| CLI load / Carga | R105 | R106 | PHP 8.4.27 | R106 vs R105 | R106 vs PHP |
|---|---:|---:|---:|---:|---:|
| `control` | 2.953 | 3.031 | 7.977 | +2.65% | -62.00% |
| `suma` | 6.583 | 6.551 | 7.365 | -0.49% | -11.04% |
| `funcion` | 5.203 | 5.453 | 9.367 | +4.80% | -41.79% |
| `propiedad` | 6.181 | 6.103 | 8.940 | -1.26% | -31.73% |
| `array` | 7.336 | 7.378 | 8.957 | +0.58% | -17.62% |
| `anidada` | 4.413 | 4.567 | 8.810 | +3.50% | -48.16% |
| `compuesta` | 6.794 | 7.102 | 9.511 | +4.54% | -25.32% |
| `referencia` | 4.458 | 4.442 | 8.672 | -0.36% | -48.78% |
| `expresion_unidad` | 3.581 | 3.859 | 8.489 | +7.76% | -54.54% |
| `metodo_unidad` | 6.270 | 6.463 | 8.614 | +3.08% | -24.97% |
| `polimorfico` | 9.664 | 10.388 | 8.301 | +7.48% | +25.14% |
| `clases` | 7.542 | 8.025 | 8.486 | +6.39% | -5.44% |
| `alternancia` | 9.277 | 10.224 | 8.385 | +10.21% | +21.93% |
| `inclusiones` | 9.910 | 10.234 | 10.609 | +3.27% | -3.53% |
| `closure_directa` | 10.860 | 11.947 | 8.381 | +10.02% | +42.56% |
| `packed_unidad` | 6.410 | 6.533 | 8.688 | +2.18% | -24.90% |
| `mixed_unidad` | 6.514 | 6.882 | 8.377 | +5.64% | -18.27% |

### 95th percentile / Percentil 95

| CLI load / Carga | R105 (ms) | R106 (ms) | PHP 8.4.27 (ms) |
|---|---:|---:|---:|
| `control` | 3.862 | 3.949 | 9.361 |
| `suma` | 7.240 | 7.796 | 10.416 |
| `funcion` | 6.444 | 7.768 | 13.153 |
| `propiedad` | 7.202 | 9.154 | 11.991 |
| `array` | 9.398 | 11.102 | 13.322 |
| `anidada` | 5.258 | 5.688 | 11.849 |
| `compuesta` | 8.358 | 8.194 | 18.152 |
| `referencia` | 5.329 | 5.461 | 10.780 |
| `expresion_unidad` | 4.630 | 4.916 | 18.022 |
| `metodo_unidad` | 7.260 | 9.288 | 14.325 |
| `polimorfico` | 12.473 | 11.804 | 14.813 |
| `clases` | 8.857 | 11.666 | 13.416 |
| `alternancia` | 13.226 | 11.730 | 17.517 |
| `inclusiones` | 10.997 | 12.038 | 15.551 |
| `closure_directa` | 11.708 | 14.604 | 11.067 |
| `packed_unidad` | 7.347 | 7.544 | 12.737 |
| `mixed_unidad` | 8.388 | 8.059 | 13.345 |

In the lab, the benchmark evidence includes raw samples, A/A controls and peak RSS.

La evidencia del laboratorio conserva muestras, controles A/A y picos de RSS.

Release CLI SHA-256 / SHA-256 de la CLI Release `a8a3d729336cabd8838336f44363e2765a9ff0464171426ac133b46592c54421`.
