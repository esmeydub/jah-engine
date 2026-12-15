# F07 — Rutas exclusivas existentes, 0.52.0

Candidata sobre 0.51.0 publicada. No cambia la gramática ni el conjunto de operaciones PHP autorizado. No añade dependencias, FFI, código unsafe ni supervisor. Compilación y aprobación pendientes de laboratorio.

## Contrato

El camino original de reconstrucción comparte temporalmente hijos aun si todas las tablas y los bloques eran exclusivos. Se conserva ese camino para todo caso no elegible. El nuevo camino usa `Rc::get_mut` en cada tabla y bloque, sin crear nuevos propietarios ni separar tablas por anticipado. Si falla una condición de elegibilidad no se modifica el árbol. Se mantiene el COW propio del buffer de bytes, incluso cuando todos los ancestros son exclusivos.

- `exclusive_entry_mut` y `exclusive_array_at_path` privados en array.rs, sin publicar `&mut Value` arbitrario. Segmentos: `get_exclusive_mut` verifica longitud y exclusividad del bloque. Las claves mantienen la normalización previa.
- `exclusive_bytes_at_path` solo permite modificar ByteString existente. No puede cambiar tipo del slot, profundidad, aristas de identidad, orden ni siguiente clave. Se conserva el contrato `string_offset::write`, límites y presupuesto: copia real potencial y crecimiento se cobran, compartición artificial eliminada no se cobra.
- `try_replace_scalar_path` solo sustituye un escalar no identidad existente (null/bool/int/float/bytes) por otro de esa familia. No altera metadatos de ancestros ni de tabla. `DimensionAssign` usa esta vía para clave terminal entera, y `set_path` para claves ya normalizadas en rutas de modificación. No se admite Undefined, objeto, referencia ni array por esta vía.
- `try_remove_scalar_path` solo elimina un escalar existente, usando remove normal para actualizar la tabla terminal; no modifica aristas de ancestros y la profundidad high-water sigue siendo conservadora. Se conserva el historial de append. Fallback para identidad, cambio estructural, autovivificación, destinos compartidos o inexistentes.
- No ejecutar dos veces RHS ni índices: el cambio ocurre después de que la VM resuelve sus registros. No se guardan préstamos a través de ejecución PHP. No supone exclusividad semántica de referencias PHP.

## Evidencia exigida

Cinco nuevos unit tests internos: consumo de una unidad en ruta binaria exclusiva, copia compartida y rechazo presupuestario, bloque compartido bajo directorio exclusivo, reemplazo/eliminación con historial y rechazo de caminos estructurales o compartidos. 16 casos PHP diferenciales en dos modos (32 ejecuciones previstas). 10 cargas/tamaños, cuatro sesiones ABBA/BAAB, dos modos Rust, base/candidata y PHP oficial (360 observaciones previstas, descriptivas; tiempo total CLI, no CPU puro). Preserva todos los gates existentes 1.15 y controles de organización, segmentación, despacho y repetibilidad. No se fija un nuevo umbral para un instrumento sin calificación A/A; reportar ratios y repetibilidad, sin selección de corridas. PHP auxiliar 8.4.24: expectativas de los 16 programas y las 10 cargas verificadas. No extrapolar mejora de tiempo antes de medir.

## Pendiente

Asignaciones como expresión, operadores compuestos restantes, append optimizado, mutación directa estructural con propagación de metadatos, alias de elementos, diagnósticos PHP, límites globales, análisis de temporales, AST/IR y fases posteriores. Las optimizaciones no aseguran que el compilador haya liberado todos los propietarios artificiales: la ruta rápida solo opera si hay exclusividad física comprobada. No prometer mejora universal de rendimiento.
