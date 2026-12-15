# Fase 07 — Presupuesto unificado de comparaciones 0.48.0

Base: 0.47.0 publicada en `phase07-float-string-comparison.4Xg4aNw2`.

## Contrato

En la VM general, las comparaciones escalares que pueden recorrer cadenas comparten el contador `comparison_remaining` existente de arreglos y objetos. El contador nace una vez por ejecución y se conserva entre marcos de llamada. Se cobra antes de ejecutar la operación escalar:

- `===`, `!==` entre cadenas: 1 + longitud máxima.
- `==`, `!=`, `<=>`, `<`, `<=`, `>`, `>=` entre cadenas: 1 + suma de longitudes.
- Los mismos operadores no estrictos entre cadena y entero/flotante: 1 + longitud de cadena.
- Las comparaciones escalares sin recorrido de cadenas (incluidas conversiones de verdad, longitud y tipos distintos en comparación estricta) no consumen este presupuesto; siguen bajo combustible general.

Máximo individual: 4,194,304 unidades. Máximo acumulado: 67,108,864 unidades. Aritmética de costos comprobada. Un cargo rechazado no modifica el contador. Se mantiene el límite de cadena de la VM (1 MiB por defecto). Las comparaciones estructurales conservan su propia contabilidad, sin doble cargo en el despacho. La API pública `binary` conserva su contrato independiente por operación; no promete presupuesto acumulado entre invocaciones externas. No se cambia la ruta numérica cerrada.

## Reutilización exacta

La igualdad binaria estricta y la comparación no estricta entre dos cadenas reconocen el mismo buffer `Rc` mediante `shares_storage`. Dos vistas del mismo buffer contienen necesariamente los mismos bytes; la ruta de igualdad inmediata preserva incluso las cadenas numéricas desbordadas. La copia en escritura separa los buffers cuando se modifica un valor compartido. Si no comparten almacenamiento se conserva el algoritmo anterior. Por prudencia, la contabilidad lógica cobra las longitudes completas aun cuando el resultado se resuelva por identidad, longitud, NaN o diferencia temprana. No es un conteo de bytes físicamente leídos, tiempo de CPU ni RAM. Se puede estudiar refinamiento de costos con pruebas independientes posteriormente.

## Validación

- 3 pruebas unitarias nuevas de contabilidad y 9 contratos de integración.
- 80 programas positivos en ambos modos (160 ejecuciones Rust planificadas), 7 programas de rechazo por presupuesto (14 ejecuciones planificadas); estos rechazos son política experimental, no errores equivalentes de PHP.
- 6 cargas de referencia y 126 observaciones CLI descriptivas previstas; no son comparativa interna aislada del fast path.
- Conservación de todos los instrumentos, validadores anteriores y umbrales de publicación.
- PHP auxiliar 8.4.24: se verifican los 80 programas positivos y las seis cargas. Rust requiere validación local con la toolchain del laboratorio y PHP oficial 8.4.27.

Pendiente: presupuestos para otros recorridos de cadenas (p. ej. coerción aritmética, bitwise), precisión configurable, presupuesto global de memoria, diagnóstico completo, compatibilidad integral. No es una implementación formal de Predictor ni Transformer. No se toca DataCore autónomo ni PHP del sistema.
