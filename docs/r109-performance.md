# R109 · Integer method dispatch and segmented Transformer training / Despacho de enteros y entrenamiento segmentado

[English](#english) · [Español](#español)

## English

Mano Amiga lowers an instance method consisting of a checked compound integer assignment to a live reference parameter. The interpreter retains ordinary binding and diagnostics for noninteger values, overflow, typed property aliases, ticks, and other method bodies.

Release passed 3,938 of 4,920 PHPT in both array modes, preserving R108 results by file and mode. The same binary passed 2,781 Rust tests and 72 framework checks. The default Release binary rejected the laboratory options in both modes.

The segmented experiment used two fit programs and three independent reserved programs. With R108, 2 fit and 2 reserved measurements met the criteria. R109 recorded 1 and 3 respectively. No laboratory result was exported to production.

The segmented gate requires at least 2% median gain, 32 winning pairs out of 48, and at most 5% p95 increase under a stable A/A control. The R109 cold-chain, irrigation, and parking workloads passed the held-out gate. Meter reconciliation gained 0.54% across 29 winning pairs, which vetoed the fit before any production change.

## Español

Mano Amiga baja a ejecución directa los métodos de instancia cuya operación es una asignación compuesta de enteros sobre un parámetro por referencia. El intérprete conserva el enlace y los diagnósticos ordinarios para valores de otros tipos, desbordamientos, alias de propiedades tipadas, ticks y otros cuerpos de métodos.

Release aprobó 3938 de 4920 PHPT en ambos modos de arrays y conservó los resultados de R108 por archivo y modo. La misma CLI pasó 2781 pruebas Rust y 72 comprobaciones de frameworks. La compilación Release estándar rechazó las opciones de laboratorio en ambos modos.

El entrenamiento segmentado usó dos programas de ajuste y tres reservados independientes. Con R108, 2 casos de ajuste y 2 reservados cumplieron los criterios. Con R109 cumplieron 1 y 3, respectivamente. Los resultados del entrenamiento quedaron en el laboratorio.

El umbral segmentado exige al menos 2 % de ganancia en la mediana, 32 pares favorables de 48 y un aumento máximo de 5 % en p95 con un control A/A estable. Los tres programas reservados cumplieron el criterio con R109. En el ajuste, la conciliación de medidores ganó 0,54 % con 29 pares favorables y dejó la regla fuera de producción.

## Execution time / Tiempo de ejecución

48 measured fresh processes per runtime in each series, with matching output and A/A controls. Positive differences indicate more elapsed time. / 48 procesos nuevos por motor en cada serie, con verificación de salida y controles A/A. Las diferencias positivas indican mayor tiempo.

| Load / Carga | R108 (ms) | R109 (ms) | PHP 8.4.27 (ms) | vs. R108 | vs. PHP |
|---|---:|---:|---:|---:|---:|
| `control` | 2.041 | 2.039 | 6.258 | -0.10% | -67.42% |
| `suma` | 5.812 | 5.894 | 6.770 | +1.41% | -12.95% |
| `funcion` | 4.337 | 4.300 | 6.973 | -0.85% | -38.33% |
| `propiedad` | 5.152 | 5.165 | 6.329 | +0.27% | -18.39% |
| `array` | 6.358 | 6.213 | 6.689 | -2.28% | -7.12% |
| `anidada` | 3.582 | 3.595 | 6.996 | +0.38% | -48.61% |
| `compuesta` | 5.936 | 5.866 | 7.371 | -1.17% | -20.41% |
| `referencia` | 3.421 | 3.418 | 6.585 | -0.08% | -48.10% |
| `expresion_unidad` | 2.553 | 2.596 | 6.068 | +1.68% | -57.22% |
| `metodo_unidad` | 5.356 | 5.231 | 6.300 | -2.33% | -16.96% |
| `polimorfico` | 7.729 | 6.509 | 7.251 | -15.79% | -10.23% |
| `clases` | 6.629 | 6.807 | 6.755 | +2.69% | +0.77% |
| `alternancia` | 7.370 | 6.316 | 6.513 | -14.30% | -3.03% |
| `inclusiones` | 9.671 | 9.338 | 9.409 | -3.44% | -0.75% |
| `closure_directa` | 10.900 | 10.482 | 7.056 | -3.83% | +48.55% |
| `packed_unidad` | 5.534 | 5.663 | 6.566 | +3.91% | -13.74% |
| `mixed_unidad` | 6.048 | 6.257 | 6.397 | +2.73% | -2.18% |

## Focused repeat with contiguous arrays / Repetición con arrays contiguos

| Load / Carga | R108 (ms) | R109 (ms) | PHP 8.4.27 (ms) | vs. R108 | vs. PHP |
|---|---:|---:|---:|---:|---:|
| `alternancia` | 7.745 | 6.508 | 6.770 | -15.83% | -3.06% |
| `polimorfico` | 7.544 | 6.307 | 6.816 | -16.08% | -7.47% |

## Focused repeat with segmented arrays / Repetición con arrays segmentados

| Load / Carga | R108 (ms) | R109 (ms) | PHP 8.4.27 (ms) | vs. R108 | vs. PHP |
|---|---:|---:|---:|---:|---:|
| `alternancia` | 7.528 | 6.251 | 6.900 | -15.81% | -7.44% |
| `polimorfico` | 7.420 | 6.156 | 6.565 | -17.36% | -6.23% |

## Focused p95 / Percentil 95 de las repeticiones

| Load / Carga | R108 (ms) | R109 (ms) | PHP 8.4.27 (ms) |
|---|---:|---:|---:|
| alternancia · contiguous | 9.116 | 7.821 | 8.326 |
| polimorfico · contiguous | 8.443 | 7.326 | 8.558 |
| alternancia · segmented | 8.779 | 6.924 | 9.552 |
| polimorfico · segmented | 8.495 | 7.409 | 8.895 |

## Evidence / Evidencia

Release CLI SHA-256 `330b9b061b86fe3c34f3b7310972bd22e799d81ed4181dbe5420813d799b4047`.

Reserved training evidence / Evidencia reservada del entrenamiento `95cdb61036025b0ed25c56ddb582b8c85cfbd5b24b1b96a5c2e2b3b46a0759eb`.
