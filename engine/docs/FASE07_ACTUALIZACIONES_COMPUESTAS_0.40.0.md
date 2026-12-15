# Fase 07 — Actualizaciones compuestas 0.40.0

Base publicada: 0.39.0, resultados `phase07-update-expression.7DRHt8FZ`. Esta candidata no modifica la VM, la representación de datos, el recolector ni los instrumentos de medición.

## Contrato

- Prefijo y sufijo `++`/`--` en elementos existentes de arreglos, rutas anidadas y propiedades estáticas simples de `stdClass`, incluyendo arreglos que se alojan en dichas propiedades.
- Sentencias, expresiones y listas de inicialización/actualización de `for`.
- Se reutiliza `write_path`: las expresiones de índice se emiten una vez y los registros de variables simples permanecen vivos. No se congelan los índices simples antes de evaluar índices posteriores (caso `$a[$i][$i++]++`). El lookahead solo inspecciona tokens; no evalúa expresiones ni introduce instrucciones.
- Lectura ordinaria estricta (no silenciosa), actualización escalar existente, escritura por la ruta existente. Los temporales intermedios de arreglos se liberan antes de escribir para no crear retenciones COW artificiales. El resultado es un registro independiente de la ruta actualizada.
- Se conservan la semántica de copia/alias del subconjunto, los límites de profundidad y el presupuesto acumulado lógico de actualizaciones de cadenas de 64 MiB por ejecución, compartido entre frames.

## Validación y límites

286 casos positivos con expectativa tipada independiente, 21 rechazos esperados del subconjunto, 10 contratos Rust, dos cargas descriptivas nuevas de tres tamaños. Las negativas históricas de rutas antes no admitidas pasan a comprobar sintaxis de append o rutas de propiedades múltiples aún no admitidas; la cobertura positiva nueva comprueba las capacidades habilitadas. No se retira ninguna carga de regresión ni se modifica ningún umbral. El protocolo de escritura exclusiva sigue siendo EXCLUSIVE_FIXED_BATCH_V1; el de despacho escalar sigue siendo FIXED_BATCH_V1.

No es paridad PHP total: quedan fuera actualizaciones de elementos ausentes (requieren diagnóstico), referencias a elementos, offsets de cadenas, propiedades dinámicas, rutas arbitrarias mixtas de objetos, append y semántica de clases/magic methods. No se amplían las coerciones de incremento. No se declara equivalencia universal del orden de evaluación más allá de los contratos probados. El trabajo por bytes aún no cubre todas las operaciones; los registros de resultado/índice pueden retener valores hasta ser sustituidos o finalizar el frame. Presupuesto global de RAM y optimización integral pendientes.

La validación auxiliar se realizó con PHP 8.4.24. La compilación Rust y las pruebas contra el PHP 8.4.27 verificado se realizan mediante el instalador del laboratorio, que publica únicamente si todos los controles obligatorios aprueban.
