# R113 · Dense array reads / Lectura de arrays densos

## English

The VM reads an existing dense offset directly when the source slots already hold an array and an integer. This lookup is valid in contiguous and segmented storage and keeps heap dereferencing for reference elements. Missing keys, mixed arrays, coercions and diagnostics use the ordinary operation. The mixed write path, inclusion loader and Predictor retain their behavior.

On the main dense read workload, R113 took 9.5% less time than R112 in the full comparison. The reserved dense workload rotates offsets across 1,024 values to exercise several storage blocks. Mixed writes and the primary inclusion workload kept their R112 gains in both modes. The reserved relative inclusion workload took within 1% of R112 in both modes and 1.4% to 3.0% more time than PHP in these repeats.

Release preserved 3,938 of 4,920 PHPT passes without losses by case and mode. The same CLI passed 2,781 Rust tests and matched 72 framework checks across Laravel, Symfony, CodeIgniter, Slim and Flight. Differential PHP runs covered negative and missing offsets, offsets around segment boundaries, converted keys, aliased slots and values, promotion to mixed storage, and copy-on-write. The mixed-write and inclusion checks from the previous revisions passed again in both modes.

## Español

La VM lee directamente un índice existente de un array denso cuando las ranuras ya contienen el array y un entero. La búsqueda funciona con almacenamiento contiguo y segmentado y conserva la desreferenciación de los elementos que son referencias. Las claves ausentes, los arrays mixtos, las coerciones y los diagnósticos pasan por la operación ordinaria. La escritura mixta, el cargador de inclusiones y Predictor conservan su comportamiento.

En la carga principal de lectura densa, R113 tardó un 9,5 % menos que R112 en la comparación general. La carga densa reservada alterna índices entre 1024 valores y atraviesa varios bloques de almacenamiento. Las escrituras mixtas y la carga principal de inclusiones conservaron las mejoras de R112 en ambos modos. La carga reservada de inclusiones relativas quedó a menos de un 1 % de R112 y tardó entre un 1,4 % y un 3,0 % más que PHP en estas repeticiones.

Release conservó 3938 de 4920 PHPT, sin pérdidas por caso ni modo. La misma CLI pasó 2781 pruebas Rust e igualó 72 comprobaciones de Laravel, Symfony, CodeIgniter, Slim y Flight. Las pruebas diferenciales con PHP cubrieron índices negativos y ausentes, límites de segmentos, conversión de claves, ranuras y valores por referencia, promoción a almacenamiento mixto y copia al escribir. Volvieron a pasar las pruebas de escritura mixta e inclusiones de las revisiones anteriores en ambos modos.

## Measurements / Mediciones

48 fresh CLI processes per engine and series with byte output, stderr and exit code checked. A/A uses R112 and excludes series whose medians differ by over 5%. The full comparison uses contiguous arrays. The focused runs schedule three series per load and array mode. The table shows how many passed A/A. Each percentage column reports the median change across its accepted series. Positive values indicate longer times. Build time was 2m 42s.

48 procesos CLI nuevos por motor y serie, con comprobación de bytes de salida, stderr y código de salida. El control A/A usa R112 y excluye series con más del 5 % de diferencia entre medianas. La comparación general usa arrays contiguos. Las mediciones dirigidas programan tres series por carga y modo. La tabla indica cuántas pasaron el control A/A. Cada columna de porcentaje muestra la mediana de los cambios en sus series aceptadas. Los valores positivos indican mayor tiempo. La compilación tardó 2m 42s.

CPU 15 · AMD Ryzen 9 PRO 7940HS w/ Radeon 780M Graphics

Release SHA-256

`73b77501e7eb74b9e7ef4a5e9a75c0d6738b248660f02f60d2b91395d29f7f88`


## Full comparison / Comparación general

| Load / Carga | R111 ms | R112 ms | R113 ms | PHP 8.4.27 ms | vs. R111 | vs. R112 | vs. PHP | p95 ms R111 / R112 / R113 / PHP | R113 RSS KiB | Accepted series / Series aceptadas |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `control` | 2.141 | 2.158 | 2.084 | 6.631 | -2.65% | -3.43% | -68.58% | 2.942 / 2.685 / 2.847 / 8.741 | 5640 | 1 |
| `suma` | 5.938 | 5.890 | 6.012 | 7.604 | +1.25% | +2.07% | -20.94% | 6.794 / 6.758 / 7.114 / 10.650 | 5676 | 1 |
| `funcion` | 4.188 | 4.278 | 4.316 | 6.732 | +3.06% | +0.89% | -35.88% | 5.356 / 5.238 / 5.458 / 8.880 | 5832 | 1 |
| `propiedad` | 5.110 | 5.046 | 5.248 | 6.679 | +2.71% | +4.00% | -21.42% | 6.193 / 6.265 / 6.580 / 8.803 | 6464 | 1 |
| `array` | 6.176 | 6.862 | 6.206 | 6.965 | +0.49% | -9.55% | -10.89% | 7.080 / 7.878 / 7.395 / 9.815 | 6160 | 1 |
| `anidada` | 3.472 | 3.411 | 3.430 | 6.855 | -1.20% | +0.54% | -49.97% | 4.361 / 4.455 / 4.997 / 9.356 | 5756 | 1 |
| `compuesta` | 6.039 | 5.815 | 5.939 | 7.395 | -1.64% | +2.15% | -19.68% | 6.683 / 6.658 / 6.912 / 9.605 | 5740 | 1 |
| `referencia` | 3.515 | 3.415 | 3.548 | 6.963 | +0.94% | +3.88% | -49.05% | 4.507 / 4.400 / 4.662 / 8.767 | 5752 | 1 |
| `expresion_unidad` | 2.594 | 2.676 | 2.764 | 6.234 | +6.53% | +3.29% | -55.67% | 3.844 / 3.826 / 3.666 / 10.130 | 6532 | 1 |
| `metodo_unidad` | 5.045 | 5.116 | 5.070 | 6.242 | +0.50% | -0.89% | -18.78% | 6.160 / 6.261 / 6.034 / 8.958 | 7024 | 1 |
| `polimorfico` | 6.157 | 5.920 | 5.935 | 6.609 | -3.61% | +0.25% | -10.20% | 6.978 / 7.021 / 6.848 / 9.153 | 6812 | 1 |
| `clases` | 6.607 | 6.652 | 6.467 | 6.526 | -2.11% | -2.78% | -0.90% | 7.776 / 7.671 / 7.059 / 9.941 | 6740 | 1 |
| `alternancia` | 6.119 | 6.329 | 6.005 | 6.365 | -1.86% | -5.11% | -5.65% | 7.003 / 6.975 / 6.918 / 9.025 | 6796 | 1 |
| `inclusiones` | 7.271 | 7.317 | 7.299 | 8.622 | +0.38% | -0.24% | -15.34% | 8.372 / 8.347 / 8.295 / 11.853 | 5740 | 1 |
| `closure_directa` | 6.840 | 6.685 | 6.957 | 6.785 | +1.72% | +4.07% | +2.54% | 8.382 / 7.997 / 8.606 / 9.224 | 6532 | 1 |
| `packed_unidad` | 5.362 | 5.252 | 5.199 | 6.659 | -2.41% | -1.24% | -21.42% | 6.159 / 6.116 / 6.211 / 8.908 | 6392 | 3 |
| `mixed_unidad` | 6.189 | 5.599 | 5.523 | 6.763 | -11.56% | -1.37% | -18.34% | 7.172 / 6.481 / 6.401 / 9.297 | 6584 | 3 |

## Focused repeat with contiguous arrays / Repetición con arrays contiguos

| Load / Carga | R111 ms | R112 ms | R113 ms | PHP 8.4.27 ms | vs. R111 | vs. R112 | vs. PHP | p95 ms R111 / R112 / R113 / PHP | R113 RSS KiB | Accepted series / Series aceptadas |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `dense_rotating_unidad` | 5.172 | 5.291 | 4.966 | 6.822 | -0.33% | -5.91% | -26.65% | 6.581 / 6.160 / 5.921 / 8.690 | 6100 | 3 |
| `mixed_unidad` | 6.327 | 5.623 | 5.545 | 6.367 | -12.36% | -0.45% | -13.12% | 7.137 / 6.655 / 6.419 / 8.760 | 6560 | 3 |
| `mixed_rotating_unidad` | 7.280 | 6.848 | 6.496 | 7.009 | -11.19% | -5.14% | -7.32% | 8.332 / 7.706 / 7.341 / 8.629 | 6816 | 3 |
| `inclusiones` | 7.376 | 7.505 | 7.368 | 9.072 | -1.19% | -1.35% | -18.78% | 8.272 / 8.486 / 8.285 / 11.184 | 6036 | 3 |
| `inclusiones_relativas_unidad` | 9.871 | 9.828 | 9.956 | 9.653 | +0.86% | +0.28% | +2.98% | 10.954 / 11.127 / 11.270 / 12.260 | 5736 | 3 |
| `array` | 6.297 | 6.599 | 6.165 | 6.738 | -2.09% | -6.57% | -8.46% | 7.291 / 7.457 / 7.228 / 8.775 | 6212 | 2 |

## Focused repeat with segmented arrays / Repetición con arrays segmentados

| Load / Carga | R111 ms | R112 ms | R113 ms | PHP 8.4.27 ms | vs. R111 | vs. R112 | vs. PHP | p95 ms R111 / R112 / R113 / PHP | R113 RSS KiB | Accepted series / Series aceptadas |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `dense_rotating_unidad` | 5.206 | 5.364 | 5.188 | 6.813 | -2.87% | -3.28% | -25.49% | 6.341 / 6.239 / 6.042 / 9.120 | 6364 | 3 |
| `mixed_unidad` | 6.201 | 5.526 | 5.480 | 6.563 | -12.74% | -0.30% | -18.34% | 7.388 / 6.413 / 6.394 / 8.826 | 6552 | 3 |
| `mixed_rotating_unidad` | 7.477 | 7.054 | 6.425 | 6.825 | -14.06% | -7.91% | -5.86% | 8.438 / 7.959 / 7.177 / 8.777 | 6808 | 3 |
| `inclusiones` | 7.327 | 7.356 | 7.360 | 8.802 | -0.57% | -0.03% | -17.19% | 8.431 / 8.242 / 8.591 / 11.567 | 5700 | 3 |
| `inclusiones_relativas_unidad` | 9.913 | 9.921 | 10.003 | 9.999 | +0.61% | +0.87% | +1.38% | 10.746 / 10.911 / 10.865 / 13.125 | 5668 | 3 |
| `array` | 6.522 | 6.764 | 6.354 | 7.008 | -1.79% | -6.91% | -10.02% | 7.949 / 7.921 / 7.613 / 9.372 | 6320 | 3 |
