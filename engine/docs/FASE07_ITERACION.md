# Fase 07 — Iteración nativa 0.10.0 (candidata)

Base exacta: 0.9.0 Fat LTO. Se conservan los módulos de datos, identidad y finalización. Sin dependencias externas, FFI ni código inseguro propio. Los perfiles conservan overflow-checks.

## Contratos

- `foreach (expr as $value) { ... }` o `foreach (expr as $key => $value) { ... }`, solo arreglos planos por valor. El compilador crea un registro snapshot (COW) y un cursor entero propio por sitio de iteración. ForeachNext valida el cursor, la entrada, los destinos y el salto final; cuando los destinos de clave y valor coinciden se escribe el valor antes que la clave, como en el oráculo PHP comprobado. El recorrido usa el orden de `PhpArray::entry`. Los cambios/reasignaciones de la variable original no alteran el snapshot. `break` y salida normal limpian los dos registros internos. `return` y errores terminan el frame. Otros temporales del compilador pueden retener almacenamiento hasta fin de frame; no es un sistema de liveness completo.
- `unset($var, $a[$key], ...)`: invalida el registro de variable o usa `PhpArray::remove` y su COW, conserva siguiente clave automática. Clave inexistente no cambia el arreglo; variables destino undefined/null permiten unset de clave. Otros escalares se rechazan, sin afirmar paridad general. No admite rutas anidadas.
- `break;` y `continue;` de un nivel, en `while` y `foreach`, con bloques entre llaves. Saltos resueltos por compilador y validados aun si son inaccesibles. No admite niveles explícitos, foreach por referencia, objetos iterables, destructuring ni diagnósticos completos PHP.
- Un paso por instrucción, incluidas las nuevas. No es presupuesto global de memoria ni CPU. La eliminación de claves intermedias puede promover el arreglo y reindexar O(n); no se promete mejora. El snapshot comparte almacenamiento y puede inducir COW. La clave binaria se copia al producir un Value. No hay selección automática ni Predictor.

## Validación

70 pruebas por perfil, dos compile-fail, preservación de los diferenciales anteriores. 24 nuevos archivos, dos modos (48 comparaciones de stdout y retorno); 7 rechazos por modo (14). Benchmark descriptivo de construcción + recorrido indexado/foreach, tres tamaños, tres motores, siete repeticiones (126 mediciones); incluye arranque/compilación/ejecución/cierre. No mide exclusivamente el recorrido. Conserva las 2142 mediciones anteriores y sus criterios. Comparaciones nuevas descriptivas. Instalación solo después de todas las pruebas obligatorias. PHP del sistema intacto. El motor sigue siendo un subconjunto, no compatible con producción ni con PHPT completo.
