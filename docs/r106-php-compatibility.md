# R106 · Compatibility checkpoints / Avances de compatibilidad

Base R105 `1df7a98` · R106 `f4e36fd`

## English

**3,669 of 4,920 PHPT pass (74.57%).** R106 adds 223 cases so far. All 3,446 R105 passes were retained by identity and array mode. The 80% goal requires 3,936 passes. 267 remain.

Hooks run when iteration or get_object_vars reads a property. The iteration cursor also preserves property references. Inherited hooks check type variance and parent hook calls bind named arguments. Indirect variable access resolves computed names in the active frame. Computed class constant names follow class and expression evaluation order. Object-backed ArrayIterator preserves live typed property references. Compound generator expressions resume in order and preserve method scope. Ineffective global imports report their compile-time warning. Static properties check initialization, typed writes and aliases. Array walking updates live object fields, and generator traces retain the foreach call site. Coalescing assignment evaluates member names and offset expressions once. The unit runtime implements byte-oriented strtok and similar_text, mutable array cursors, and tick callbacks. Anonymous classes preserve lexical names and identity. SplObjectStorage serializes and restores its ordered payload with object identity intact. Native exception constructors validate arguments and honor property hooks. Foreach reference targets retain their binding rules, enum uniqueness keeps object identity, and streams can seek and read payloads at the compiler halt offset. Trait properties check compatible declarations before merging. MultipleIterator traverses generators together and direct assertions accept named arguments. Trait method composition resolves precedence, aliases, final methods and abstract obligations. Argument introspection reads live parameter values, and enum cases materialize when accessed. String offsets distinguish byte writes, invalid references and quiet reads. Throwable rendering converts the live message and handles exceptions raised by custom formatting. WeakMap validates object keys and supports live ordered iteration and indirect modification. SplObjectStorage keeps insertion order across serialization. Array callbacks validate arguments before iteration and filtering can pass values, keys or both. Compound append preserves ArrayAccess read and write order. The native ord contract preserves PHP error handling. Property writes evaluate names and operands in order and raise catchable PHP errors for invalid receivers. Array write paths can allocate nested append slots and preserve object identity through indexed receivers. Callable diagnostics use PHP's union and intersection ordering, and trait methods report their installed class. Literal parameter defaults are validated at declaration time. Nested property writes retain the receiver and member names across operand evaluation. By-reference calls evaluate unbindable arguments before raising PHP errors. Computed property names use PHP string conversion, and nested append can traverse an ArrayAccess offset returned by reference. Ordinary class constants and instance defaults retain their declaration scope until resolution. Circular constant lookups produce PHP errors and resolved values are cached. Non-instantiable declarations raise PHP errors through direct and reflective construction. Label jumps can enter a try or catch arm and retain exception handling and finally cleanup when leaving the protected region. Dynamic method callbacks preserve the selected inherited declaration, receiver identity and late static binding. Array forwarding binds named arguments and references to the resolved method. R106 still passes all 72 framework observations. The Release Rust suite passed 2781 tests.

## Español

**3669 de 4920 PHPT aprobados (74.57 %).** R106 suma 223 casos y conserva los 3446 de R105 por identidad y modo de arrays. Faltan 267 para los 3936 del 80 %.

Los hooks se ejecutan al leer propiedades con foreach y get_object_vars. El cursor conserva las referencias a propiedades. Los hooks heredados comprueban la varianza de tipos y las llamadas al padre enlazan argumentos nombrados. El acceso indirecto resuelve los nombres calculados en el ámbito activo. Las constantes de clase con nombre calculado respetan el orden de evaluación. ArrayIterator conserva las referencias vivas de propiedades tipadas al recorrer objetos. Las expresiones compuestas de generadores conservan el orden al reanudarse y el ámbito del método. Las importaciones globales redundantes emiten su aviso durante la compilación. Las propiedades estáticas comprueban su inicialización, sus asignaciones tipadas y sus referencias. array_walk modifica campos vivos de objetos y las trazas de generadores conservan la ubicación del foreach. La asignación con ??= evalúa una sola vez los nombres de miembros y los índices. El motor de unidades implementa strtok y similar_text sobre bytes, cursores mutables de arrays y callbacks de ticks. Las clases anónimas conservan su nombre léxico e identidad. SplObjectStorage serializa y restaura sus entradas en orden y conserva la identidad de los objetos. Los constructores de excepciones validan sus argumentos y respetan los hooks de propiedades. Foreach aplica las reglas de enlace por referencia, la deduplicación de enums conserva su identidad y los streams permiten leer desde la posición de cierre del compilador. Las propiedades de traits comprueban si sus declaraciones son compatibles antes de combinarlas. MultipleIterator recorre generadores juntos y assert admite argumentos nombrados. La composición de métodos de traits resuelve precedencia, alias, métodos finales y obligaciones abstractas. La introspección lee los valores actuales de los parámetros y los casos de enum se materializan cuando se accede a ellos. Los índices de strings distinguen escrituras por byte, referencias inválidas y lecturas silenciosas. Al mostrar excepciones se convierte el mensaje actual y se procesan los errores que surjan durante el formato. WeakMap valida claves de objeto y permite iteración ordenada con cambios en curso y modificaciones indirectas. SplObjectStorage conserva el orden de inserción al serializar. Las funciones de arrays validan el callback antes de recorrerlos y el filtrado puede pasar valores, claves o ambos. Las asignaciones compuestas al anexar respetan el orden de lectura y escritura de ArrayAccess. Ord conserva el manejo de errores de PHP. Las escrituras de propiedades evalúan sus nombres y operandos en orden y emiten errores de PHP capturables si el receptor es inválido. Las rutas de arrays pueden anexar índices anidados y conservan la identidad del objeto al acceder por índice. Los diagnósticos de llamadas usan el orden de uniones e intersecciones de PHP y los métodos de traits identifican la clase que los incorpora. Los valores literales predeterminados se comprueban al declarar la función. Las escrituras en propiedades anidadas conservan el receptor y los nombres durante la evaluación de operandos. Las llamadas por referencia evalúan los argumentos que no se pueden enlazar antes de emitir el error de PHP. Los nombres calculados de propiedades usan la conversión a string de PHP y las escrituras anidadas pueden anexar a un índice que ArrayAccess devuelve por referencia. Las constantes de clase y los valores predeterminados de instancia conservan el ámbito de declaración hasta que se resuelven. Las referencias circulares emiten errores de PHP y los valores resueltos se reutilizan. Las declaraciones que no admiten instancias emiten errores de PHP al construirlas directamente o mediante reflexión. Los saltos por etiqueta pueden entrar en try o catch y conservan el manejo de excepciones y la ejecución de finally al salir del bloque protegido. Las llamadas dinámicas conservan el método heredado elegido, la identidad del receptor y la resolución estática tardía. El reenvío desde un array vincula los argumentos nombrados y las referencias al método resuelto. Pasaron las 72 comprobaciones de frameworks y 2781 pruebas en Rust Release.

## Execution time / Tiempo de ejecución

The table reports median elapsed milliseconds for fresh CLI processes. Each load uses 48 samples per engine, checks output and applies a 5% A/A threshold on R105. Positive deltas indicate longer times.

La tabla muestra la mediana en milisegundos por proceso nuevo. Cada carga usa 48 muestras por motor, verifica la salida y aplica un umbral A/A del 5 % sobre R105. Las diferencias positivas indican mayor tiempo.

| CLI load / Carga | R105 | R106 | PHP 8.4.27 | R106 vs R105 | R106 vs PHP |
|---|---:|---:|---:|---:|---:|
| `control` | 3.032 | 3.062 | 8.183 | +0.98% | -62.59% |
| `suma` | 6.807 | 6.805 | 9.275 | -0.04% | -26.63% |
| `funcion` | 5.356 | 5.309 | 8.932 | -0.88% | -40.56% |
| `propiedad` | 6.487 | 6.424 | 9.076 | -0.98% | -29.23% |
| `array` | 7.261 | 7.415 | 9.178 | +2.12% | -19.20% |
| `anidada` | 4.577 | 4.554 | 9.346 | -0.52% | -51.28% |
| `compuesta` | 7.015 | 6.896 | 9.810 | -1.70% | -29.70% |
| `referencia` | 4.451 | 4.490 | 8.905 | +0.88% | -49.58% |
| `expresion_unidad` | 3.627 | 3.704 | 8.603 | +2.13% | -56.95% |
| `metodo_unidad` | 5.698 | 6.124 | 8.315 | +7.47% | -26.35% |
| `polimorfico` | 9.879 | 10.440 | 8.741 | +5.68% | +19.44% |
| `clases` | 7.193 | 7.652 | 8.416 | +6.38% | -9.08% |
| `alternancia` | 9.521 | 10.210 | 8.368 | +7.24% | +22.02% |
| `inclusiones` | 10.158 | 10.345 | 11.040 | +1.84% | -6.30% |
| `closure_directa` | 10.816 | 11.566 | 8.335 | +6.93% | +38.78% |
| `packed_unidad` | 6.378 | 6.505 | 8.852 | +2.70% | -27.08% |
| `mixed_unidad` | 6.546 | 6.948 | 8.463 | +6.15% | -17.69% |

### 95th percentile / Percentil 95

| CLI load / Carga | R105 (ms) | R106 (ms) | PHP 8.4.27 (ms) |
|---|---:|---:|---:|
| `control` | 4.259 | 4.725 | 15.797 |
| `suma` | 7.988 | 8.107 | 12.420 |
| `funcion` | 6.639 | 5.825 | 14.690 |
| `propiedad` | 8.127 | 7.972 | 11.066 |
| `array` | 8.635 | 8.530 | 16.985 |
| `anidada` | 5.747 | 5.333 | 13.490 |
| `compuesta` | 12.144 | 8.323 | 12.435 |
| `referencia` | 5.497 | 5.553 | 17.333 |
| `expresion_unidad` | 4.856 | 4.792 | 20.212 |
| `metodo_unidad` | 7.933 | 9.232 | 10.907 |
| `polimorfico` | 11.424 | 12.014 | 17.903 |
| `clases` | 9.137 | 8.916 | 11.066 |
| `alternancia` | 10.634 | 13.316 | 17.685 |
| `inclusiones` | 11.128 | 11.844 | 12.888 |
| `closure_directa` | 11.900 | 12.877 | 17.307 |
| `packed_unidad` | 7.624 | 7.514 | 12.568 |
| `mixed_unidad` | 7.424 | 8.002 | 11.806 |

In the lab, the benchmark evidence includes raw samples, A/A controls and peak RSS.

La evidencia del laboratorio conserva muestras, controles A/A y picos de RSS.

Release CLI SHA-256 / SHA-256 de la CLI Release `ab5e0e4e06c79289a941eeafa9e3c8f3a15b18994ddac22dcf60f99dd3c16043`.
