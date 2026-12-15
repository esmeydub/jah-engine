# F07 — Contexto de asignación simple por dimensión — candidata 0.51.0

Base publicada: 0.50.0, TAR SHA-256 `0df44f2757ebc5b0694f7399c12d8e66b5a9613c18790ec210da843b8b74aa38`.

## Contrato de implementación

`DimensionAssign` representa asignación simple explícita con índice final, como sentencia, desde variable o propiedad estática simple, con padres de array explícitos. El compilador sigue usando las instrucciones anteriores para literales, append, coalesce y read-modify-write. La ruta numérica no es elegible para esta instrucción. La validación estructural cubre raíz, RHS, índice, padres y longitud del nombre aun si la instrucción es inalcanzable. Se conservan límites de profundidad, metadatos de arrays y validaciones existentes.

`execution/dimension_assign.rs` conserva el índice final como Value hasta que conoce el tipo del contenedor. Los padres se normalizan como claves de array. En array o raíz nula/indefinida conserva la semántica anterior de escritura/autovivificación. En ByteString terminal utiliza clasificación de offset compartida con lectura, no la normalización de claves de array. Una cadena como padre intermedio se rechaza. La escritura sobre alias de variable o propiedad usa el destino mutable ya existente del heap.

`ByteString::write_offset` permite sustituir byte existente o crecer con ASCII 0x20 hasta el índice. Usa `set_byte` para posiciones existentes; si es exclusiva, reserva antes de resize; si compartida, reserva una nueva copia y publica tras completarla. El índice se comprueba antes de reservar. Coste lógico: 1 + crecimiento + longitud previa cuando hay compartición o puede ser necesaria reubicación de capacidad. El presupuesto es el mismo acumulado de 64 Mi unidades de `string_operation_work`, compartido entre marcos, e incluye el trabajo de clasificación textual. No mide RAM, RSS o tiempo real. No contabiliza aún todo el coste de COW de tablas padre, limitación preexistente del motor. La ruta anidada mantiene reconstrucción COW y metadatos de arrays; no se afirma eliminación de copias en padres ni reducción de tiempo.

## Alcance positivo

Índice Int o cadena numérica completa clasificada Int, negativo dentro del rango; resultado de escritura de exactamente un byte (Bytes len=1, Int 0..9, Bool true). Crecimiento hasta límite local, espacios ASCII, NUL y bytes no UTF-8. Variable, alias, propiedad simple y ruta de arrays terminada en cadena. Arrays ordinarios conservan claves y reglas existentes. No se permite mutación de un offset de cadena como referencia.

## Alcance pendiente

Diagnósticos PHP exactos, RHS multibyte (warning y primer byte en PHP), RHS vacío (error PHP), otros tipos/coerciones (incluido float), índice negativo fuera de rango (warning en PHP), asignación como expresión, append de cadena, compound/++/--/??= que necesitan escribir sobre cadena, referencia a offset y padres cadena. Mantener rechazo explícito; no afirmar paridad de diagnósticos. El rechazo de operaciones compuestas no cambia su implementación heredada; no introduce permiso nuevo de escritura. Las referencias a elementos de arrays, reducción de COW artificial de padres, AST, clases completas y presupuesto integral quedan pendientes. No se añade una capa externa ni unsafe ni dependencia.

## Validación

- 13 contratos Rust nuevos de integración + 2 unitarios de presupuesto y 1 contrato positivo que sustituye exactamente el rechazo antiguo de escritura (conservando negativos restantes).
- 207 programas positivos nuevos con oráculo PHP auxiliar; 414 ejecuciones diferenciales previstas en dos modos y 16 rechazos x 2. La prueba previa de lectura pasa a incluir una escritura positiva, en vez de un rechazo obsoleto.
- 252 observaciones descriptivas previstas (4 cargas, 3 tamaños, 7 repeticiones, 3 modos), sin convertirlas en puertas de superioridad ni relajar las obligatorias. Las doce expectativas de benchmark se comprobaron sobre PHP auxiliar.
- Se conserva íntegro el protocolo de regresión y las herramientas de medición anteriores. Publicación requiere Rust debug/release/doc, PHP oficial 8.4.27, todas las pruebas y puertas de no regresión. No se ha compilado Rust en el entorno de preparación; la validación real queda pendiente. PHP auxiliar 8.4.24 solo verifica expectativas de los programas positivos.
