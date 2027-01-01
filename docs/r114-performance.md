# R114 · Relative PHP includes / Inclusiones relativas de PHP

## English

The unit compiler retains immutable line offsets and records whether an include needs declaration checks or function indexing. A reused unit still creates its own trace source and anonymous-class sequence. The loader borrows the converted path string and formats Linux descriptor paths on the stack. It resolves and validates every path and charges fresh bytes for each executed include. Predictor retains its policy.

Relative includes reached measured parity with PHP 8.4.27. Elapsed-time changes were -1.0% with contiguous arrays and +0.1% with segmented arrays. The workload executes 400 relative includes and checks require_once on each iteration.

Release preserved 3,938 of 4,920 PHPT passes without losses by case and mode. The same CLI passed 2,781 Rust tests and matched 72 framework checks across Laravel, Symfony, CodeIgniter, Slim and Flight. Targeted differentials checked repeated includes, mixed line endings, namespaces, strict types, anonymous classes and invalid declarations. Existing array and local-file access checks passed in both modes.

## Español

El compilador de unidades conserva las posiciones de línea y registra si la inclusión necesita validar declaraciones o indexar funciones. Cada ejecución registra su propia fuente de diagnóstico y conserva la secuencia de clases anónimas. El cargador toma prestada la ruta convertida y prepara en la pila las rutas de los descriptores de Linux. Sigue resolviendo y validando cada ruta y descontando los bytes recién leídos de cada inclusión ejecutada. Predictor conserva su política.

Las inclusiones relativas alcanzaron tiempos equivalentes a PHP 8.4.27. Los cambios medidos fueron -1,0 % con arrays contiguos y 0,1 % con arrays segmentados. La carga ejecuta 400 inclusiones relativas y comprueba require_once en cada iteración.

Release conservó 3938 de 4920 PHPT, sin pérdidas por caso ni modo. La misma CLI pasó 2781 pruebas Rust e igualó 72 comprobaciones de Laravel, Symfony, CodeIgniter, Slim y Flight. Las pruebas diferenciales cubrieron inclusiones repetidas, saltos de línea mixtos, espacios de nombres, tipos estrictos, clases anónimas y declaraciones inválidas. Las comprobaciones de arrays y de acceso a archivos locales pasaron en ambos modos.

## Measurements / Mediciones

48 fresh CLI processes per engine and series with byte output, stderr and exit code checked. A/A uses R113 and excludes series whose medians differ by over 5%. The full comparison uses contiguous arrays. The focused runs schedule three series per load and mode. The timing columns report medians across accepted series. The percentage columns report the median of changes within each series. Positive changes indicate longer times. Build time was 2m 39s.

48 procesos CLI nuevos por motor y serie, con verificación de salida, stderr y código de salida. El control A/A usa R113 y excluye series con más del 5 % de diferencia entre medianas. La comparación general usa arrays contiguos. Las mediciones específicas programan tres series por carga y modo. Las columnas de tiempo muestran medianas entre series aceptadas. Las columnas de porcentaje muestran la mediana de los cambios calculados dentro de cada serie. Los cambios positivos indican mayor tiempo. La compilación tardó 2m 39s.

CPU 15 · AMD Ryzen 9 PRO 7940HS w/ Radeon 780M Graphics

Release SHA-256

`67b7b5f657088e049f9e9cff3283d8e84468d72cba7c2c4d92a10ea4f1ed162b`


## Full comparison / Comparación general

| Load / Carga | R112 ms | R113 ms | R114 ms | PHP 8.4.27 ms | vs. R112 | vs. R113 | vs. PHP | p95 ms R112 / R113 / R114 / PHP | R114 RSS KiB | Accepted series / Series aceptadas |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `control` | 2.109 | 2.110 | 2.029 | 6.820 | -3.79% | -3.83% | -70.25% | 3.075 / 3.127 / 3.174 / 9.534 | 5688 | 1 |
| `suma` | 6.036 | 6.022 | 5.932 | 7.071 | -1.74% | -1.50% | -16.12% | 6.879 / 7.000 / 6.995 / 9.009 | 5424 | 1 |
| `funcion` | 4.330 | 4.378 | 4.343 | 7.148 | +0.30% | -0.81% | -39.24% | 5.496 / 5.217 / 5.179 / 9.111 | 5624 | 1 |
| `propiedad` | 5.120 | 5.280 | 5.355 | 7.042 | +4.59% | +1.42% | -23.96% | 6.080 / 6.161 / 6.268 / 9.320 | 6200 | 1 |
| `array` | 6.777 | 6.395 | 6.233 | 6.984 | -8.01% | -2.53% | -10.75% | 7.410 / 7.364 / 7.375 / 9.590 | 6524 | 1 |
| `anidada` | 3.601 | 3.419 | 3.576 | 7.515 | -0.68% | +4.61% | -52.41% | 4.923 / 4.545 / 4.560 / 9.292 | 5640 | 1 |
| `compuesta` | 6.106 | 6.021 | 5.981 | 7.574 | -2.05% | -0.67% | -21.03% | 6.955 / 6.979 / 6.957 / 9.630 | 5760 | 1 |
| `referencia` | 3.457 | 3.426 | 3.398 | 6.865 | -1.70% | -0.80% | -50.49% | 4.342 / 4.615 / 4.367 / 9.051 | 5500 | 1 |
| `expresion_unidad` | 2.507 | 2.632 | 2.559 | 6.149 | +2.07% | -2.75% | -58.38% | 3.642 / 3.631 / 3.512 / 8.974 | 6644 | 1 |
| `metodo_unidad` | 5.163 | 5.045 | 5.187 | 6.667 | +0.48% | +2.83% | -22.20% | 6.223 / 5.996 / 6.284 / 9.189 | 6824 | 1 |
| `polimorfico` | 6.189 | 6.334 | 6.254 | 7.561 | +1.06% | -1.26% | -17.28% | 7.156 / 7.287 / 7.123 / 9.982 | 6852 | 1 |
| `clases` | 6.497 | 6.673 | 6.696 | 7.279 | +3.06% | +0.33% | -8.01% | 7.782 / 7.805 / 7.592 / 9.162 | 6988 | 1 |
| `alternancia` | 6.208 | 6.163 | 6.100 | 6.988 | -1.74% | -1.01% | -12.70% | 7.311 / 6.820 / 7.031 / 9.444 | 6912 | 1 |
| `inclusiones` | 7.489 | 7.609 | 7.180 | 9.488 | -4.12% | -5.64% | -24.32% | 8.473 / 8.613 / 8.242 / 11.584 | 5676 | 1 |
| `closure_directa` | 6.816 | 6.870 | 6.822 | 7.135 | +0.09% | -0.71% | -4.39% | 7.809 / 7.929 / 7.958 / 9.737 | 6708 | 1 |
| `packed_unidad` | 5.384 | 5.407 | 5.409 | 6.957 | +2.60% | +0.10% | -22.26% | 6.269 / 6.283 / 6.544 / 9.434 | 6476 | 3 |
| `mixed_unidad` | 5.520 | 5.524 | 5.499 | 6.994 | +0.29% | +0.37% | -18.11% | 6.555 / 6.647 / 6.300 / 9.650 | 6544 | 3 |

## Focused repeat with contiguous arrays / Repetición con arrays contiguos

| Load / Carga | R112 ms | R113 ms | R114 ms | PHP 8.4.27 ms | vs. R112 | vs. R113 | vs. PHP | p95 ms R112 / R113 / R114 / PHP | R114 RSS KiB | Accepted series / Series aceptadas |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `dense_rotating_unidad` | 5.313 | 5.162 | 5.185 | 6.996 | -2.39% | -0.60% | -24.99% | 6.511 / 6.217 / 6.396 / 9.121 | 6456 | 3 |
| `mixed_unidad` | 5.554 | 5.558 | 5.482 | 6.912 | -1.21% | -1.37% | -15.58% | 6.917 / 6.820 / 6.621 / 8.884 | 6768 | 3 |
| `mixed_rotating_unidad` | 7.040 | 6.497 | 6.528 | 6.901 | -9.59% | -1.86% | -8.37% | 8.144 / 7.809 / 7.261 / 9.260 | 6840 | 3 |
| `inclusiones` | 7.492 | 7.627 | 7.302 | 9.308 | -2.53% | -3.48% | -21.55% | 8.489 / 8.541 / 8.520 / 11.488 | 5712 | 3 |
| `inclusiones_relativas_unidad` | 10.145 | 10.095 | 9.953 | 9.805 | -1.77% | -1.40% | -1.00% | 11.786 / 11.755 / 11.714 / 12.830 | 5796 | 3 |
| `array` | 6.762 | 6.284 | 6.262 | 6.926 | -6.42% | -0.34% | -9.58% | 7.700 / 7.130 / 7.049 / 9.429 | 6512 | 3 |

## Focused repeat with segmented arrays / Repetición con arrays segmentados

| Load / Carga | R112 ms | R113 ms | R114 ms | PHP 8.4.27 ms | vs. R112 | vs. R113 | vs. PHP | p95 ms R112 / R113 / R114 / PHP | R114 RSS KiB | Accepted series / Series aceptadas |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `dense_rotating_unidad` | 5.308 | 5.100 | 5.114 | 6.675 | -3.92% | +0.27% | -23.99% | 6.234 / 6.022 / 6.084 / 8.706 | 6088 | 3 |
| `mixed_unidad` | 5.488 | 5.505 | 5.367 | 6.651 | -2.39% | -2.50% | -18.38% | 6.306 / 6.288 / 6.152 / 9.085 | 6756 | 3 |
| `mixed_rotating_unidad` | 6.984 | 6.476 | 6.482 | 6.982 | -7.19% | +0.08% | -7.16% | 7.943 / 7.398 / 7.459 / 9.384 | 6512 | 2 |
| `inclusiones` | 7.336 | 7.428 | 7.112 | 9.093 | -3.49% | -4.26% | -21.69% | 8.556 / 8.747 / 9.302 / 11.424 | 6072 | 3 |
| `inclusiones_relativas_unidad` | 9.957 | 9.861 | 9.620 | 9.609 | -3.39% | -2.39% | +0.12% | 10.804 / 11.002 / 10.633 / 11.890 | 5472 | 3 |
| `array` | 6.694 | 6.219 | 6.286 | 6.743 | -4.39% | +0.82% | -6.79% | 7.611 / 7.445 / 7.157 / 8.685 | 6332 | 3 |
