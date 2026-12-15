# Fase 07 — Unión ordenada de arreglos (0.41.0)

Base 0.40.0, referencia PHP 8.4.27. Operadores `+` entre dos arreglos y `+=` en variables simples, incluidas referencias existentes. Las claves de la izquierda prevalecen (también si el valor es null); las nuevas claves de la derecha se agregan en su orden original sin renumerar. No se modifica la representación de Value ni se introducen dependencias.

## Identidad y organización

PHP 8.4.24 demuestra que `+` devuelve una tabla distinta aun cuando coincidan todas las claves: `[NAN]` frente a su unión no es estrictamente idéntico. Por ello se crea una tabla nueva, sin copiar profundamente sus valores. La representación segmentada comparte bloques hasta escritura y conserva una identidad de tabla distinta. `+=` con los operandos compartiendo la misma tabla conserva la identidad. La representación contigua duplica la tabla; no se promete una mejora de rendimiento sin mediciones. Se conserva la configuración explícita de segmentación. No es Predictor formal.

## Límites

Se cobra una unidad por operación y una por entrada visitada, más la longitud de cada clave binaria visitada. Presupuesto lógico acumulado de 64*1024*1024 unidades por VM, compartido entre funciones; API binary aislada tiene presupuesto por llamada. No es medición de bytes físicos, complejidad exacta de hashing ni límite global de RAM. Se cobra la izquierda antes de duplicarla, y la derecha antes de incorporar cada clave. Los límites de profundidad, entradas y reserva existentes se mantienen. El resultado se publica solo tras éxito. En `+` se rechaza explícitamente izquierda vacía con historial de claves enteras eliminadas y derecha no vacía: Zend presenta reglas de cursor dependientes de representación aún pendientes. `+=` conserva cursor izquierdo. No se incorporan referencias a elementos, comparación débil de arreglos, operadores mixtos inválidos, asignaciones compuestas sobre rutas ni diagnósticos generales. La semántica de los arreglos con referencias a elementos queda fuera del contrato.

## Validación

222 casos positivos con expectativas independientes de tipo, claves, orden, salida y valor, 20 ejecuciones de rechazo en ambos modos. Diez contratos de integración y dos pruebas unitarias. Se mantienen todos los controles previos y protocolos de medición. Las cargas adicionales son descriptivas, no un nuevo criterio de superioridad. PHP auxiliar 8.4.24 utilizado para validar expectativas; Rust y referencia 8.4.27 requieren ejecución local.
