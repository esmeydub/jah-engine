# R68 · Velocidad de procesos CLI

Medianas en milisegundos. Menos tiempo es mejor. Los porcentajes expresan el cambio de tiempo de R68 frente al motor indicado. Para la función simple se informa la mediana de las medianas y de los cambios de las series estables.

| Carga | R67 | R68 | PHP 8.4.27 | vs. R67 | vs. PHP | Estado |
|---|---:|---:|---:|---:|---:|---|
| control | 1.905 | 1.931 | 5.074 | +1.35 % | -61.94 % | estable |
| suma | 5.869 | 6.098 | 6.162 | +3.90 % | -1.03 % | estable |
| funcion | 4.373 | 4.264 | 6.077 | -2.42 % | -29.79 % | cumple |
| propiedad | 5.762 | 5.635 | 6.103 | -2.20 % | -7.68 % | estable |
| array | 6.068 | 6.089 | 5.684 | +0.35 % | +7.13 % | estable |
| anidada | 7.378 | 8.209 | 6.379 | +11.26 % | +28.69 % | revisar |
| compuesta | 5.860 | 5.562 | 5.551 | -5.09 % | +0.19 % | estable |
| referencia | 6.503 | 7.198 | 5.882 | +10.69 % | +22.37 % | revisar |

La carga simple llama 50,000 veces a una función que suma uno. La compuesta llama 50,000 veces a una función de dos argumentos con multiplicación y suma. La anidada invoca dos funciones por iteración en 25,000 iteraciones. La carga de referencia actualiza un entero 30,000 veces. Los demás controles miden salida mínima, 200,000 sumas, 30,000 lecturas y escrituras de propiedad y 50,000 lecturas de array.

## Series completas

Cada tiempo indica mediana (p95) en ms. Se conservan los intentos con A/A fuera del umbral.

| Serie | Carga | A/A | R67 | R68 | PHP | Estable |
|---|---|---:|---:|---:|---:|---|
| 1.1 | funcion | 0.75 % | 4.244 (5.196) | 4.228 (5.105) | 6.187 (7.009) | sí |
| 2.1 | control | 0.90 % | 1.905 (2.504) | 1.931 (2.467) | 5.074 (6.186) | sí |
| 3.1 | suma | 2.39 % | 5.869 (7.062) | 6.098 (7.267) | 6.162 (7.502) | sí |
| 4.1 | compuesta | 1.05 % | 5.860 (6.401) | 5.562 (6.509) | 5.551 (6.714) | sí |
| 5.1 | anidada | 3.77 % | 7.378 (8.835) | 8.209 (9.239) | 6.379 (7.248) | sí |
| 6.1 | funcion | 5.27 % | 4.089 (5.049) | 4.123 (4.960) | 5.671 (6.843) | no |
| 6.2 | funcion | 5.49 % | 4.077 (5.163) | 4.141 (5.027) | 5.670 (6.654) | no |
| 7.1 | propiedad | 1.11 % | 5.762 (6.452) | 5.635 (6.803) | 6.103 (7.281) | sí |
| 8.1 | array | 1.42 % | 6.068 (8.498) | 6.089 (6.866) | 5.684 (6.569) | sí |
| 9.1 | referencia | 7.39 % | 6.842 (7.838) | 7.622 (8.812) | 6.131 (6.967) | no |
| 9.2 | referencia | 1.46 % | 6.503 (7.583) | 7.198 (8.136) | 5.882 (6.719) | sí |
| 10.1 | funcion | 14.15 % | 4.104 (4.965) | 4.318 (5.113) | 5.999 (6.992) | no |
| 10.2 | funcion | 3.98 % | 4.502 (5.120) | 4.301 (5.366) | 5.966 (6.927) | sí |

## Mediana del pico RSS en KiB

Tres ejecuciones separadas por motor y carga. Se registró el máximo residente mediante %M de zsh en Linux.

| Carga | R67 | R68 | PHP 8.4.27 |
|---|---:|---:|---:|
| control | 4308 | 4192 | 15716 |
| suma | 4260 | 4272 | 15644 |
| funcion | 4340 | 4036 | 15592 |
| propiedad | 4436 | 4352 | 15660 |
| array | 4636 | 4452 | 15656 |
| anidada | 4520 | 4372 | 15532 |
| compuesta | 4384 | 4212 | 15716 |
| referencia | 4584 | 4440 | 15580 |

Se verificaron 2,847 procesos cronometrados con calentamientos y 72 mediciones separadas de memoria. Los tiempos incluyen arranque, lectura, compilación y ejecución del mismo archivo. PHP se ejecutó con -n y Rust en modo contiguo con --php-fatal. Estos datos describen las cargas locales y no aíslan el tiempo interno de la VM.

[Protocolo de medición](PROTOCOLO.md)
