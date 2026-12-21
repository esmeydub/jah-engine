# R87 · Benchmark results / Resultados de rendimiento

[English](#english) · [Español](#español) · [Protocol / Protocolo](PROTOCOLO.md) · [README](../README.md)

## English

Median milliseconds over 24 rounds. Each fresh process ran GET /ping and returned `200 pong`. CodeIgniter used PHP with intl. The warm Symfony control was inconclusive.

### Fresh process

| Application | R86 ms | R87 ms | PHP ms | Time vs. R86 | Time vs. PHP | RSS vs. R86 | A/A control |
|---|---:|---:|---:|---:|---:|---:|---:|
| Laravel | 89.12 | 88.44 | 47.15 | -0.77 % | +87.56 % | +0.10 % | -0.46 % (stable) |
| Symfony | 26.45 | 25.72 | 19.16 | -2.75 % | +34.23 % | -0.84 % | +0.96 % (stable) |
| CodeIgniter | 31.19 | 30.99 | 26.87 | -0.64 % | +15.34 % | +1.93 % | -0.73 % (stable) |
| Slim | 10.32 | 10.23 | 9.76 | -0.86 % | +4.82 % | +2.84 % | +2.88 % (stable) |
| Flight | 5.77 | 5.97 | 8.04 | +3.50 % | -25.79 % | +4.48 % | -0.39 % (stable) |

### Warm worker

| Application | R86 ms | R87 ms | Change | p95 R86 ms | p95 R87 ms | Faster pairs | A/A |
|---|---:|---:|---:|---:|---:|---:|---|
| Laravel | 70.369 | 71.882 | +2.15 % | 79.610 | 80.214 | 11/24 | +0.70 % (stable) |
| Symfony | 16.756 | 16.471 | -1.70 % | 20.367 | 21.129 | 11/24 | +6.53 % (inconclusive) |
| CodeIgniter | 22.833 | 22.519 | -1.37 % | 25.070 | 27.933 | 15/24 | -0.48 % (stable) |
| Slim | 6.022 | 6.081 | +0.98 % | 8.613 | 6.778 | 14/24 | -0.84 % (stable) |
| Flight | 2.847 | 2.818 | -1.02 % | 3.349 | 3.649 | 11/24 | -2.69 % (stable) |

### CLI

| Workload | R86 | R87 | PHP 8.4.27 | vs. R86 | vs. PHP | Status |
|---|---:|---:|---:|---:|---:|---|
| control | 2.057 | 1.975 | 5.520 | -3.96 % | -64.21 % | stable |
| suma | 5.969 | 5.810 | 6.520 | -2.67 % | -10.89 % | stable |
| funcion | 4.254 | 4.249 | 6.136 | -0.48 % | -31.37 % | pass |
| propiedad | 6.704 | 6.994 | 6.397 | +4.32 % | +9.32 % | stable |
| array | 6.196 | 6.377 | 6.270 | +2.92 % | +1.70 % | stable |
| anidada | 3.405 | 3.360 | 6.062 | -1.32 % | -43.54 % | pass |
| compuesta | 5.980 | 6.041 | 6.810 | +1.02 % | -11.29 % | stable |
| referencia | 3.381 | 3.404 | 5.959 | +0.17 % | -42.82 % | pass |
| expresion_unidad | 2.559 | 2.610 | 5.523 | +1.99 % | -52.37 % | pass |
| metodo_unidad | 4.476 | 4.495 | 5.820 | -1.12 % | -22.78 % | pass |
| polimorfico | 7.875 | 7.904 | 6.126 | +0.03 % | +29.23 % | pass |
| clases | 5.774 | 5.763 | 5.815 | -1.53 % | -0.89 % | pass |
| alternancia | 8.053 | 7.994 | 6.108 | -0.73 % | +31.24 % | pass |
| inclusiones | 8.669 | 8.690 | 8.376 | -0.29 % | +3.45 % | pass |

[R84 archive](INFORME-R84.md)

## Español

Medianas en milisegundos. Cada proceso nuevo ejecutó GET /ping y devolvió `200 pong`. Se midieron 24 rondas. CodeIgniter usó PHP con intl. En caliente, el control de Symfony fue inconcluso.

### Proceso nuevo

| Aplicación | R86 ms | R87 ms | PHP ms | Tiempo vs. R86 | Tiempo vs. PHP | RSS vs. R86 | Control A/A |
|---|---:|---:|---:|---:|---:|---:|---:|
| Laravel | 89,12 | 88,44 | 47,15 | -0,77 % | +87,56 % | +0,10 % | -0,46 % (estable) |
| Symfony | 26,45 | 25,72 | 19,16 | -2,75 % | +34,23 % | -0,84 % | +0,96 % (estable) |
| CodeIgniter | 31,19 | 30,99 | 26,87 | -0,64 % | +15,34 % | +1,93 % | -0,73 % (estable) |
| Slim | 10,32 | 10,23 | 9,76 | -0,86 % | +4,82 % | +2,84 % | +2,88 % (estable) |
| Flight | 5,77 | 5,97 | 8,04 | +3,50 % | -25,79 % | +4,48 % | -0,39 % (estable) |

### Con caché

| Aplicación | R86 ms | R87 ms | Cambio | p95 R86 ms | p95 R87 ms | Pares con mejora | A/A |
|---|---:|---:|---:|---:|---:|---:|---|
| Laravel | 70,369 | 71,882 | +2,15 % | 79,610 | 80,214 | 11/24 | +0,70 % (estable) |
| Symfony | 16,756 | 16,471 | -1,70 % | 20,367 | 21,129 | 11/24 | +6,53 % (inconcluso) |
| CodeIgniter | 22,833 | 22,519 | -1,37 % | 25,070 | 27,933 | 15/24 | -0,48 % (estable) |
| Slim | 6,022 | 6,081 | +0,98 % | 8,613 | 6,778 | 14/24 | -0,84 % (estable) |
| Flight | 2,847 | 2,818 | -1,02 % | 3,349 | 3,649 | 11/24 | -2,69 % (estable) |

### CLI

| Carga | R86 | R87 | PHP 8,4,27 | vs. R86 | vs. PHP | Estado |
|---|---:|---:|---:|---:|---:|---|
| control | 2,057 | 1,975 | 5,520 | -3,96 % | -64,21 % | estable |
| suma | 5,969 | 5,810 | 6,520 | -2,67 % | -10,89 % | estable |
| funcion | 4,254 | 4,249 | 6,136 | -0,48 % | -31,37 % | cumple |
| propiedad | 6,704 | 6,994 | 6,397 | +4,32 % | +9,32 % | estable |
| array | 6,196 | 6,377 | 6,270 | +2,92 % | +1,70 % | estable |
| anidada | 3,405 | 3,360 | 6,062 | -1,32 % | -43,54 % | cumple |
| compuesta | 5,980 | 6,041 | 6,810 | +1,02 % | -11,29 % | estable |
| referencia | 3,381 | 3,404 | 5,959 | +0,17 % | -42,82 % | cumple |
| expresion_unidad | 2,559 | 2,610 | 5,523 | +1,99 % | -52,37 % | cumple |
| metodo_unidad | 4,476 | 4,495 | 5,820 | -1,12 % | -22,78 % | cumple |
| polimorfico | 7,875 | 7,904 | 6,126 | +0,03 % | +29,23 % | cumple |
| clases | 5,774 | 5,763 | 5,815 | -1,53 % | -0,89 % | cumple |
| alternancia | 8,053 | 7,994 | 6,108 | -0,73 % | +31,24 % | cumple |
| inclusiones | 8,669 | 8,690 | 8,376 | -0,29 % | +3,45 % | cumple |

[Histórico R84](INFORME-R84.md)
