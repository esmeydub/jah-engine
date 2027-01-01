# R108 · Iterator dispatch and reserved training workloads / Despacho de iteradores y cargas reservadas

## English

Internal iteration reads the key and value of a settled generator without performing three separate iterator calls. The path keeps the previous work and trace limits and defers to ordinary generator operations while a Fiber owns the activation. Calls with one ordinary variable passed by reference retain the live reference cell.

Release passed 3,938 of 4,920 PHPT in both array modes. Every passing R107 case retained its verdict and exit code. The same binary passed 2,781 Rust tests and 72 framework checks. Production rejected all four laboratory options in both modes.

The frozen Transformer cell matched all six combinations in three reserved PHP applications. Three contiguous cases passed the latency threshold. All three segmented cases fell below it. A separate fit restricted to contiguous arrays met the timing threshold on the two fresh reserved applications. The decision remains an offline measurement and no runtime table was exported.

## Español

La iteración interna lee la clave y el valor de un generador ya posicionado en una sola operación. Conserva los límites de trabajo y de traza y usa las operaciones ordinarias del generador cuando una Fiber posee la activación. Las llamadas que pasan una sola variable ordinaria por referencia conservan la celda viva.

Release aprobó 3938 de 4920 PHPT en ambos modos de arrays. Cada caso aprobado en R107 conservó su veredicto y código de salida. La misma CLI pasó 2781 pruebas Rust y 72 comprobaciones de frameworks. Producción rechazó las cuatro opciones de laboratorio en ambos modos.

La celda congelada de Transformer coincidió con las seis combinaciones de tres aplicaciones PHP reservadas. Los tres casos de arrays contiguos cumplieron el umbral de tiempo y los tres casos segmentados quedaron por debajo. Un ajuste separado para arrays contiguos cumplió el umbral de rendimiento en las dos aplicaciones reservadas adicionales. El resultado permanece en el laboratorio y la tabla de producción conserva su configuración.

The same two programs confirmed the contiguous result in R108. Predictor reduced median time by 4.67% and 5.56%. Both segmented results fell below the combined gain, winning-pair and p95 threshold.

Los mismos dos programas confirmaron el resultado contiguo con R108. Predictor redujo la mediana en 4.67 % y 5.56 %. Los dos resultados segmentados quedaron por debajo del criterio conjunto de mejora, proporción de pares ganados y percentil 95.

## Execution time / Tiempo de ejecución

Each series uses 48 measured fresh processes per runtime with matched output and an A/A control. Positive differences indicate longer time. / Cada serie usa 48 procesos nuevos por motor, salidas verificadas y un control A/A. Las diferencias positivas indican un tiempo mayor.

| Load / Carga | R107 (ms) | R108 (ms) | PHP 8.4.27 (ms) | vs. R107 | vs. PHP |
|---|---:|---:|---:|---:|---:|
| `control` | 2.022 | 2.040 | 5.769 | +0.88% | -64.65% |
| `suma` | 5.848 | 5.807 | 7.015 | -0.70% | -17.22% |
| `funcion` | 4.358 | 4.495 | 6.947 | +3.13% | -35.30% |
| `propiedad` | 5.187 | 5.300 | 7.151 | +2.17% | -25.88% |
| `array` | 6.385 | 6.488 | 6.742 | +1.61% | -3.77% |
| `anidada` | 3.407 | 3.367 | 6.434 | -1.19% | -47.67% |
| `compuesta` | 5.945 | 5.970 | 7.314 | +0.43% | -18.37% |
| `referencia` | 3.488 | 3.329 | 6.363 | -4.55% | -47.68% |
| `expresion_unidad` | 2.823 | 2.730 | 6.356 | -3.30% | -57.06% |
| `metodo_unidad` | 5.229 | 5.327 | 6.376 | +1.87% | -16.45% |
| `polimorfico` | 10.039 | 7.763 | 6.980 | -22.67% | +11.22% |
| `clases` | 6.700 | 6.782 | 6.848 | +1.22% | -0.97% |
| `alternancia` | 9.884 | 7.602 | 6.895 | -23.09% | +10.25% |
| `inclusiones` | 9.263 | 9.253 | 9.234 | -0.10% | +0.21% |
| `closure_directa` | 10.519 | 10.738 | 6.743 | +2.08% | +59.24% |
| `packed_unidad` | 5.409 | 5.674 | 6.752 | +4.73% | -15.96% |
| `mixed_unidad` | 5.817 | 6.042 | 6.654 | +3.50% | -9.20% |

## Repeated timing and reserved programs / Repetición y programas reservados

| Load / Carga | R107 (ms) | R108 (ms) | PHP 8.4.27 (ms) | vs. R107 | vs. PHP |
|---|---:|---:|---:|---:|---:|
| `alternancia` | 9.878 | 7.745 | 6.550 | -20.75% | +16.99% |
| `polimorfico` | 9.781 | 7.791 | 6.739 | -20.47% | +16.03% |
| `inventory_ledger` | 6.444 | 5.316 | 6.559 | -17.50% | -18.74% |
| `service_queue` | 6.612 | 5.410 | 6.968 | -18.91% | -22.35% |
| `energy_meter` | 7.294 | 5.781 | 7.014 | -18.95% | -18.18% |

## Segmented arrays / Arrays segmentados

R107 and R108 ran with segmented arrays. PHP ran with its standard configuration. / R107 y R108 se ejecutaron con arrays segmentados. PHP usó su configuración estándar.

| Load / Carga | R107 (ms) | R108 (ms) | PHP 8.4.27 (ms) | vs. R107 | vs. PHP |
|---|---:|---:|---:|---:|---:|
| `alternancia` | 9.948 | 8.005 | 6.823 | -19.40% | +16.55% |
| `polimorfico` | 10.062 | 7.851 | 6.744 | -21.47% | +16.41% |

## p95 for repeated dispatch / Percentil 95 para la repetición de despacho

| Load / Carga | R107 (ms) | R108 (ms) | PHP 8.4.27 (ms) |
|---|---:|---:|---:|
| alternancia · contiguous | 11.137 | 9.100 | 9.681 |
| polimorfico · contiguous | 11.408 | 9.077 | 9.075 |
| alternancia · segmented | 11.447 | 9.211 | 9.903 |
| polimorfico · segmented | 11.556 | 9.183 | 9.381 |

## Evidence digests / Huellas de la evidencia

CLI SHA-256 `a17b874b2bee6e22322dcd9481d78d91f0a21865db8aef29a37b67fd19b7e774`.

First reserved split / Primera partición reservada `3191de71e7eca6ceebfa3da3f6e7aaceb9bce2cf0e8dce90b36c3609b2d407f2`.

Second reserved split / Segunda partición reservada `1766bbf0b3b5c8d7a6bf6510c849a21af06cf1018cb2193bde8348b8ec26666b`.

R108 laboratory repeat / Repetición de laboratorio con R108 `20de35b148044d7e554cba9442bf334fc21a1ecfab06eb46e52d706e5ce1803b`.
