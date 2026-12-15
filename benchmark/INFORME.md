# R53C2 · Velocidad de procesos CLI

Medianas en milisegundos. Menos tiempo es mejor. Los porcentajes expresan el cambio de tiempo de R53 frente al motor indicado. Para la función simple se informa la mediana de las medianas y de los cambios de las series estables.

| Carga | R52C2 | R53 | PHP 8.4.27 | vs. R52C2 | vs. PHP | Estado |
|---|---:|---:|---:|---:|---:|---|
| control | 1.882 | 1.899 | 5.666 | +0.90 % | -66.49 % | estable |
| suma | 5.641 | 5.585 | 6.597 | -1.00 % | -15.35 % | estable |
| funcion | 5.598 | 5.447 | 6.436 | -1.52 % | -15.37 % | cumple |
| propiedad | 6.121 | 6.203 | 6.265 | +1.34 % | -0.99 % | estable |
| array | 7.294 | 7.017 | 6.776 | -3.80 % | +3.56 % | estable |
| anidada | 7.859 | 7.643 | 6.610 | -2.75 % | +15.63 % | estable |
| compuesta | 7.821 | 7.643 | 6.954 | -2.28 % | +9.90 % | estable |
| referencia | 7.578 | 7.953 | 6.665 | +4.95 % | +19.33 % | estable |

La carga simple llama 50,000 veces a una función que suma uno. La compuesta llama 50,000 veces a una función de dos argumentos con multiplicación y suma. La anidada invoca dos funciones por iteración en 25,000 iteraciones. La carga de referencia actualiza un entero 30,000 veces. Los demás controles miden salida mínima, 200,000 sumas, 30,000 lecturas y escrituras de propiedad y 50,000 lecturas de array.

## Series completas

Cada tiempo indica mediana (p95) en ms. Se conservan los intentos con A/A fuera del umbral.

| Serie | Carga | A/A | R52C2 | R53 | PHP | Estable |
|---|---|---:|---:|---:|---:|---|
| 1.1 | funcion | 3.98 % | 5.598 (6.928) | 5.426 (6.849) | 6.382 (10.385) | sí |
| 2.1 | control | 0.87 % | 1.882 (2.770) | 1.899 (2.923) | 5.666 (8.038) | sí |
| 3.1 | suma | 1.07 % | 5.641 (7.599) | 5.585 (6.582) | 6.597 (10.144) | sí |
| 4.1 | compuesta | 0.06 % | 7.821 (9.099) | 7.643 (9.283) | 6.954 (10.225) | sí |
| 5.1 | anidada | 0.34 % | 7.859 (8.731) | 7.643 (9.520) | 6.610 (9.037) | sí |
| 6.1 | funcion | 4.21 % | 5.431 (6.791) | 5.447 (7.144) | 6.436 (9.498) | sí |
| 7.1 | propiedad | 1.73 % | 6.121 (7.875) | 6.203 (8.025) | 6.265 (9.117) | sí |
| 8.1 | array | 3.39 % | 7.294 (8.348) | 7.017 (8.640) | 6.776 (9.804) | sí |
| 9.1 | referencia | 1.42 % | 7.578 (9.020) | 7.953 (9.421) | 6.665 (9.045) | sí |
| 10.1 | funcion | 4.91 % | 5.629 (7.254) | 5.544 (6.572) | 6.768 (9.893) | sí |

## Mediana del pico RSS en KiB

Tres ejecuciones separadas por motor y carga. Se registró el máximo residente mediante %M de zsh en Linux.

| Carga | R52C2 | R53 | PHP 8.4.27 |
|---|---:|---:|---:|
| control | 3656 | 3704 | 15728 |
| suma | 3560 | 3696 | 15568 |
| funcion | 3452 | 3764 | 15760 |
| propiedad | 3784 | 3752 | 15496 |
| array | 3668 | 3760 | 15708 |
| anidada | 3668 | 3832 | 15544 |
| compuesta | 3608 | 3748 | 15712 |
| referencia | 3648 | 3844 | 15572 |

Se verificaron 2,190 procesos cronometrados con calentamientos y 72 mediciones separadas de memoria. Los tiempos incluyen arranque, lectura, compilación y ejecución del mismo archivo. PHP se ejecutó con -n y Rust en modo contiguo con --php-fatal. Estos datos describen las cargas locales y no aíslan el tiempo interno de la VM.

