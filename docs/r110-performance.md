# R110 · PHP closure performance / Rendimiento de cierres PHP

## English

The closure workload fell from 10.762 to 6.664 ms in the full comparison, a 38.1% reduction from R109. The inclusions workload remained 6.0% slower than PHP in this comparison.

R110 extends the checked compound-integer update to a closure with a single live reference capture. A separate evaluator handles small integer expressions with checked arithmetic. Coercion, overflow, typed property aliases and complex calls continue through the regular interpreter. The fast paths account for work and depth and keep the existing Predictor policy.

Release preserved 3,938 of 4,920 PHPT passes in both array modes with no losses by case and mode. The same CLI passed 2,781 Rust tests, matched 72 checks across Laravel, Symfony, CodeIgniter, Slim and Flight, and rejected the Transformer laboratory flags. Differential checks against PHP covered by-value captures, typed property aliases, overflow, numeric coercion, modulo by zero and indirect reads in both array modes.

## Español

La carga de cierres bajó de 10.762 a 6.664 ms en la comparación general, una reducción del 38.1 % frente a R109. La carga de inclusiones tardó un 6.0 % más que PHP en esta comparación.

R110 extiende la asignación compuesta de enteros a cierres con una sola captura por referencia. Un evaluador separado resuelve expresiones pequeñas con aritmética entera verificada. Las coerciones, los desbordamientos, los alias de propiedades tipadas y las llamadas complejas pasan por el intérprete ordinario. Las rutas rápidas respetan los límites de trabajo y profundidad y conservan la política de Predictor.

Release conservó 3938 de 4920 PHPT aprobados en ambos modos de arrays, sin pérdidas por caso ni modo. La misma CLI pasó 2781 pruebas Rust, igualó 72 comprobaciones de Laravel, Symfony, CodeIgniter, Slim y Flight, y rechazó las opciones de laboratorio de Transformer. Las pruebas diferenciales con PHP verificaron capturas por valor, alias de propiedades tipadas, desbordamiento, coerciones numéricas, módulo por cero y lecturas indirectas en ambos modos.

## Measurements / Mediciones

48 fresh measured processes per engine and series, with stdout, stderr and exit status checked for every sample. A/A controls exclude series whose median difference exceeds 5%. Focused repeats use three series per mode. Each timing and percentage column reports the median of its values across accepted series. Positive changes mean longer latency. Compile time and RSS are measured separately from CLI execution. The Release build finished in 2m 33s.

48 procesos medidos por motor y serie, con verificación de stdout, stderr y código de salida en cada muestra. El control A/A excluye series con más de 5 % de diferencia en la mediana. La repetición dirigida usa tres series por modo. Cada columna de tiempos y porcentajes muestra la mediana de sus valores en las series aceptadas. Los cambios positivos indican mayor latencia. El tiempo de compilación y el RSS se miden por separado del tiempo de ejecución CLI. La compilación Release terminó en 2m 33s.

CPU 15 · AMD Ryzen 9 PRO 7940HS w/ Radeon 780M Graphics

Release SHA-256

`eeb4e08ff458538161219e7fa9a2f1d642ae02746293e389cae3961c3add75d9`


## Full comparison / Comparación general

| Load / Carga | R109 ms | R110 ms | PHP 8.4.27 ms | vs. R109 | vs. PHP | p95 ms R109 / R110 / PHP | R110 RSS KiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| `control` | 2.061 | 2.008 | 5.765 | -2.59% | -65.18% | 3.083 / 2.892 / 8.009 | 5344 |
| `suma` | 5.863 | 5.827 | 7.233 | -0.61% | -19.44% | 6.972 / 6.721 / 9.196 | 5576 |
| `funcion` | 4.298 | 4.330 | 6.771 | +0.72% | -36.05% | 5.201 / 5.431 / 9.643 | 5408 |
| `propiedad` | 5.247 | 5.068 | 6.575 | -3.41% | -22.92% | 6.517 / 6.037 / 9.362 | 5828 |
| `array` | 6.400 | 6.247 | 6.719 | -2.38% | -7.02% | 9.104 / 10.387 / 10.249 | 6372 |
| `anidada` | 3.474 | 3.400 | 6.378 | -2.15% | -46.70% | 4.462 / 4.283 / 8.610 | 5668 |
| `compuesta` | 5.932 | 5.871 | 7.439 | -1.03% | -21.08% | 7.141 / 7.022 / 10.154 | 5536 |
| `referencia` | 3.445 | 3.495 | 6.446 | +1.47% | -45.78% | 4.356 / 4.444 / 9.563 | 5324 |
| `expresion_unidad` | 2.687 | 2.714 | 6.147 | +1.00% | -55.84% | 3.619 / 3.502 / 9.350 | 6164 |
| `metodo_unidad` | 5.192 | 4.818 | 6.317 | -7.20% | -23.73% | 6.558 / 6.324 / 8.448 | 6892 |
| `polimorfico` | 6.084 | 5.946 | 7.133 | -2.27% | -16.64% | 7.091 / 6.906 / 9.352 | 6688 |
| `clases` | 6.700 | 6.599 | 6.763 | -1.51% | -2.43% | 7.953 / 7.637 / 8.547 | 6580 |
| `alternancia` | 6.038 | 5.951 | 6.723 | -1.45% | -11.50% | 7.461 / 7.020 / 8.949 | 6916 |
| `inclusiones` | 9.333 | 9.163 | 8.644 | -1.82% | +6.00% | 10.405 / 10.154 / 11.934 | 5448 |
| `closure_directa` | 10.762 | 6.664 | 6.820 | -38.07% | -2.28% | 11.344 / 8.027 / 9.454 | 6536 |
| `packed_unidad` | 5.774 | 5.324 | 7.015 | -7.08% | -22.56% | 6.694 / 6.438 / 9.484 | 6000 |
| `mixed_unidad` | 6.158 | 5.865 | 6.658 | -6.19% | -11.48% | 7.070 / 6.666 / 9.371 | 6436 |

## Focused repeat with contiguous arrays / Repetición con arrays contiguos

| Load / Carga | R109 ms | R110 ms | PHP 8.4.27 ms | vs. R109 | vs. PHP | p95 ms R109 / R110 / PHP | R110 RSS KiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| `closure_directa` | 10.627 | 6.945 | 6.912 | -34.95% | +0.72% | 12.140 / 8.094 / 9.278 | 6548 |
| `alternancia` | 6.354 | 6.076 | 6.656 | -4.21% | -6.88% | 7.390 / 7.142 / 9.517 | 6860 |
| `polimorfico` | 6.280 | 6.026 | 6.820 | -4.28% | -11.64% | 7.680 / 7.516 / 9.303 | 6648 |

## Focused repeat with segmented arrays / Repetición con arrays segmentados

| Load / Carga | R109 ms | R110 ms | PHP 8.4.27 ms | vs. R109 | vs. PHP | p95 ms R109 / R110 / PHP | R110 RSS KiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| `closure_directa` | 10.640 | 6.724 | 6.956 | -36.56% | -4.52% | 11.950 / 7.999 / 9.250 | 6468 |
| `alternancia` | 6.479 | 6.143 | 6.899 | -3.39% | -8.23% | 7.989 / 7.864 / 9.819 | 6760 |
| `polimorfico` | 6.367 | 6.175 | 6.898 | -1.21% | -11.16% | 7.300 / 7.612 / 9.916 | 6556 |
