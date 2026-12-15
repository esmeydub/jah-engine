# Fase 07: expresiones de actualización, 0.39.0 (candidata)

Base: 0.38.0 publicada, evidencia `results/phase07-string-update.36UDTPbA`. Objetivo: añadir `++$a`, `$a++`, `--$a`, `$a--` en expresiones de variable simple, sin cambiar el núcleo aritmético ni el despacho de sentencias.

## Semántica y arquitectura

* El prefijo actualiza primero y captura el valor resultante en un registro temporal independiente. El sufijo captura primero el valor anterior (incluido tipo original) y luego actualiza el destino.
* Se reutilizan las instrucciones existentes `Copy`, `Const` y `Binary` con `IncrementNumeric`/`DecrementNumeric`. El registro temporal nunca se enlaza como alias; la escritura del destino conserva sus referencias. Los bytes compartidos siguen la política COW existente. Las sentencias conservan su lowering sin copia de resultado.
* La VM general conserva la misma carga acumulada `len+1` para actualizaciones de cadenas (64 MiB por ejecución, compartida entre marcos); la ruta numérica mantiene su elegibilidad y validación anteriores. No se añade almacenamiento global ni código unsafe propio.
* Se conservan precedencia de potencia/signos, ramas perezosas y evaluación de argumentos dentro del subconjunto existente. No se afirma un orden general para expresiones cuyo orden de evaluación no garantiza PHP.

## Alcance y límites

No se incorporan todavía incrementos directos de propiedades o elementos, lvalues dinámicos, paréntesis sobre el destino, cadenas de operadores, paso de resultados de actualización por referencia, diagnósticos pendientes de actualización, ni expresiones de asignación general. Se mantienen los rechazos existentes de tipos/diagnósticos fuera de alcance. El presupuesto de trabajo de cadenas no equivale a un presupuesto de memoria global; los temporales pueden prolongar la vida de un valor compartido hasta reutilización del registro o fin del marco. No se añade un colector de temporales nuevo.

## Validación

257 casos positivos nuevos, con resultado tipado independiente y salida exacta contrastados con PHP auxiliar 8.4.24; 514 ejecuciones diferenciales en PHP de referencia 8.4.27 y Rust en ambos modos y 38 rechazos esperados en ambos modos, pendientes de ejecución local. Diez contratos Rust adicionales, incluyendo presupuesto entre marcos. Las dos pruebas antiguas que rechazaban una expresión ahora tienen caso positivo y rechazo de cadenas inválidas. Dos cargas nuevas, tres tamaños, siete repeticiones y tres modos (126 observaciones descriptivas). Se conservan los instrumentos EXCLUSIVE_FIXED_BATCH_V1 y FIXED_BATCH_V1 y los umbrales de regresión. No se cambia PHP del sistema, DataCore ni configuración del procesador.
