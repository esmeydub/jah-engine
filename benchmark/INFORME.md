# R80 · Velocidad de procesos CLI

Medianas en milisegundos. Menos tiempo es mejor. Los porcentajes expresan el cambio de tiempo de R80 frente al motor indicado. Para las tres cargas con series repetidas se informa la mediana de las medianas y de los cambios de las series estables.

| Carga | R79 | R80 | PHP 8.4.27 | vs. R79 | vs. PHP | Estado |
|---|---:|---:|---:|---:|---:|---|
| control | 3.149 | 3.282 | 9.062 | +4.22 % | -63.78 % | estable |
| suma | 7.343 | 7.603 | 10.680 | +3.54 % | -28.81 % | estable |
| funcion | 5.399 | 5.535 | 10.990 | +4.30 % | -47.94 % | cumple |
| propiedad | 8.063 | 7.918 | 10.023 | -1.80 % | -21.01 % | estable |
| array | 8.610 | 8.792 | 9.971 | +2.11 % | -11.82 % | estable |
| anidada | 4.444 | 4.526 | 9.848 | +1.83 % | -54.05 % | cumple |
| compuesta | 6.809 | 7.057 | 10.678 | +3.63 % | -33.91 % | estable |
| referencia | 4.496 | 4.437 | 9.004 | -0.52 % | -50.72 % | cumple |

La carga simple llama 50,000 veces a una función que suma uno. La compuesta llama 50,000 veces a una función de dos argumentos con multiplicación y suma. La anidada invoca dos funciones por iteración en 25,000 iteraciones. La carga de referencia actualiza un entero 30,000 veces. Los demás controles miden salida mínima, 200,000 sumas, 30,000 lecturas y escrituras de propiedad y 50,000 lecturas de array.

## Series completas

Cada tiempo indica mediana (p95) en ms. Se conservan los intentos con A/A fuera del umbral.

| Serie | Carga | A/A | R79 | R80 | PHP | Estable |
|---|---|---:|---:|---:|---:|---|
| 1.1 | funcion | 2.07 % | 5.485 (7.684) | 5.721 (8.320) | 10.990 (15.216) | sí |
| 2.1 | anidada | 4.69 % | 4.444 (5.048) | 4.526 (6.578) | 9.848 (12.847) | sí |
| 3.1 | referencia | 0.71 % | 4.500 (6.613) | 4.476 (6.073) | 10.337 (14.207) | sí |
| 4.1 | control | 5.41 % | 3.130 (4.790) | 3.143 (4.192) | 8.965 (11.685) | no |
| 4.2 | control | 2.42 % | 3.149 (4.765) | 3.282 (4.206) | 9.062 (11.696) | sí |
| 5.1 | suma | 2.37 % | 7.343 (10.832) | 7.603 (9.657) | 10.680 (14.266) | sí |
| 6.1 | compuesta | 1.36 % | 6.809 (8.389) | 7.057 (9.186) | 10.678 (13.733) | sí |
| 7.1 | referencia | 10.48 % | 4.445 (5.965) | 4.582 (7.641) | 10.484 (13.823) | no |
| 7.2 | referencia | 2.36 % | 4.302 (5.420) | 4.397 (6.225) | 8.736 (13.531) | sí |
| 8.1 | funcion | 3.24 % | 5.399 (6.408) | 5.344 (6.534) | 9.641 (11.429) | sí |
| 9.1 | anidada | 5.53 % | 4.719 (5.653) | 4.520 (5.571) | 9.700 (12.058) | no |
| 9.2 | anidada | 4.16 % | 4.531 (5.741) | 4.508 (5.807) | 9.483 (11.742) | sí |
| 10.1 | propiedad | 2.75 % | 8.063 (11.286) | 7.918 (9.784) | 10.023 (13.029) | sí |
| 11.1 | array | 4.87 % | 8.610 (11.033) | 8.792 (11.782) | 9.971 (15.624) | sí |
| 12.1 | anidada | 0.89 % | 4.428 (6.548) | 4.563 (6.275) | 10.461 (13.569) | sí |
| 13.1 | referencia | 1.39 % | 4.496 (7.149) | 4.437 (6.723) | 9.004 (12.910) | sí |
| 14.1 | funcion | 2.10 % | 5.243 (7.953) | 5.535 (8.375) | 11.058 (15.110) | sí |

## Mediana del pico RSS en KiB

Tres ejecuciones separadas por motor y carga. Se registró el máximo residente mediante %M de zsh en Linux.

| Carga | R79 | R80 | PHP 8.4.27 |
|---|---:|---:|---:|
| control | 4696 | 4808 | 14284 |
| suma | 4656 | 4716 | 14248 |
| funcion | 4932 | 4848 | 14304 |
| propiedad | 5400 | 5344 | 14296 |
| array | 5284 | 5464 | 14300 |
| anidada | 4912 | 4776 | 14252 |
| compuesta | 5076 | 4876 | 14412 |
| referencia | 4776 | 4512 | 14304 |

Se verificaron 3,723 procesos cronometrados con calentamientos y 72 mediciones separadas de memoria. Los tiempos incluyen arranque, lectura, compilación y ejecución del mismo archivo. PHP se ejecutó con -n y Rust en modo contiguo con --php-fatal. Estos datos describen las cargas locales y no aíslan el tiempo interno de la VM.

## Peticiones de frameworks en CLI

Cada proceso carga la aplicación, procesa GET /ping y finaliza con la salida `200 pong`. La tabla recoge 24 muestras por motor después de cinco calentamientos. El pico RSS es la mediana de tres ejecuciones adicionales. Symfony usa la caché de producción del laboratorio. R79 no completó el arranque de Laravel ni el de Symfony. Para CodeIgniter se usa PHP 8.4.27 con intl.

| Aplicación | Motor | Mediana ms | p95 ms | Pico RSS KiB |
|---|---|---:|---:|---:|
| laravel | R80 | 277.2319 | 319.6555 | 56896 |
| laravel | PHP 8.4.27 | 58.6591 | 67.1641 | 29588 |
| symfony | R80 | 72.3637 | 79.3477 | 16648 |
| symfony | PHP 8.4.27 | 26.919 | 31.8468 | 18996 |
| flight | R80 | 11.5061 | 14.0837 | 6728 |
| flight | R79 | 10.8066 | 12.1719 | 6292 |
| flight | PHP 8.4.27 | 11.939 | 14.0821 | 14392 |
| slim | R80 | 19.1059 | 23.6975 | 7780 |
| slim | R79 | 17.9303 | 20.5308 | 7140 |
| slim | PHP 8.4.27 | 14.501 | 17.8198 | 14928 |
| codeigniter | R80 | 69.9103 | 81.137 | 15548 |
| codeigniter | R79 | 60.677 | 67.6739 | 14848 |
| codeigniter | PHP 8.4.27 con intl | 36.7997 | 43.6837 | 32240 |

Frente a R79, la mediana de la petición sube 6,5 % en Flight, 6,6 % en Slim y 15,2 % en CodeIgniter. Frente a PHP, Laravel necesita 4,73 veces el tiempo y Symfony 2,69 veces. Flight es la única aplicación con menor tiempo mediano que PHP. CodeIgniter merece la primera revisión entre las aplicaciones heredadas. Los tiempos de estas peticiones no se deben inferir de los microbenchmarks.

[Protocolo de medición](PROTOCOLO.md)
