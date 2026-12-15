# F07 — 0.58.0: propiedad local de temporales

Base exacta: 0.57.0, SHA-256 del TAR `ef1a2bba5ed6f7450e26448a313dee10eb4232ccb48bbc92700ad6858f93756a`.

## Referencia y alcance

Estudio de las fuentes oficiales aportadas de PHP 8.4.27, `Zend/zend_vm_def.h`: `ZEND_ASSIGN` (handler 22) delega el consumo de OP2 a `zend_assign_to_variable`; `ZEND_FREE` (handler 70) destruye TMPVAR; `ZEND_FE_FREE` es distinto. En nuestro motor, `Copy` comparte el valor y el registro fuente conserva su propietario hasta ser sobrescrito, limpiado explícitamente o destruido con el frame. No se traslada literalmente la implementación C: se aprovecha la propiedad Rust con una transferencia explícita.

## Contrato

- `compiler/temporary_lifetime.rs`: analiza por separado el cuerpo principal y cada función, tras resolver saltos y añadir retorno implícito. Líderes en destinos de salto y tras terminadores. Clasifica variables nombradas, definiciones y accesos. Solo se consideran resultados conocidos de `ArrayNew`, `Binary Concat` y `Cast String` con una única definición estática, todos los accesos dentro del mismo bloque, sin lectura anterior a su definición. No hay inferencia de tipos sobre valores arbitrarios.
- Se excluyen las variables nombradas (también parámetros), exposiciones de alias, argumentos de llamadas, registros de foreach, temporales con Clear explícito, múltiples definiciones y accesos entre bloques. Los destinos de retorno y condiciones no reciben una limpieza que preceda a su consumo. Los argumentos explícitos siguen su protocolo anterior.
- Si el último acceso de un candidato es Copy desde ese registro hacia otro, se emite `MoveTemporary`: valida ambos índices incluso en instrucciones inalcanzables, rechaza auto-movimiento y fuentes crudas distintas de Array/Bytes. Toma el valor con `mem::replace` (deja Undefined) y escribe mediante el camino normal, respetando destinos alias. No incrementa propietarios artificiales ni añade pasos. La VM numérica no recibe esta instrucción en programas puramente numéricos.
- Para temporales de arreglo sin Copy terminal se inserta Clear después del último acceso local no terminador, no Call ni Move. Se remapean todos los destinos Jump, JumpIfFalse y ForeachNext; los saltos van al comienzo de la instrucción original, no a la limpieza de su predecesora. El presupuesto de instrucciones es global y los Clear cuentan como pasos. Si no caben todos los Clear de un cuerpo se omiten, manteniendo los Move seguros. Reservas de vectores comprobadas. Sin cambios en las restricciones de profundidad, presupuesto de trabajo de cadenas, heap o COW.
- Ejemplo `$a=[[1],[2]];` transfiere la tabla exterior, y libera los temporales de las tablas interiores tras insertarlos. El valor de `$a` permanece vivo; `$b=$a` sigue siendo una copia compartida, no una transferencia. Un temporal de concatenación que cruza saltos se conserva.

## Evidencia nueva

17 contratos de integración, 6 pruebas unitarias del análisis local. 27 programas positivos con expectativas PHP, 54 ejecuciones diferenciales previstas. 5 familias de benchmark (4096 y 16384 iteraciones) con PHP oficial, 0.57.0 y candidata, 360 muestras alternadas ABBA/BAAB; tiempos totales descriptivos, no una nueva puerta de rendimiento. Conserva instrumentos, oráculos y puertas previas. No se afirma mejora de rendimiento hasta medir. Validaciones auxiliares de expectativas en PHP 8.4.24 no sustituyen las pruebas de la referencia oficial 8.4.27. El entorno de preparación no dispone de rustc/cargo.

## Pendiente

Liveness entre bloques, limpieza específica por arista, temporales de tipos desconocidos (lecturas, retorno de funciones, unión, operadores), transferencia de argumentos por valor a través de frames, reutilización de registros, liberación en excepciones, destructores PHP y paridad GC, contabilidad semántica completa, COW de referencias únicas y sintaxis de alias de elementos. El análisis de 0.58.0 no autoriza aún el uso de contadores parciales para decidir COW semántico.
