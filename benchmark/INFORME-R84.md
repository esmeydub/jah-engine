# R84 · Benchmark results / Resultados de rendimiento

[English](#english) · [Español](#español) · [Protocol / Protocolo](PROTOCOLO-R84.md) · [README](../README.md)

## English

### Application requests

Each value is the median of 24 CLI runs of GET `/ping`. The process includes startup and compilation. Negative changes indicate lower time or memory use. The A/A control compares R83 with itself. All five applications returned `200 pong` in both array modes. Symfony used an existing production cache. Only Flight ran faster than PHP in this comparison.

| Application | R83 ms | R84 ms | PHP ms | Time vs. R83 | Time vs. PHP | RSS vs. R83 | Control A/A |
|---|---:|---:|---:|---:|---:|---:|---:|
| Laravel | 88.82 | 82.76 | 43.22 | -6.83 % | +91.48 % | -10.76 % | -0.47 % (stable) |
| Symfony | 26.24 | 23.78 | 17.98 | -9.38 % | +32.27 % | -11.36 % | -0.74 % (stable) |
| CodeIgniter | 30.89 | 29.91 | 24.09 | -3.16 % | +24.18 % | -10.15 % | +0.34 % (stable) |
| Slim | 10.37 | 10.06 | 8.92 | -3.06 % | +12.77 % | -3.52 % | +2.02 % (stable) |
| Flight | 5.94 | 5.51 | 7.52 | -7.20 % | -26.78 % | -3.77 % | +1.92 % (stable) |

| Application | Engine | Median ms | p95 ms | Peak RSS KiB |
|---|---|---:|---:|---:|
| laravel | R84 | 82.7586 | 86.9902 | 24192 |
| laravel | R83 | 88.8243 | 92.7014 | 27108 |
| laravel | PHP 8.4.27 | 43.2195 | 46.9478 | 29564 |
| symfony | R84 | 23.7762 | 24.7265 | 10140 |
| symfony | R83 | 26.237 | 27.5734 | 11440 |
| symfony | PHP 8.4.27 | 17.9753 | 19.2704 | 18824 |
| flight | R84 | 5.5086 | 6.5732 | 5712 |
| flight | R83 | 5.936 | 6.7074 | 5936 |
| flight | PHP 8.4.27 | 7.5231 | 9.0721 | 14432 |
| slim | R84 | 10.0556 | 10.7359 | 6356 |
| slim | R83 | 10.3731 | 11.3281 | 6588 |
| slim | PHP 8.4.27 | 8.9173 | 9.6484 | 14748 |
| codeigniter | R84 | 29.9115 | 31.0378 | 9240 |
| codeigniter | R83 | 30.8881 | 31.7675 | 10284 |
| codeigniter | PHP 8.4.27 with intl | 24.0878 | 25.2528 | 32368 |

### CLI workloads

Median milliseconds per process on Linux with an AMD Ryzen 9 PRO 7940HS. The nine repeated workloads use the median of stable medians and the median of per-series changes. This can differ from dividing the displayed times. Filenames are shared across languages.

| Workload | R83 | R84 | PHP 8.4.27 | vs. R83 | vs. PHP | Status |
|---|---:|---:|---:|---:|---:|---|
| control | 1.893 | 1.906 | 5.056 | +0.72 % | -62.30 % | stable |
| suma | 5.736 | 5.601 | 6.253 | -2.35 % | -10.41 % | stable |
| funcion | 4.078 | 4.033 | 5.999 | -1.10 % | -32.70 % | within threshold |
| propiedad | 6.363 | 6.387 | 6.113 | +0.38 % | +4.49 % | stable |
| array | 5.924 | 5.933 | 5.710 | +0.16 % | +3.91 % | stable |
| anidada | 3.200 | 3.221 | 5.671 | +0.68 % | -43.46 % | within threshold |
| compuesta | 5.845 | 5.820 | 6.289 | -0.42 % | -7.46 % | stable |
| referencia | 3.288 | 3.215 | 5.581 | -2.23 % | -42.31 % | within threshold |
| expresion_unidad | 2.475 | 2.470 | 5.267 | -0.19 % | -52.87 % | within threshold |
| metodo_unidad | 4.282 | 4.378 | 5.547 | +2.04 % | -20.84 % | within threshold |
| polimorfico | 7.524 | 7.841 | 5.860 | +3.74 % | +33.75 % | within threshold |
| clases | 5.454 | 5.635 | 5.659 | +4.19 % | -0.44 % | within threshold |
| alternancia | 7.851 | 7.857 | 5.553 | +0.12 % | +41.34 % | within threshold |
| inclusiones | 9.266 | 8.409 | 7.982 | -9.25 % | +5.34 % | within threshold |

The original workloads cover minimal output, arithmetic, function calls, properties, arrays, nested calls, compound expressions and references. [Unit workloads](unidades) cover 4,000 arithmetic expressions, 2,000 method calls with defaults, two alternating receivers, 9,000 type checks, a change from three rotating receivers to one stable receiver and 400 executions of the same include. Repeated inclusions took 9.25% less time. Type checks took 4.19% longer than R83.

### Predictor in R84

The switch controls the method and type tables together. Both configurations retain the same parser and request-local unit cache. These 24-pair measurements are independent from the three-engine run. Small differences can reflect measurement noise.

| Workload | Off (ms) | On (ms) | Change |
|---|---:|---:|---:|
| laravel | 84.3557 | 83.1549 | -1.42 % |
| symfony | 23.9931 | 23.7013 | -1.22 % |
| codeigniter | 29.0744 | 29.3667 | +1.01 % |
| slim | 9.5055 | 9.6151 | +1.15 % |
| flight | 5.4174 | 5.3123 | -1.94 % |
| metodo_unidad | 4.4591 | 4.2466 | -4.77 % |
| polimorfico | 8.236 | 8.0335 | -2.46 % |
| clases | 6.9328 | 5.5634 | -19.75 % |
| alternancia | 7.994 | 7.9795 | -0.18 % |
| inclusiones | 8.2776 | 8.3409 | +0.77 % |

### All attempts

The times show median (p95) in milliseconds. Unstable attempts are included here for transparency. The last series for `funcion` exceeded the 5% A/A threshold twice. The result for this workload uses the other two stable series.

| Series | Workload | A/A | R83 | R84 | PHP | Stable |
|---|---|---:|---:|---:|---:|---|
| 1.1 | funcion | 0.84 % | 4.107 (5.311) | 4.061 (5.248) | 6.218 (8.024) | yes |
| 2.1 | anidada | 0.29 % | 3.168 (3.983) | 3.177 (3.948) | 5.619 (6.365) | yes |
| 3.1 | referencia | 0.79 % | 3.273 (3.961) | 3.190 (3.918) | 5.581 (6.175) | yes |
| 4.1 | expresion_unidad | 0.17 % | 2.413 (3.295) | 2.405 (3.441) | 5.331 (6.088) | yes |
| 5.1 | metodo_unidad | 0.60 % | 4.282 (5.144) | 4.391 (5.217) | 5.547 (6.392) | yes |
| 6.1 | polimorfico | 0.38 % | 7.459 (8.323) | 7.712 (8.684) | 5.860 (6.593) | yes |
| 7.1 | clases | 3.50 % | 5.650 (6.192) | 5.887 (6.660) | 5.913 (6.738) | yes |
| 8.1 | alternancia | 0.83 % | 7.840 (8.775) | 7.849 (8.859) | 5.553 (6.642) | yes |
| 9.1 | inclusiones | 1.09 % | 9.266 (10.212) | 8.409 (9.411) | 7.982 (9.199) | yes |
| 10.1 | control | 1.66 % | 1.893 (2.633) | 1.906 (2.451) | 5.056 (5.935) | yes |
| 11.1 | suma | 3.14 % | 5.736 (6.833) | 5.601 (6.515) | 6.253 (7.110) | yes |
| 12.1 | compuesta | 0.15 % | 5.845 (6.742) | 5.820 (6.676) | 6.289 (7.512) | yes |
| 13.1 | referencia | 1.26 % | 3.288 (4.170) | 3.215 (4.188) | 5.492 (6.445) | yes |
| 14.1 | funcion | 15.87 % | 4.117 (4.980) | 4.076 (4.981) | 6.187 (7.184) | no |
| 14.2 | funcion | 2.80 % | 4.050 (4.918) | 4.006 (4.984) | 5.781 (7.134) | yes |
| 15.1 | expresion_unidad | 0.71 % | 2.486 (3.397) | 2.484 (3.406) | 5.267 (6.794) | yes |
| 16.1 | metodo_unidad | 1.73 % | 4.386 (5.217) | 4.378 (5.414) | 5.788 (7.951) | yes |
| 17.1 | polimorfico | 2.63 % | 7.524 (8.470) | 7.841 (8.774) | 5.817 (7.056) | yes |
| 18.1 | clases | 0.33 % | 5.454 (6.260) | 5.634 (6.568) | 5.659 (6.714) | yes |
| 19.1 | alternancia | 3.47 % | 7.851 (9.056) | 7.857 (8.765) | 5.520 (6.538) | yes |
| 20.1 | inclusiones | 0.07 % | 9.326 (10.185) | 8.498 (9.332) | 8.191 (9.228) | yes |
| 21.1 | anidada | 1.15 % | 3.244 (4.113) | 3.296 (4.093) | 6.014 (8.189) | yes |
| 22.1 | propiedad | 0.83 % | 6.363 (7.272) | 6.387 (7.712) | 6.113 (7.605) | yes |
| 23.1 | array | 0.48 % | 5.924 (6.837) | 5.933 (6.833) | 5.710 (6.544) | yes |
| 24.1 | anidada | 1.01 % | 3.200 (4.162) | 3.221 (4.185) | 5.671 (6.557) | yes |
| 25.1 | referencia | 2.31 % | 3.447 (4.609) | 3.516 (4.419) | 6.094 (6.938) | yes |
| 26.1 | expresion_unidad | 0.62 % | 2.475 (3.412) | 2.470 (3.376) | 5.242 (6.734) | yes |
| 27.1 | metodo_unidad | 0.13 % | 4.235 (4.911) | 4.321 (5.176) | 5.337 (6.036) | yes |
| 28.1 | polimorfico | 1.13 % | 7.566 (8.304) | 7.849 (8.558) | 5.868 (6.768) | yes |
| 29.1 | clases | 0.06 % | 5.235 (6.121) | 5.635 (6.459) | 5.426 (6.165) | yes |
| 30.1 | alternancia | 0.04 % | 8.041 (9.375) | 8.251 (9.095) | 6.071 (6.885) | yes |
| 31.1 | inclusiones | 1.01 % | 9.245 (10.100) | 8.387 (9.235) | 7.876 (8.803) | yes |
| 32.1 | funcion | 6.14 % | 4.149 (5.063) | 4.068 (4.923) | 5.988 (7.002) | no |
| 32.2 | funcion | 5.62 % | 4.044 (4.906) | 4.005 (4.937) | 5.886 (6.647) | no |

### Median peak RSS in KiB

Three independent runs per workload and engine, measured with zsh `%M`. The CLI run recorded 7,446 timed processes including warm-ups and 126 separate memory observations.

| Workload | R83 | R84 | PHP 8.4.27 |
|---|---:|---:|---:|
| control | 4676 | 5096 | 14248 |
| suma | 4676 | 5152 | 14164 |
| funcion | 4600 | 4984 | 14368 |
| propiedad | 5508 | 5708 | 14376 |
| array | 5672 | 5564 | 14380 |
| anidada | 4908 | 5140 | 14176 |
| compuesta | 5164 | 5012 | 14248 |
| referencia | 4988 | 5012 | 14256 |
| expresion_unidad | 5748 | 5812 | 14432 |
| metodo_unidad | 5460 | 5476 | 14380 |
| polimorfico | 4772 | 4792 | 14428 |
| clases | 4776 | 4796 | 14420 |
| alternancia | 4692 | 4736 | 14276 |
| inclusiones | 4420 | 4424 | 14492 |

---

## Español

### Peticiones de aplicación

Cada valor es la mediana de 24 ejecuciones de GET `/ping` desde la CLI. El proceso incluye arranque y compilación. Los cambios negativos indican menos tiempo o memoria. El control A/A compara R83 consigo misma. Las cinco aplicaciones devolvieron `200 pong` en ambos modos de arrays. Symfony usó una caché de producción existente. Solo Flight fue más rápido que PHP en esta comparación.

| Aplicación | R83 ms | R84 ms | PHP ms | Tiempo vs. R83 | Tiempo vs. PHP | RSS vs. R83 | Control A/A |
|---|---:|---:|---:|---:|---:|---:|---:|
| Laravel | 88.82 | 82.76 | 43.22 | -6.83 % | +91.48 % | -10.76 % | -0.47 % (estable) |
| Symfony | 26.24 | 23.78 | 17.98 | -9.38 % | +32.27 % | -11.36 % | -0.74 % (estable) |
| CodeIgniter | 30.89 | 29.91 | 24.09 | -3.16 % | +24.18 % | -10.15 % | +0.34 % (estable) |
| Slim | 10.37 | 10.06 | 8.92 | -3.06 % | +12.77 % | -3.52 % | +2.02 % (estable) |
| Flight | 5.94 | 5.51 | 7.52 | -7.20 % | -26.78 % | -3.77 % | +1.92 % (estable) |

| Aplicación | Motor | Mediana ms | p95 ms | Pico RSS KiB |
|---|---|---:|---:|---:|
| laravel | R84 | 82.7586 | 86.9902 | 24192 |
| laravel | R83 | 88.8243 | 92.7014 | 27108 |
| laravel | PHP 8.4.27 | 43.2195 | 46.9478 | 29564 |
| symfony | R84 | 23.7762 | 24.7265 | 10140 |
| symfony | R83 | 26.237 | 27.5734 | 11440 |
| symfony | PHP 8.4.27 | 17.9753 | 19.2704 | 18824 |
| flight | R84 | 5.5086 | 6.5732 | 5712 |
| flight | R83 | 5.936 | 6.7074 | 5936 |
| flight | PHP 8.4.27 | 7.5231 | 9.0721 | 14432 |
| slim | R84 | 10.0556 | 10.7359 | 6356 |
| slim | R83 | 10.3731 | 11.3281 | 6588 |
| slim | PHP 8.4.27 | 8.9173 | 9.6484 | 14748 |
| codeigniter | R84 | 29.9115 | 31.0378 | 9240 |
| codeigniter | R83 | 30.8881 | 31.7675 | 10284 |
| codeigniter | PHP 8.4.27 con intl | 24.0878 | 25.2528 | 32368 |

### Cargas de CLI

Medianas por proceso en milisegundos en Linux con un AMD Ryzen 9 PRO 7940HS. Las nueve cargas repetidas usan la mediana de las medianas estables y la mediana de los cambios por serie. El resultado puede diferir de dividir los tiempos mostrados. Los nombres de archivo se conservan en ambos idiomas.

| Carga | R83 | R84 | PHP 8.4.27 | vs. R83 | vs. PHP | Estado |
|---|---:|---:|---:|---:|---:|---|
| control | 1.893 | 1.906 | 5.056 | +0.72 % | -62.30 % | estable |
| suma | 5.736 | 5.601 | 6.253 | -2.35 % | -10.41 % | estable |
| funcion | 4.078 | 4.033 | 5.999 | -1.10 % | -32.70 % | cumple |
| propiedad | 6.363 | 6.387 | 6.113 | +0.38 % | +4.49 % | estable |
| array | 5.924 | 5.933 | 5.710 | +0.16 % | +3.91 % | estable |
| anidada | 3.200 | 3.221 | 5.671 | +0.68 % | -43.46 % | cumple |
| compuesta | 5.845 | 5.820 | 6.289 | -0.42 % | -7.46 % | estable |
| referencia | 3.288 | 3.215 | 5.581 | -2.23 % | -42.31 % | cumple |
| expresion_unidad | 2.475 | 2.470 | 5.267 | -0.19 % | -52.87 % | cumple |
| metodo_unidad | 4.282 | 4.378 | 5.547 | +2.04 % | -20.84 % | cumple |
| polimorfico | 7.524 | 7.841 | 5.860 | +3.74 % | +33.75 % | cumple |
| clases | 5.454 | 5.635 | 5.659 | +4.19 % | -0.44 % | cumple |
| alternancia | 7.851 | 7.857 | 5.553 | +0.12 % | +41.34 % | cumple |
| inclusiones | 9.266 | 8.409 | 7.982 | -9.25 % | +5.34 % | cumple |

Las cargas originales cubren salida mínima, aritmética, llamadas a funciones, propiedades, arrays, llamadas anidadas, expresiones compuestas y referencias. Las [cargas de unidades](unidades) cubren 4.000 expresiones aritméticas, 2.000 llamadas a métodos con valores predeterminados, dos receptores alternados, 9.000 consultas de tipos, el cambio de tres receptores rotatorios a uno estable y 400 ejecuciones de la misma inclusión. Las inclusiones repetidas tardaron un 9,25 % menos. Las consultas de tipo tardaron un 4,19 % más que en R83.

### Predictor en R84

El interruptor controla conjuntamente las tablas de métodos y tipos. Las dos configuraciones conservan el mismo analizador y la caché de unidades de cada petición. Estas mediciones de 24 pares son independientes de la comparación entre tres motores. Las diferencias pequeñas pueden deberse a la variación de las mediciones.

| Carga | Apagado (ms) | Activo (ms) | Cambio |
|---|---:|---:|---:|
| laravel | 84.3557 | 83.1549 | -1.42 % |
| symfony | 23.9931 | 23.7013 | -1.22 % |
| codeigniter | 29.0744 | 29.3667 | +1.01 % |
| slim | 9.5055 | 9.6151 | +1.15 % |
| flight | 5.4174 | 5.3123 | -1.94 % |
| metodo_unidad | 4.4591 | 4.2466 | -4.77 % |
| polimorfico | 8.236 | 8.0335 | -2.46 % |
| clases | 6.9328 | 5.5634 | -19.75 % |
| alternancia | 7.994 | 7.9795 | -0.18 % |
| inclusiones | 8.2776 | 8.3409 | +0.77 % |

### Todos los intentos

Los tiempos muestran mediana (p95) en milisegundos. Se incluyen los intentos inestables por transparencia. La última serie de `funcion` superó dos veces el umbral A/A del 5 %. El resultado de esta carga usa las otras dos series estables.

| Serie | Carga | A/A | R83 | R84 | PHP | Estable |
|---|---|---:|---:|---:|---:|---|
| 1.1 | funcion | 0.84 % | 4.107 (5.311) | 4.061 (5.248) | 6.218 (8.024) | sí |
| 2.1 | anidada | 0.29 % | 3.168 (3.983) | 3.177 (3.948) | 5.619 (6.365) | sí |
| 3.1 | referencia | 0.79 % | 3.273 (3.961) | 3.190 (3.918) | 5.581 (6.175) | sí |
| 4.1 | expresion_unidad | 0.17 % | 2.413 (3.295) | 2.405 (3.441) | 5.331 (6.088) | sí |
| 5.1 | metodo_unidad | 0.60 % | 4.282 (5.144) | 4.391 (5.217) | 5.547 (6.392) | sí |
| 6.1 | polimorfico | 0.38 % | 7.459 (8.323) | 7.712 (8.684) | 5.860 (6.593) | sí |
| 7.1 | clases | 3.50 % | 5.650 (6.192) | 5.887 (6.660) | 5.913 (6.738) | sí |
| 8.1 | alternancia | 0.83 % | 7.840 (8.775) | 7.849 (8.859) | 5.553 (6.642) | sí |
| 9.1 | inclusiones | 1.09 % | 9.266 (10.212) | 8.409 (9.411) | 7.982 (9.199) | sí |
| 10.1 | control | 1.66 % | 1.893 (2.633) | 1.906 (2.451) | 5.056 (5.935) | sí |
| 11.1 | suma | 3.14 % | 5.736 (6.833) | 5.601 (6.515) | 6.253 (7.110) | sí |
| 12.1 | compuesta | 0.15 % | 5.845 (6.742) | 5.820 (6.676) | 6.289 (7.512) | sí |
| 13.1 | referencia | 1.26 % | 3.288 (4.170) | 3.215 (4.188) | 5.492 (6.445) | sí |
| 14.1 | funcion | 15.87 % | 4.117 (4.980) | 4.076 (4.981) | 6.187 (7.184) | no |
| 14.2 | funcion | 2.80 % | 4.050 (4.918) | 4.006 (4.984) | 5.781 (7.134) | sí |
| 15.1 | expresion_unidad | 0.71 % | 2.486 (3.397) | 2.484 (3.406) | 5.267 (6.794) | sí |
| 16.1 | metodo_unidad | 1.73 % | 4.386 (5.217) | 4.378 (5.414) | 5.788 (7.951) | sí |
| 17.1 | polimorfico | 2.63 % | 7.524 (8.470) | 7.841 (8.774) | 5.817 (7.056) | sí |
| 18.1 | clases | 0.33 % | 5.454 (6.260) | 5.634 (6.568) | 5.659 (6.714) | sí |
| 19.1 | alternancia | 3.47 % | 7.851 (9.056) | 7.857 (8.765) | 5.520 (6.538) | sí |
| 20.1 | inclusiones | 0.07 % | 9.326 (10.185) | 8.498 (9.332) | 8.191 (9.228) | sí |
| 21.1 | anidada | 1.15 % | 3.244 (4.113) | 3.296 (4.093) | 6.014 (8.189) | sí |
| 22.1 | propiedad | 0.83 % | 6.363 (7.272) | 6.387 (7.712) | 6.113 (7.605) | sí |
| 23.1 | array | 0.48 % | 5.924 (6.837) | 5.933 (6.833) | 5.710 (6.544) | sí |
| 24.1 | anidada | 1.01 % | 3.200 (4.162) | 3.221 (4.185) | 5.671 (6.557) | sí |
| 25.1 | referencia | 2.31 % | 3.447 (4.609) | 3.516 (4.419) | 6.094 (6.938) | sí |
| 26.1 | expresion_unidad | 0.62 % | 2.475 (3.412) | 2.470 (3.376) | 5.242 (6.734) | sí |
| 27.1 | metodo_unidad | 0.13 % | 4.235 (4.911) | 4.321 (5.176) | 5.337 (6.036) | sí |
| 28.1 | polimorfico | 1.13 % | 7.566 (8.304) | 7.849 (8.558) | 5.868 (6.768) | sí |
| 29.1 | clases | 0.06 % | 5.235 (6.121) | 5.635 (6.459) | 5.426 (6.165) | sí |
| 30.1 | alternancia | 0.04 % | 8.041 (9.375) | 8.251 (9.095) | 6.071 (6.885) | sí |
| 31.1 | inclusiones | 1.01 % | 9.245 (10.100) | 8.387 (9.235) | 7.876 (8.803) | sí |
| 32.1 | funcion | 6.14 % | 4.149 (5.063) | 4.068 (4.923) | 5.988 (7.002) | no |
| 32.2 | funcion | 5.62 % | 4.044 (4.906) | 4.005 (4.937) | 5.886 (6.647) | no |

### Mediana del pico RSS en KiB

Tres ejecuciones independientes por carga y motor, medidas con `%M` de zsh. La comparación de CLI registró 7.446 procesos cronometrados, incluidos los calentamientos, y 126 observaciones separadas de memoria.

| Carga | R83 | R84 | PHP 8.4.27 |
|---|---:|---:|---:|
| control | 4676 | 5096 | 14248 |
| suma | 4676 | 5152 | 14164 |
| funcion | 4600 | 4984 | 14368 |
| propiedad | 5508 | 5708 | 14376 |
| array | 5672 | 5564 | 14380 |
| anidada | 4908 | 5140 | 14176 |
| compuesta | 5164 | 5012 | 14248 |
| referencia | 4988 | 5012 | 14256 |
| expresion_unidad | 5748 | 5812 | 14432 |
| metodo_unidad | 5460 | 5476 | 14380 |
| polimorfico | 4772 | 4792 | 14428 |
| clases | 4776 | 4796 | 14420 |
| alternancia | 4692 | 4736 | 14276 |
| inclusiones | 4420 | 4424 | 14492 |
