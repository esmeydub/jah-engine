# R65 · Velocidad de procesos CLI

Medianas en milisegundos. Menos tiempo es mejor. Los porcentajes expresan el cambio de tiempo de R65 frente al motor indicado. Para la función simple se informa la mediana de las medianas y de los cambios de las series estables.

| Carga | R64 | R65 | PHP 8.4.27 | vs. R64 | vs. PHP | Estado |
|---|---:|---:|---:|---:|---:|---|
| control | 1.876 | 1.868 | 5.421 | -0.42 % | -65.54 % | estable |
| suma | 6.007 | 6.038 | 6.518 | +0.51 % | -7.37 % | estable |
| funcion | 4.077 | 4.140 | 6.130 | +1.48 % | -32.17 % | cumple |
| propiedad | 5.275 | 5.302 | 5.650 | +0.50 % | -6.16 % | estable |
| array | 6.540 | 6.187 | 6.218 | -5.40 % | -0.49 % | estable |
| anidada | 7.310 | 7.268 | 6.027 | -0.58 % | +20.59 % | estable |
| compuesta | 5.756 | 5.869 | 6.145 | +1.96 % | -4.50 % | estable |
| referencia | 6.986 | 6.803 | 6.174 | -2.62 % | +10.18 % | estable |

La carga simple llama 50,000 veces a una función que suma uno. La compuesta llama 50,000 veces a una función de dos argumentos con multiplicación y suma. La anidada invoca dos funciones por iteración en 25,000 iteraciones. La carga de referencia actualiza un entero 30,000 veces. Los demás controles miden salida mínima, 200,000 sumas, 30,000 lecturas y escrituras de propiedad y 50,000 lecturas de array.

## Series completas

Cada tiempo indica mediana (p95) en ms. Se conservan los intentos con A/A fuera del umbral.

| Serie | Carga | A/A | R64 | R65 | PHP | Estable |
|---|---|---:|---:|---:|---:|---|
| 1.1 | funcion | 0.44 % | 4.077 (5.036) | 4.140 (5.006) | 6.103 (7.601) | sí |
| 2.1 | control | 3.31 % | 1.876 (2.278) | 1.868 (2.547) | 5.421 (6.402) | sí |
| 3.1 | suma | 1.49 % | 6.007 (6.766) | 6.038 (7.087) | 6.518 (7.416) | sí |
| 4.1 | compuesta | 0.85 % | 5.756 (6.721) | 5.869 (7.053) | 6.145 (7.232) | sí |
| 5.1 | anidada | 5.11 % | 7.710 (8.627) | 7.534 (8.583) | 6.371 (7.507) | no |
| 5.2 | anidada | 1.47 % | 7.310 (8.273) | 7.268 (8.231) | 6.027 (7.037) | sí |
| 6.1 | funcion | 3.20 % | 4.077 (5.012) | 4.137 (5.182) | 6.205 (7.093) | sí |
| 7.1 | propiedad | 1.60 % | 5.275 (6.305) | 5.302 (6.410) | 5.650 (6.680) | sí |
| 8.1 | array | 2.64 % | 6.540 (7.497) | 6.187 (7.033) | 6.218 (7.293) | sí |
| 9.1 | referencia | 0.46 % | 6.986 (7.802) | 6.803 (8.114) | 6.174 (7.565) | sí |
| 10.1 | funcion | 5.85 % | 4.022 (4.863) | 4.077 (5.020) | 5.781 (7.031) | no |
| 10.2 | funcion | 0.84 % | 4.296 (5.099) | 4.211 (5.207) | 6.130 (7.004) | sí |

## Mediana del pico RSS en KiB

Tres ejecuciones separadas por motor y carga. Se registró el máximo residente mediante %M de zsh en Linux.

| Carga | R64 | R65 | PHP 8.4.27 |
|---|---:|---:|---:|
| control | 4060 | 4176 | 14064 |
| suma | 4076 | 4176 | 14252 |
| funcion | 4072 | 4024 | 14064 |
| propiedad | 4280 | 4456 | 14164 |
| array | 4320 | 4332 | 14372 |
| anidada | 4364 | 4204 | 14232 |
| compuesta | 4148 | 3972 | 14348 |
| referencia | 4460 | 4276 | 14252 |

Se verificaron 2,628 procesos cronometrados con calentamientos y 72 mediciones separadas de memoria. Los tiempos incluyen arranque, lectura, compilación y ejecución del mismo archivo. PHP se ejecutó con -n y Rust en modo contiguo con --php-fatal. Estos datos describen las cargas locales y no aíslan el tiempo interno de la VM.

[Protocolo de medición](PROTOCOLO.md)
