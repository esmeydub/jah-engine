# R111 · Local file inclusion / Inclusión de archivos locales

## English

The inclusion workload fell from 9.594 to 7.969 ms against R110. It took 22.5% less time than PHP 8.4.27 in the full comparison. Three separate series in each array mode confirmed the result. The mixed-array write workload took 7.5% more time than R110 in its confirmation run.

The Linux x86-64 and AArch64 loader uses a path-only descriptor for each include. It validates the resolved path against the request root and verifies the file type before reading the pinned file. Other platforms use standard canonicalization, as do requests for which the Linux path lookup is unavailable. Every executed include reads fresh bytes and charges the existing per-request budgets. The interpreter executes the loaded file and Predictor retains its policy. The timings are from Linux x86-64. Separate syscall tracing counted 4,803 readlink calls in R110 and 403 in R111 across the same 400 includes.

Release preserved 3,938 of 4,920 PHPT passes without losses by case and mode. The same CLI passed 2,781 Rust tests and matched 72 observations across Laravel, Symfony, CodeIgniter, Slim and Flight. Differential checks covered nested include and require, aliases, once variants, scope, return values, file identity and missing-file diagnostics. File policy checks verified that out-of-root symlinks, directories, FIFOs and unsupported extensions were rejected in both array modes.

## Español

La carga de inclusiones bajó de 9.594 a 7.969 ms frente a R110. Tardó un 22,5 % menos que PHP 8.4.27 en la comparación general. Tres series independientes en cada modo de arrays confirmaron el resultado. En la repetición de escrituras de arrays mixtos, R111 tardó un 7,5 % más que R110.

En Linux x86-64 y AArch64, el cargador abre un descriptor de ruta para cada inclusión. Comprueba que la ruta resuelta pertenece al directorio de la petición y verifica el tipo de archivo antes de leer mediante ese descriptor. Los demás sistemas usan la resolución estándar, al igual que las peticiones donde la ruta rápida no está disponible. Cada inclusión ejecutada lee bytes actuales y descuenta los límites existentes de la petición. El intérprete ejecuta el archivo cargado y Predictor conserva su política. Los tiempos corresponden a Linux x86-64. Un perfil separado contó 4803 llamadas a readlink en R110 y 403 en R111 para las mismas 400 inclusiones.

Release conservó 3938 de 4920 PHPT aprobados, sin pérdidas por caso ni modo. La misma CLI pasó 2781 pruebas Rust e igualó 72 observaciones de Laravel, Symfony, CodeIgniter, Slim y Flight. Las pruebas diferenciales cubrieron include y require anidados, alias, las variantes once, el ámbito, los valores de retorno, la identidad de los archivos y los diagnósticos de ausencia. Las pruebas de acceso verificaron el rechazo de enlaces fuera del directorio, directorios, FIFO y extensiones incompatibles en ambos modos de arrays.

## Measurements / Mediciones

48 fresh measured processes per engine and series, with stdout, stderr and exit status checked for every sample. A/A controls exclude series whose median difference exceeds 5%. Focused repeats use three series per mode. The reserved case combines a relative include with require_once on each iteration and runs from benchmark/unidades to keep relative paths identical across engines. Each timing and percentage column reports the median of its values across accepted series. Positive changes mean longer latency. Compile time and RSS are measured separately from CLI execution. The Release build finished in 2m 40s.

48 procesos medidos por motor y serie, con verificación de stdout, stderr y código de salida en cada muestra. El control A/A excluye series con más de 5 % de diferencia en la mediana. La repetición dirigida usa tres series por modo. El caso reservado combina un include relativo y un require_once en cada iteración. Se ejecutó desde el directorio benchmark/unidades para que las rutas relativas fueran idénticas en los tres motores. Cada columna de tiempos y porcentajes muestra la mediana de sus valores en las series aceptadas. Los cambios positivos indican mayor latencia. El tiempo de compilación y el RSS se miden por separado del tiempo de ejecución CLI. La compilación Release terminó en 2m 40s.

CPU 15 · AMD Ryzen 9 PRO 7940HS w/ Radeon 780M Graphics

Release SHA-256

`33608da8624701412fa853ecc6665f3a61c671f4eb4e6c1e240ff06934693ab6`


## Full comparison / Comparación general

| Load / Carga | R110 ms | R111 ms | PHP 8.4.27 ms | vs. R110 | vs. PHP | p95 ms R110 / R111 / PHP | R111 RSS KiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| `control` | 2.092 | 2.099 | 6.532 | +0.34% | -67.86% | 3.040 / 2.838 / 8.608 | 5604 |
| `suma` | 6.090 | 6.046 | 7.663 | -0.73% | -21.11% | 6.908 / 7.124 / 9.995 | 5576 |
| `funcion` | 4.582 | 4.553 | 7.752 | -0.64% | -41.26% | 5.409 / 5.355 / 9.514 | 5492 |
| `propiedad` | 5.296 | 5.211 | 7.331 | -1.62% | -28.93% | 6.786 / 6.305 / 9.453 | 6240 |
| `array` | 6.572 | 6.659 | 7.579 | +1.32% | -12.14% | 7.254 / 7.557 / 9.508 | 6060 |
| `anidada` | 3.990 | 3.783 | 7.725 | -5.21% | -51.03% | 5.821 / 5.893 / 11.667 | 5544 |
| `compuesta` | 6.096 | 6.092 | 7.980 | -0.06% | -23.66% | 7.237 / 7.042 / 10.889 | 5648 |
| `referencia` | 3.507 | 3.444 | 7.069 | -1.79% | -51.28% | 4.586 / 4.369 / 10.240 | 5628 |
| `expresion_unidad` | 2.750 | 2.868 | 6.824 | +4.29% | -57.97% | 3.695 / 3.648 / 9.076 | 6444 |
| `metodo_unidad` | 5.007 | 5.146 | 7.078 | +2.78% | -27.29% | 6.083 / 6.201 / 9.857 | 6980 |
| `polimorfico` | 6.419 | 6.626 | 7.510 | +3.22% | -11.77% | 7.788 / 7.988 / 10.566 | 6880 |
| `clases` | 6.931 | 7.146 | 7.233 | +3.10% | -1.20% | 7.834 / 8.421 / 9.127 | 6776 |
| `alternancia` | 6.144 | 6.350 | 7.546 | +3.34% | -15.85% | 7.269 / 7.834 / 9.715 | 6924 |
| `inclusiones` | 9.594 | 7.969 | 10.276 | -16.94% | -22.45% | 11.822 / 9.328 / 11.828 | 5456 |
| `closure_directa` | 6.877 | 6.951 | 6.914 | +1.08% | +0.53% | 7.936 / 8.138 / 8.835 | 6476 |
| `packed_unidad` | 5.438 | 5.463 | 7.275 | +0.46% | -23.86% | 6.422 / 6.739 / 9.338 | 6188 |
| `mixed_unidad` | 5.991 | 6.483 | 6.913 | +8.48% | -5.98% | 6.988 / 7.308 / 9.382 | 6576 |

## Focused repeat with contiguous arrays / Repetición con arrays contiguos

| Load / Carga | R110 ms | R111 ms | PHP 8.4.27 ms | vs. R110 | vs. PHP | p95 ms R110 / R111 / PHP | R111 RSS KiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| `inclusiones` | 9.463 | 7.687 | 9.992 | -19.03% | -21.98% | 10.805 / 8.864 / 11.873 | 5660 |
| `closure_directa` | 6.945 | 6.828 | 7.481 | -0.53% | -7.66% | 7.743 / 7.875 / 9.961 | 6576 |
| `inclusiones_relativas_unidad` | 14.074 | 10.208 | 10.411 | -27.36% | -1.81% | 15.071 / 11.440 / 13.186 | 5432 |

## Focused repeat with segmented arrays / Repetición con arrays segmentados

| Load / Carga | R110 ms | R111 ms | PHP 8.4.27 ms | vs. R110 | vs. PHP | p95 ms R110 / R111 / PHP | R111 RSS KiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| `inclusiones` | 9.415 | 7.689 | 9.900 | -18.06% | -22.11% | 10.423 / 8.457 / 12.827 | 5768 |
| `closure_directa` | 7.180 | 6.988 | 7.004 | -1.47% | +0.83% | 8.102 / 7.970 / 9.104 | 6472 |
| `inclusiones_relativas_unidad` | 14.432 | 10.317 | 10.624 | -27.81% | -1.58% | 15.621 / 11.636 / 12.967 | 5536 |

## Array writes confirmation / Confirmación de escrituras de arrays

| Load / Carga | R110 ms | R111 ms | PHP 8.4.27 ms | vs. R110 | vs. PHP | p95 ms R110 / R111 / PHP | R111 RSS KiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| `packed_unidad` | 5.540 | 5.512 | 6.755 | +1.16% | -19.99% | 6.225 / 6.486 / 9.006 | 6180 |
| `mixed_unidad` | 5.898 | 6.341 | 6.704 | +7.52% | -5.41% | 7.033 / 7.261 / 8.454 | 6584 |
