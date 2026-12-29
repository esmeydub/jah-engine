# R106 · Compatibility checkpoints / Avances de compatibilidad

Base R105 `1df7a98` · R106 `bbbdb6b`

## English

**3,526 of 4,920 PHPT pass (71.67%).** R106 adds 80 cases so far. All 3,446 R105 passes were retained by identity and array mode. The 80% goal requires 3,936 passes. 410 remain.

Hooks run when iteration or get_object_vars reads a property. The iteration cursor also preserves property references. Inherited hooks check type variance and parent hook calls bind named arguments. Indirect variable access resolves computed names in the active frame. Computed class constant names follow class and expression evaluation order. Object-backed ArrayIterator preserves live typed property references. Compound generator expressions resume in order and preserve method scope. Ineffective global imports report their compile-time warning. Static properties check initialization, typed writes and aliases. Array walking updates live object fields, and generator traces retain the foreach call site. Coalescing assignment evaluates member names and offset expressions once. R106 still passes all 72 framework observations. The Release Rust suite passed 2781 tests.

## Español

**3526 de 4920 PHPT aprobados (71.67 %).** R106 suma 80 casos y conserva los 3446 de R105 por identidad y modo de arrays. Faltan 410 para los 3936 del 80 %.

Los hooks se ejecutan al leer propiedades con foreach y get_object_vars. El cursor conserva las referencias a propiedades. Los hooks heredados comprueban la varianza de tipos y las llamadas al padre enlazan argumentos nombrados. El acceso indirecto resuelve los nombres calculados en el ámbito activo. Las constantes de clase con nombre calculado respetan el orden de evaluación. ArrayIterator conserva las referencias vivas de propiedades tipadas al recorrer objetos. Las expresiones compuestas de generadores conservan el orden al reanudarse y el ámbito del método. Las importaciones globales redundantes emiten su aviso durante la compilación. Las propiedades estáticas comprueban su inicialización, sus asignaciones tipadas y sus referencias. array_walk modifica campos vivos de objetos y las trazas de generadores conservan la ubicación del foreach. La asignación con ??= evalúa una sola vez los nombres de miembros y los índices. Pasaron las 72 comprobaciones de frameworks y 2781 pruebas en Rust Release.

## Execution time / Tiempo de ejecución

The table reports median elapsed milliseconds for fresh CLI processes. Each load uses 48 samples per engine, checks output and applies a 5% A/A threshold on R105. Positive deltas indicate longer times.

La tabla muestra la mediana en milisegundos por proceso nuevo. Cada carga usa 48 muestras por motor, verifica la salida y aplica un umbral A/A del 5 % sobre R105. Las diferencias positivas indican mayor tiempo.

| CLI load / Carga | R105 | R106 | PHP 8.4.27 | R106 vs R105 | R106 vs PHP |
|---|---:|---:|---:|---:|---:|
| `control` | 2.253 | 2.137 | 5.656 | -5.15% | -62.21% |
| `suma` | 6.731 | 6.912 | 9.656 | +2.68% | -28.42% |
| `funcion` | 5.056 | 5.291 | 8.604 | +4.65% | -38.50% |
| `propiedad` | 5.888 | 5.694 | 7.996 | -3.29% | -28.79% |
| `array` | 6.950 | 7.118 | 8.498 | +2.42% | -16.24% |
| `anidada` | — | — | — | Inconclusive / Inconclusa | — |
| `compuesta` | 6.975 | 6.900 | 10.818 | -1.08% | -36.22% |
| `referencia` | 4.742 | 4.568 | 9.447 | -3.67% | -51.65% |
| `expresion_unidad` | 3.707 | 3.713 | 8.115 | +0.17% | -54.24% |
| `metodo_unidad` | 6.169 | 6.287 | 10.108 | +1.92% | -37.80% |
| `polimorfico` | 9.748 | 9.702 | 8.348 | -0.48% | +16.21% |
| `clases` | 8.314 | 8.391 | 9.365 | +0.93% | -10.39% |
| `alternancia` | 10.394 | 10.700 | 8.270 | +2.94% | +29.39% |
| `inclusiones` | 10.681 | 10.838 | 11.315 | +1.47% | -4.22% |
| `closure_directa` | 12.178 | 11.995 | 8.597 | -1.50% | +39.52% |
| `packed_unidad` | 6.412 | 6.425 | 8.971 | -1.00% | -24.63% |
| `mixed_unidad` | 7.288 | 7.260 | 8.224 | +0.60% | -11.73% |

### 95th percentile / Percentil 95

| CLI load / Carga | R105 (ms) | R106 (ms) | PHP 8.4.27 (ms) |
|---|---:|---:|---:|
| `control` | 3.150 | 3.106 | 6.510 |
| `suma` | 8.834 | 9.855 | 13.232 |
| `funcion` | 7.124 | 8.122 | 12.757 |
| `propiedad` | 7.159 | 7.531 | 9.945 |
| `array` | 9.594 | 9.290 | 12.317 |
| `anidada` | — | — | — |
| `compuesta` | 9.268 | 9.594 | 13.958 |
| `referencia` | 6.342 | 7.296 | 14.905 |
| `expresion_unidad` | 6.164 | 5.815 | 12.797 |
| `metodo_unidad` | 8.487 | 9.550 | 14.179 |
| `polimorfico` | 12.402 | 11.815 | 13.166 |
| `clases` | 11.364 | 11.018 | 14.393 |
| `alternancia` | 12.930 | 13.376 | 12.925 |
| `inclusiones` | 13.283 | 13.367 | 14.411 |
| `closure_directa` | 13.918 | 15.106 | 13.190 |
| `packed_unidad` | 8.154 | 8.320 | 12.752 |
| `mixed_unidad` | 9.959 | 9.771 | 12.165 |

In the lab, the benchmark evidence includes raw samples, A/A controls and peak RSS.

La evidencia del laboratorio conserva muestras, controles A/A y picos de RSS.

Release CLI SHA-256 / SHA-256 de la CLI Release `b4fcff005cd71913b08b430a28836c4c245e8802f8c683d666bdbfab25c31ed2`.
