# R112 · Mixed array writes / Escrituras de arrays mixtos

## English

R112 stores byte keys of up to 15 bytes within the key itself. Longer keys keep ref-counted storage. Hashing and equality use the integer or byte value, independent of storage. The VM writes directly to an existing array for a simple last dimension and keeps the ordinary paths for COW, aliases, string offsets, and new arrays. The R111 include loader and Predictor retain their behavior.

The mixed write workload took 11.4% less time than R111 in the full comparison. The inclusion workload took 13.0% less time than PHP 8.4.27. The reserved mixed workload with rotating short and long keys improved against R111 and took about 2% more time than R110. The R111 reserved relative include workload stayed within 1% of PHP. Packed array reads took 8.9% more time than R111 in contiguous mode and 6.5% more in segmented mode in the focused runs.

Release preserved 3,938 of 4,920 PHPT passes without losses by case and mode. The same CLI passed 2,781 Rust tests and matched 72 framework checks across Laravel, Symfony, CodeIgniter, Slim and Flight. PHP differentials verified binary keys, canonical decimal and out-of-range keys, copy-on-write, reference writes, nesting, cursor and insertion order. The local inclusion differential and file access checks passed again in both array modes.

## Español

R112 guarda directamente en la clave las cadenas de hasta 15 bytes. Las más largas conservan almacenamiento con conteo de referencias. El hash y la igualdad usan el valor entero o los bytes con independencia de su almacenamiento. La VM escribe directamente en un array existente al asignar una dimensión final simple y conserva las rutas de copia al escribir, alias, offsets de cadenas y creación de arrays. El cargador de inclusiones de R111 y Predictor conservan su comportamiento.

La carga de escrituras mixtas tardó un 11,4 % menos que R111 en la comparación general. La de inclusiones tardó un 13,0 % menos que PHP 8.4.27. La carga reservada que alterna claves cortas y largas mejoró frente a R111 y tardó cerca de un 2 % más que R110. La carga reservada de inclusiones relativas de R111 quedó a menos de un 1,1 % de PHP. En las repeticiones, la lectura de arrays contiguos tardó un 8,9 % más que en R111 y la lectura de segmentados un 6,5 % más.

Release conservó 3938 de 4920 PHPT, sin pérdidas por caso ni modo. La misma CLI pasó 2781 pruebas Rust e igualó 72 comprobaciones de Laravel, Symfony, CodeIgniter, Slim y Flight. Las pruebas diferenciales con PHP verificaron claves binarias, claves decimales canónicas y fuera de rango, copia al escribir, escritura por referencia, anidamiento, cursor y orden de inserción. Las pruebas diferenciales y de acceso del cargador de inclusiones volvieron a pasar en ambos modos de arrays.

## Measurements / Mediciones

48 fresh CLI processes per engine and series, with byte output, stderr and exit code checked. A/A uses R111 and excludes series whose medians differ by over 5%. The full comparison uses contiguous arrays. The focused runs repeat each load three times per array mode. Percentage columns use medians of the individual series changes. Positive values mean longer times. Build time was 2m 30s.

48 procesos CLI nuevos por motor y serie, con comprobación de bytes de salida, stderr y código de salida. El control A/A usa R111 y excluye series con más del 5 % de diferencia entre medianas. La comparación general usa arrays contiguos. Las mediciones dirigidas repiten cada carga tres veces por modo. Las columnas de porcentaje usan la mediana de los cambios por serie. Los valores positivos indican mayor tiempo. La compilación tardó 2m 30s.

CPU 15 · AMD Ryzen 9 PRO 7940HS w/ Radeon 780M Graphics

Release SHA-256

`bf38035fce6ac64aedd9108775746f58317ba060a81931a4f8c3a3a919c276bb`


## Full comparison / Comparación general

| Load / Carga | R110 ms | R111 ms | R112 ms | PHP 8.4.27 ms | vs. R110 | vs. R111 | vs. PHP | p95 ms R110 / R111 / R112 / PHP | R112 RSS KiB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `control` | 2.001 | 2.002 | 2.023 | 6.083 | +1.09% | +1.02% | -66.75% | 2.595 / 2.885 / 2.980 / 8.342 | 5448 |
| `suma` | 5.813 | 5.817 | 5.810 | 7.011 | -0.04% | -0.12% | -17.13% | 6.628 / 7.005 / 6.602 / 9.278 | 5508 |
| `funcion` | 4.229 | 4.318 | 4.300 | 6.871 | +1.69% | -0.40% | -37.41% | 5.085 / 5.589 / 5.114 / 9.205 | 5636 |
| `propiedad` | 5.042 | 5.137 | 5.033 | 6.616 | -0.18% | -2.01% | -23.92% | 5.874 / 6.007 / 6.077 / 8.256 | 6236 |
| `array` | 6.248 | 6.379 | 6.733 | 6.621 | +7.77% | +5.55% | +1.68% | 7.242 / 7.938 / 7.500 / 9.645 | 6228 |
| `anidada` | 3.373 | 3.385 | 3.402 | 6.744 | +0.86% | +0.50% | -49.56% | 4.358 / 4.172 / 4.315 / 8.780 | 5552 |
| `compuesta` | 6.041 | 6.014 | 6.076 | 7.176 | +0.59% | +1.03% | -15.32% | 8.750 / 6.970 / 8.216 / 10.754 | 5652 |
| `referencia` | 3.476 | 3.397 | 3.450 | 6.634 | -0.76% | +1.55% | -48.00% | 4.250 / 4.282 / 4.448 / 8.993 | 5748 |
| `expresion_unidad` | 2.652 | 2.595 | 2.627 | 6.103 | -0.94% | +1.22% | -56.96% | 3.625 / 3.538 / 3.418 / 8.945 | 6320 |
| `metodo_unidad` | 4.987 | 4.942 | 4.901 | 6.401 | -1.72% | -0.82% | -23.43% | 6.053 / 5.998 / 5.802 / 8.237 | 6940 |
| `polimorfico` | 6.016 | 5.997 | 5.986 | 6.656 | -0.49% | -0.18% | -10.06% | 7.169 / 6.728 / 6.861 / 9.076 | 6616 |
| `clases` | 6.627 | 6.489 | 6.372 | 6.672 | -3.86% | -1.81% | -4.50% | 7.666 / 7.620 / 7.841 / 9.457 | 6572 |
| `alternancia` | 5.958 | 6.138 | 6.068 | 6.727 | +1.83% | -1.14% | -9.80% | 7.365 / 7.256 / 7.301 / 9.382 | 6976 |
| `inclusiones` | 9.155 | 7.371 | 7.673 | 8.815 | -16.19% | +4.10% | -12.96% | 10.199 / 8.243 / 8.303 / 11.001 | 5508 |
| `closure_directa` | 6.950 | 6.799 | 6.799 | 6.647 | -2.18% | -0.00% | +2.28% | 7.451 / 7.726 / 7.871 / 8.338 | 6808 |
| `packed_unidad` | 5.403 | 5.414 | 5.211 | 6.557 | -3.23% | -4.28% | -20.82% | 6.378 / 6.255 / 6.094 / 9.266 | 6104 |
| `mixed_unidad` | 5.822 | 6.254 | 5.427 | 6.685 | -6.62% | -11.36% | -19.31% | 7.197 / 7.112 / 6.704 / 9.097 | 6456 |

## Focused repeat with contiguous arrays / Repetición con arrays contiguos

| Load / Carga | R110 ms | R111 ms | R112 ms | PHP 8.4.27 ms | vs. R110 | vs. R111 | vs. PHP | p95 ms R110 / R111 / R112 / PHP | R112 RSS KiB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `mixed_unidad` | 5.842 | 6.252 | 5.398 | 6.669 | -7.60% | -13.83% | -16.29% | 6.822 / 7.024 / 6.321 / 9.751 | 6428 |
| `mixed_rotating_unidad` | 6.929 | 7.527 | 7.068 | 7.070 | +1.99% | -6.42% | +0.63% | 7.993 / 8.383 / 8.469 / 9.631 | 6568 |
| `inclusiones` | 9.065 | 7.423 | 7.488 | 8.825 | -17.19% | +1.57% | -15.66% | 10.851 / 8.605 / 8.874 / 12.048 | 5528 |
| `inclusiones_relativas_unidad` | 13.685 | 9.986 | 9.903 | 9.891 | -27.48% | -0.32% | +0.13% | 14.791 / 12.064 / 11.101 / 13.094 | 5600 |
| `array` | 6.222 | 6.336 | 6.775 | 7.058 | +7.26% | +8.86% | -2.99% | 7.274 / 7.089 / 7.822 / 9.644 | 6128 |

## Focused repeat with segmented arrays / Repetición con arrays segmentados

| Load / Carga | R110 ms | R111 ms | R112 ms | PHP 8.4.27 ms | vs. R110 | vs. R111 | vs. PHP | p95 ms R110 / R111 / R112 / PHP | R112 RSS KiB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `mixed_unidad` | 5.765 | 6.248 | 5.486 | 6.383 | -4.84% | -12.07% | -13.09% | 6.826 / 7.112 / 6.433 / 9.186 | 6260 |
| `mixed_rotating_unidad` | 6.815 | 7.364 | 7.050 | 6.791 | +2.12% | -4.10% | +3.81% | 7.889 / 8.497 / 8.203 / 9.607 | 6508 |
| `inclusiones` | 9.073 | 7.376 | 7.438 | 8.792 | -18.31% | +0.58% | -15.40% | 10.460 / 8.661 / 8.382 / 11.215 | 5816 |
| `inclusiones_relativas_unidad` | 13.831 | 10.139 | 9.993 | 9.833 | -27.75% | -0.73% | +1.00% | 16.112 / 11.421 / 11.817 / 13.625 | 5648 |
| `array` | 6.335 | 6.244 | 6.754 | 6.498 | +6.43% | +6.47% | +3.95% | 7.201 / 7.617 / 7.884 / 9.500 | 6156 |
