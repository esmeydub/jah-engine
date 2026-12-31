# R106 · Compatibility checkpoints / Avances de compatibilidad

Base R105 `1df7a98` · R106 `f5eb34a`

## English

**3,656 of 4,920 PHPT pass (74.31%).** R106 adds 210 cases so far. All 3,446 R105 passes were retained by identity and array mode. The 80% goal requires 3,936 passes. 280 remain.

Hooks run when iteration or get_object_vars reads a property. The iteration cursor also preserves property references. Inherited hooks check type variance and parent hook calls bind named arguments. Indirect variable access resolves computed names in the active frame. Computed class constant names follow class and expression evaluation order. Object-backed ArrayIterator preserves live typed property references. Compound generator expressions resume in order and preserve method scope. Ineffective global imports report their compile-time warning. Static properties check initialization, typed writes and aliases. Array walking updates live object fields, and generator traces retain the foreach call site. Coalescing assignment evaluates member names and offset expressions once. The unit runtime implements byte-oriented strtok and similar_text, mutable array cursors, and tick callbacks. Anonymous classes preserve lexical names and identity. SplObjectStorage serializes and restores its ordered payload with object identity intact. Native exception constructors validate arguments and honor property hooks. Foreach reference targets retain their binding rules, enum uniqueness keeps object identity, and streams can seek and read payloads at the compiler halt offset. Trait properties check compatible declarations before merging. MultipleIterator traverses generators together and direct assertions accept named arguments. Trait method composition resolves precedence, aliases, final methods and abstract obligations. Argument introspection reads live parameter values, and enum cases materialize when accessed. String offsets distinguish byte writes, invalid references and quiet reads. Throwable rendering converts the live message and handles exceptions raised by custom formatting. WeakMap validates object keys and supports live ordered iteration and indirect modification. SplObjectStorage keeps insertion order across serialization. Array callbacks validate arguments before iteration and filtering can pass values, keys or both. Compound append preserves ArrayAccess read and write order. The native ord contract preserves PHP error handling. Property writes evaluate names and operands in order and raise catchable PHP errors for invalid receivers. Array write paths can allocate nested append slots and preserve object identity through indexed receivers. Callable diagnostics use PHP's union and intersection ordering, and trait methods report their installed class. Literal parameter defaults are validated at declaration time. Nested property writes retain the receiver and member names across operand evaluation. By-reference calls evaluate unbindable arguments before raising PHP errors. Computed property names use PHP string conversion, and nested append can traverse an ArrayAccess offset returned by reference. Ordinary class constants and instance defaults retain their declaration scope until resolution. Circular constant lookups produce PHP errors and resolved values are cached. Non-instantiable declarations raise PHP errors through direct and reflective construction. R106 still passes all 72 framework observations. The Release Rust suite passed 2781 tests.

## Español

**3656 de 4920 PHPT aprobados (74.31 %).** R106 suma 210 casos y conserva los 3446 de R105 por identidad y modo de arrays. Faltan 280 para los 3936 del 80 %.

Los hooks se ejecutan al leer propiedades con foreach y get_object_vars. El cursor conserva las referencias a propiedades. Los hooks heredados comprueban la varianza de tipos y las llamadas al padre enlazan argumentos nombrados. El acceso indirecto resuelve los nombres calculados en el ámbito activo. Las constantes de clase con nombre calculado respetan el orden de evaluación. ArrayIterator conserva las referencias vivas de propiedades tipadas al recorrer objetos. Las expresiones compuestas de generadores conservan el orden al reanudarse y el ámbito del método. Las importaciones globales redundantes emiten su aviso durante la compilación. Las propiedades estáticas comprueban su inicialización, sus asignaciones tipadas y sus referencias. array_walk modifica campos vivos de objetos y las trazas de generadores conservan la ubicación del foreach. La asignación con ??= evalúa una sola vez los nombres de miembros y los índices. El motor de unidades implementa strtok y similar_text sobre bytes, cursores mutables de arrays y callbacks de ticks. Las clases anónimas conservan su nombre léxico e identidad. SplObjectStorage serializa y restaura sus entradas en orden y conserva la identidad de los objetos. Los constructores de excepciones validan sus argumentos y respetan los hooks de propiedades. Foreach aplica las reglas de enlace por referencia, la deduplicación de enums conserva su identidad y los streams permiten leer desde la posición de cierre del compilador. Las propiedades de traits comprueban si sus declaraciones son compatibles antes de combinarlas. MultipleIterator recorre generadores juntos y assert admite argumentos nombrados. La composición de métodos de traits resuelve precedencia, alias, métodos finales y obligaciones abstractas. La introspección lee los valores actuales de los parámetros y los casos de enum se materializan cuando se accede a ellos. Los índices de strings distinguen escrituras por byte, referencias inválidas y lecturas silenciosas. Al mostrar excepciones se convierte el mensaje actual y se procesan los errores que surjan durante el formato. WeakMap valida claves de objeto y permite iteración ordenada con cambios en curso y modificaciones indirectas. SplObjectStorage conserva el orden de inserción al serializar. Las funciones de arrays validan el callback antes de recorrerlos y el filtrado puede pasar valores, claves o ambos. Las asignaciones compuestas al anexar respetan el orden de lectura y escritura de ArrayAccess. Ord conserva el manejo de errores de PHP. Las escrituras de propiedades evalúan sus nombres y operandos en orden y emiten errores de PHP capturables si el receptor es inválido. Las rutas de arrays pueden anexar índices anidados y conservan la identidad del objeto al acceder por índice. Los diagnósticos de llamadas usan el orden de uniones e intersecciones de PHP y los métodos de traits identifican la clase que los incorpora. Los valores literales predeterminados se comprueban al declarar la función. Las escrituras en propiedades anidadas conservan el receptor y los nombres durante la evaluación de operandos. Las llamadas por referencia evalúan los argumentos que no se pueden enlazar antes de emitir el error de PHP. Los nombres calculados de propiedades usan la conversión a string de PHP y las escrituras anidadas pueden anexar a un índice que ArrayAccess devuelve por referencia. Las constantes de clase y los valores predeterminados de instancia conservan el ámbito de declaración hasta que se resuelven. Las referencias circulares emiten errores de PHP y los valores resueltos se reutilizan. Las declaraciones que no admiten instancias emiten errores de PHP al construirlas directamente o mediante reflexión. Pasaron las 72 comprobaciones de frameworks y 2781 pruebas en Rust Release.

## Execution time / Tiempo de ejecución

The table reports median elapsed milliseconds for fresh CLI processes. Each load uses 48 samples per engine, checks output and applies a 5% A/A threshold on R105. Positive deltas indicate longer times.

La tabla muestra la mediana en milisegundos por proceso nuevo. Cada carga usa 48 muestras por motor, verifica la salida y aplica un umbral A/A del 5 % sobre R105. Las diferencias positivas indican mayor tiempo.

| CLI load / Carga | R105 | R106 | PHP 8.4.27 | R106 vs R105 | R106 vs PHP |
|---|---:|---:|---:|---:|---:|
| `control` | — | — | — | Inconclusive / Inconclusa | — |
| `suma` | 7.184 | 7.502 | 9.880 | +4.44% | -24.06% |
| `funcion` | 5.680 | 5.555 | 10.227 | -2.21% | -45.69% |
| `propiedad` | 5.601 | 5.727 | 6.952 | +2.23% | -17.62% |
| `array` | 7.695 | 7.633 | 9.230 | -0.80% | -17.30% |
| `anidada` | — | — | — | Inconclusive / Inconclusa | — |
| `compuesta` | 7.076 | 6.935 | 9.835 | -1.98% | -29.48% |
| `referencia` | 4.396 | 4.551 | 9.325 | +3.54% | -51.20% |
| `expresion_unidad` | 3.817 | 3.786 | 9.120 | -0.83% | -58.49% |
| `metodo_unidad` | 6.621 | 6.824 | 9.562 | +3.06% | -28.63% |
| `polimorfico` | 9.789 | 10.682 | 9.531 | +9.12% | +12.08% |
| `clases` | 7.718 | 7.900 | 9.345 | +2.35% | -15.46% |
| `alternancia` | 9.878 | 10.684 | 9.390 | +8.16% | +13.78% |
| `inclusiones` | 10.498 | 10.676 | 12.314 | +1.69% | -13.31% |
| `closure_directa` | 11.485 | 11.978 | 9.700 | +4.30% | +23.49% |
| `packed_unidad` | 6.464 | 6.496 | 9.061 | +2.37% | -27.18% |
| `mixed_unidad` | 6.930 | 7.403 | 9.003 | +6.83% | -17.77% |

### 95th percentile / Percentil 95

| CLI load / Carga | R105 (ms) | R106 (ms) | PHP 8.4.27 (ms) |
|---|---:|---:|---:|
| `control` | — | — | — |
| `suma` | 8.194 | 8.423 | 12.163 |
| `funcion` | 6.986 | 6.821 | 13.806 |
| `propiedad` | 6.675 | 7.274 | 9.126 |
| `array` | 8.806 | 8.413 | 12.253 |
| `anidada` | — | — | — |
| `compuesta` | 8.329 | 8.073 | 13.648 |
| `referencia` | 5.499 | 5.591 | 11.492 |
| `expresion_unidad` | 5.002 | 4.958 | 11.112 |
| `metodo_unidad` | 7.657 | 8.148 | 11.226 |
| `polimorfico` | 11.454 | 11.710 | 11.957 |
| `clases` | 8.678 | 9.091 | 11.571 |
| `alternancia` | 12.398 | 12.063 | 13.155 |
| `inclusiones` | 11.683 | 11.754 | 14.429 |
| `closure_directa` | 12.650 | 13.435 | 11.874 |
| `packed_unidad` | 7.635 | 7.733 | 11.765 |
| `mixed_unidad` | 8.054 | 8.535 | 11.891 |

In the lab, the benchmark evidence includes raw samples, A/A controls and peak RSS.

La evidencia del laboratorio conserva muestras, controles A/A y picos de RSS.

Release CLI SHA-256 / SHA-256 de la CLI Release `1981b81de610799e9e9b8b0d347a76655b310be3fc1121eae726548244f6be04`.
