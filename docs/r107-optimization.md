# R107 · Runtime timings and offline Transformer training / Tiempos del motor y entrenamiento de Transformer

## English

R107 borrows normalized lookup keys during method resolution. Hierarchy checks can return directly for classes without ancestors. Argument binding borrows the function selected by Predictor while the call site retains ownership.

Release passed 3,938 of 4,920 PHPT in both array modes with zero losses from R106. All 2,781 Rust tests and 72 framework checks passed. Both array modes rejected all four laboratory options.

The offline readout used the fixed Transformer encoder and 34 workload/mode combinations, with independent source-family splits and timings from production R106. 14 training and 11 held-out observations met the timing threshold. 1 cells had independent training support and 0 passed the holdout gate. The experiment produced no runtime table.

## Español

R107 toma prestadas las claves ya normalizadas al resolver métodos. Las comprobaciones de jerarquía pueden responder directamente para clases sin ancestros. El enlazador de argumentos toma prestada la función seleccionada por Predictor mientras la llamada mantiene su propiedad.

Release aprobó 3938 de 4920 PHPT en ambos modos de arrays, con cero pérdidas frente a R106. Pasaron las 2781 pruebas Rust y las 72 comprobaciones de los frameworks. Los dos modos rechazaron las cuatro opciones de laboratorio.

El ajuste offline usó el codificador fijo de Transformer y 34 combinaciones de carga y modo, con familias de código separadas y tiempos de R106 en producción. Cumplieron el umbral 14 observaciones de entrenamiento y 11 reservadas. 1 celdas obtuvieron apoyo de familias de entrenamiento independientes y 0 superaron el filtro de casos reservados. El experimento terminó sin exportar una tabla al motor.

## Median CLI time / Mediana CLI

Fresh processes, 48 samples per binary and an A/A control. Positive changes mean longer elapsed time. / Procesos nuevos, 48 muestras por binario y control A/A. Los cambios positivos indican mayor tiempo.

| Load / Carga | R106 (ms) | R107 (ms) | PHP 8.4.27 (ms) | vs. R106 | vs. PHP |
|---|---:|---:|---:|---:|---:|
| `control` | 1.924 | 1.909 | 5.568 | -0.75% | -65.71% |
| `suma` | 5.972 | 6.001 | 6.734 | +0.48% | -10.89% |
| `funcion` | 4.471 | 4.363 | 6.640 | -2.40% | -34.29% |
| `propiedad` | 5.225 | 5.373 | 6.235 | +2.82% | -13.83% |
| `array` | 6.159 | 6.225 | 6.348 | +1.07% | -1.94% |
| `anidada` | 3.600 | 3.690 | 6.347 | +2.51% | -41.86% |
| `compuesta` | 5.958 | 6.034 | 6.717 | +1.27% | -10.17% |
| `referencia` | 3.385 | 3.495 | 6.157 | +3.27% | -43.23% |
| `expresion_unidad` | 2.516 | 2.792 | 5.553 | +10.99% | -49.72% |
| `metodo_unidad` | 5.470 | 5.553 | 6.188 | +1.52% | -10.26% |
| `polimorfico` | 9.867 | 9.714 | 6.443 | -1.56% | +50.77% |
| `clases` | 6.628 | 6.620 | 6.052 | -0.11% | +9.39% |
| `alternancia` | 9.886 | 9.637 | 6.427 | -2.52% | +49.94% |
| `inclusiones` | 8.991 | 9.159 | 8.416 | +1.87% | +8.83% |
| `closure_directa` | 10.294 | 10.404 | 6.384 | +1.06% | +62.98% |
| `packed_unidad` | 5.333 | 5.302 | 6.427 | -0.58% | -17.93% |
| `mixed_unidad` | 5.816 | 5.659 | 6.058 | -2.87% | -6.74% |

## Independent timing repeat / Repetición independiente

Five workloads ran in three independent measurement series each. The initial 10.99% increase in expression time did not repeat. The proposed Transformer cell had favorable evidence in three training families. The reserved workloads supplied no observations for that specific cell, so the gate rejected export.

Cinco cargas se midieron en tres series independientes cada una. El aumento inicial del 10,99 % en expresiones desapareció al repetir la medición. La celda propuesta por Transformer tuvo resultados favorables en tres familias de entrenamiento. Las cargas reservadas quedaron fuera de esa celda y el ajuste se quedó en el laboratorio.

| Load / Carga | R106 (ms) | R107 (ms) | PHP 8.4.27 (ms) | vs. R106 | vs. PHP |
|---|---:|---:|---:|---:|---:|
| `expresion_unidad` | 2.553 | 2.559 | 5.893 | -1.15% | -56.57% |
| `metodo_unidad` | 5.016 | 5.095 | 5.965 | +1.57% | -14.59% |
| `polimorfico` | 9.725 | 9.575 | 6.224 | -1.09% | +55.42% |
| `alternancia` | 9.644 | 9.427 | 6.031 | -1.09% | +58.94% |
| `clases` | 6.685 | 6.686 | 6.311 | -0.79% | +4.28% |

One clean Release build took 2 min 6 s. The R106 laboratory log recorded 2 min 10 s. / Una compilación limpia de Release tardó 2 min 6 s. El registro de laboratorio de R106 marcó 2 min 10 s.

The laboratory retains per-run samples, p95, peak RSS and the training measurements. / El laboratorio conserva las muestras por ejecución, p95, el pico de RSS y las mediciones de entrenamiento.

Release CLI SHA-256 / SHA-256 de la CLI Release `4b297a3a947fdc7827adba11abe729605042a5705f5da2bc415719575950b167`.

Offline fit SHA-256 / SHA-256 del ajuste offline `c10bcc129c1d75383138e567ce913a080961879c2044e0f94f3a50957432b222`.
