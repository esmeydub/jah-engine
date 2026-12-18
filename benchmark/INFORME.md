# R66 · Velocidad de procesos CLI

Medianas en milisegundos. Menos tiempo es mejor. Los porcentajes expresan el cambio de tiempo de R66 frente al motor indicado. Para la función simple se informa la mediana de las medianas y de los cambios de las series estables.

| Carga | R65 | R66 | PHP 8.4.27 | vs. R65 | vs. PHP | Estado |
|---|---:|---:|---:|---:|---:|---|
| control | 1.852 | 1.831 | 4.841 | -1.11 % | -62.16 % | estable |
| suma | 6.303 | 6.173 | 7.061 | -2.06 % | -12.58 % | estable |
| funcion | 4.020 | 4.074 | 6.102 | +1.37 % | -33.22 % | cumple |
| propiedad | 5.431 | 5.491 | 5.979 | +1.10 % | -8.16 % | estable |
| array | 6.203 | 6.173 | 5.909 | -0.48 % | +4.47 % | estable |
| anidada | 7.178 | 7.137 | 5.959 | -0.56 % | +19.78 % | estable |
| compuesta | 5.966 | 5.817 | 6.536 | -2.49 % | -10.99 % | estable |
| referencia | 6.789 | 6.825 | 6.232 | +0.52 % | +9.51 % | estable |

La carga simple llama 50,000 veces a una función que suma uno. La compuesta llama 50,000 veces a una función de dos argumentos con multiplicación y suma. La anidada invoca dos funciones por iteración en 25,000 iteraciones. La carga de referencia actualiza un entero 30,000 veces. Los demás controles miden salida mínima, 200,000 sumas, 30,000 lecturas y escrituras de propiedad y 50,000 lecturas de array.

## Series completas

Cada tiempo indica mediana (p95) en ms. Se conservan los intentos con A/A fuera del umbral.

| Serie | Carga | A/A | R65 | R66 | PHP | Estable |
|---|---|---:|---:|---:|---:|---|
| 1.1 | funcion | 8.60 % | 4.053 (5.074) | 4.073 (5.489) | 5.976 (7.086) | no |
| 1.2 | funcion | 18.01 % | 4.072 (5.043) | 4.131 (5.246) | 6.115 (8.181) | no |
| 2.1 | control | 3.87 % | 1.852 (2.880) | 1.831 (2.658) | 4.841 (5.783) | sí |
| 3.1 | suma | 3.21 % | 6.303 (7.053) | 6.173 (7.024) | 7.061 (8.466) | sí |
| 4.1 | compuesta | 6.44 % | 5.904 (6.958) | 5.834 (7.061) | 6.575 (7.932) | no |
| 4.2 | compuesta | 3.73 % | 5.966 (7.003) | 5.817 (6.593) | 6.536 (7.437) | sí |
| 5.1 | anidada | 2.31 % | 7.178 (7.921) | 7.137 (8.191) | 5.959 (6.749) | sí |
| 6.1 | funcion | 0.36 % | 3.997 (5.098) | 4.123 (5.003) | 6.091 (7.052) | sí |
| 7.1 | propiedad | 0.36 % | 5.431 (6.370) | 5.491 (6.349) | 5.979 (7.315) | sí |
| 8.1 | array | 0.56 % | 6.203 (7.147) | 6.173 (7.260) | 5.909 (6.951) | sí |
| 9.1 | referencia | 1.74 % | 6.789 (7.830) | 6.825 (8.033) | 6.232 (7.609) | sí |
| 10.1 | funcion | 0.86 % | 4.042 (4.988) | 4.026 (4.868) | 6.112 (7.086) | sí |

## Mediana del pico RSS en KiB

Tres ejecuciones separadas por motor y carga. Se registró el máximo residente mediante %M de zsh en Linux.

| Carga | R65 | R66 | PHP 8.4.27 |
|---|---:|---:|---:|
| control | 4028 | 4032 | 14252 |
| suma | 4056 | 3972 | 14304 |
| funcion | 3960 | 4180 | 14248 |
| propiedad | 4264 | 4304 | 14352 |
| array | 4112 | 4292 | 14264 |
| anidada | 4328 | 4308 | 14252 |
| compuesta | 3972 | 4160 | 14260 |
| referencia | 4204 | 4316 | 14300 |

Se verificaron 2,628 procesos cronometrados con calentamientos y 72 mediciones separadas de memoria. Los tiempos incluyen arranque, lectura, compilación y ejecución del mismo archivo. PHP se ejecutó con -n y Rust en modo contiguo con --php-fatal. Estos datos describen las cargas locales y no aíslan el tiempo interno de la VM.

[Protocolo de medición](PROTOCOLO.md)
