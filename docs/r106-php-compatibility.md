# R106 · Compatibility checkpoints / Avances de compatibilidad

Base R105 `1df7a98` · R106 `16b5ded`

## English

**3,506 of 4,920 PHPT pass (71.26%).** R106 adds 60 cases so far. All 3,446 R105 passes were retained by identity and array mode. The 80% goal requires 3,936 passes. 430 remain.

Hooks run when iteration or get_object_vars reads a property. The iteration cursor also preserves property references. Inherited hooks check type variance and parent hook calls bind named arguments. Indirect variable access resolves computed names in the active frame. Computed class constant names follow class and expression evaluation order. Object-backed ArrayIterator preserves live typed property references. Compound generator expressions resume in order and preserve method scope. Ineffective global imports report their compile-time warning. Static properties check initialization, typed writes and aliases. Array walking updates live object fields, and generator traces retain the foreach call site. R106 still passes all 72 framework observations. The Release Rust suite passed 2781 tests.

## Español

**3506 de 4920 PHPT aprobados (71.26 %).** R106 suma 60 casos y conserva los 3446 de R105 por identidad y modo de arrays. Faltan 430 para los 3936 del 80 %.

Los hooks se ejecutan al leer propiedades con foreach y get_object_vars. El cursor conserva las referencias a propiedades. Los hooks heredados comprueban la varianza de tipos y las llamadas al padre enlazan argumentos nombrados. El acceso indirecto resuelve los nombres calculados en el ámbito activo. Las constantes de clase con nombre calculado respetan el orden de evaluación. ArrayIterator conserva las referencias vivas de propiedades tipadas al recorrer objetos. Las expresiones compuestas de generadores conservan el orden al reanudarse y el ámbito del método. Las importaciones globales redundantes emiten su aviso durante la compilación. Las propiedades estáticas comprueban su inicialización, sus asignaciones tipadas y sus referencias. array_walk modifica campos vivos de objetos y las trazas de generadores conservan la ubicación del foreach. Pasaron las 72 comprobaciones de frameworks y 2781 pruebas en Rust Release.

## Execution time / Tiempo de ejecución

The table reports median elapsed milliseconds for fresh CLI processes. Each load uses 48 samples per engine, checks output and applies a 5% A/A threshold on R105. Positive deltas indicate longer times.

La tabla muestra la mediana en milisegundos por proceso nuevo. Cada carga usa 48 muestras por motor, verifica la salida y aplica un umbral A/A del 5 % sobre R105. Las diferencias positivas indican mayor tiempo.

| CLI load / Carga | R105 | R106 | PHP 8.4.27 | R106 vs R105 | R106 vs PHP |
|---|---:|---:|---:|---:|---:|
| `control` | 2.947 | 2.868 | 7.659 | -2.65% | -62.55% |
| `suma` | 6.281 | 6.592 | 7.961 | +4.94% | -17.20% |
| `funcion` | 5.328 | 5.298 | 8.970 | -0.57% | -40.94% |
| `propiedad` | 5.556 | 5.842 | 8.111 | +5.15% | -27.97% |
| `array` | 7.336 | 7.275 | 8.056 | -0.83% | -9.69% |
| `anidada` | — | — | — | Inconclusive / Inconclusa | — |
| `compuesta` | 6.668 | 6.673 | 7.321 | +0.07% | -8.86% |
| `referencia` | 3.569 | 3.586 | 5.756 | +0.49% | -37.70% |
| `expresion_unidad` | 2.822 | 2.811 | 5.493 | -0.39% | -48.82% |
| `metodo_unidad` | 4.898 | 4.971 | 5.495 | +1.50% | -9.52% |
| `polimorfico` | 8.594 | 8.803 | 5.920 | +2.43% | +48.70% |
| `clases` | 6.240 | 6.345 | 5.532 | +1.69% | +14.69% |
| `alternancia` | 8.838 | 8.871 | 6.267 | +0.37% | +41.56% |
| `inclusiones` | 10.353 | 10.441 | 11.236 | +0.85% | -7.08% |
| `closure_directa` | 10.009 | 10.115 | 6.155 | +1.05% | +64.34% |
| `packed_unidad` | 5.292 | 5.186 | 5.720 | +1.12% | -7.87% |
| `mixed_unidad` | 5.458 | 5.581 | 5.621 | +1.58% | -0.71% |

### 95th percentile / Percentil 95

| CLI load / Carga | R105 (ms) | R106 (ms) | PHP 8.4.27 (ms) |
|---|---:|---:|---:|
| `control` | 3.797 | 3.548 | 11.536 |
| `suma` | 7.626 | 7.960 | 11.849 |
| `funcion` | 6.459 | 6.805 | 13.700 |
| `propiedad` | 6.612 | 7.856 | 11.121 |
| `array` | 8.939 | 9.559 | 11.901 |
| `anidada` | — | — | — |
| `compuesta` | 7.587 | 7.795 | 8.485 |
| `referencia` | 4.208 | 4.290 | 6.402 |
| `expresion_unidad` | 3.543 | 3.476 | 6.348 |
| `metodo_unidad` | 5.763 | 5.564 | 6.296 |
| `polimorfico` | 9.357 | 9.545 | 6.909 |
| `clases` | 6.758 | 7.141 | 6.213 |
| `alternancia` | 11.351 | 11.456 | 8.068 |
| `inclusiones` | 11.415 | 11.659 | 13.321 |
| `closure_directa` | 11.389 | 11.795 | 8.795 |
| `packed_unidad` | 6.124 | 6.080 | 6.615 |
| `mixed_unidad` | 6.418 | 6.469 | 6.571 |

In the lab, the benchmark evidence includes raw samples, A/A controls and peak RSS.

La evidencia del laboratorio conserva muestras, controles A/A y picos de RSS.

Release CLI SHA-256 / SHA-256 de la CLI Release `f1b03bc1847bfee67b04e9c76466407a79d29c17032969afa4f0882ae1144c0a`.
