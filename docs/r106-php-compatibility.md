# R106 · Compatibility checkpoints / Avances de compatibilidad

Base R105 `1df7a98` · R106 `c47ab56`

## English

**3,543 of 4,920 PHPT pass (72.01%).** R106 adds 97 cases so far. All 3,446 R105 passes were retained by identity and array mode. The 80% goal requires 3,936 passes. 393 remain.

Hooks run when iteration or get_object_vars reads a property. The iteration cursor also preserves property references. Inherited hooks check type variance and parent hook calls bind named arguments. Indirect variable access resolves computed names in the active frame. Computed class constant names follow class and expression evaluation order. Object-backed ArrayIterator preserves live typed property references. Compound generator expressions resume in order and preserve method scope. Ineffective global imports report their compile-time warning. Static properties check initialization, typed writes and aliases. Array walking updates live object fields, and generator traces retain the foreach call site. Coalescing assignment evaluates member names and offset expressions once. R106 still passes all 72 framework observations. The Release Rust suite passed 2781 tests.

## Español

**3543 de 4920 PHPT aprobados (72.01 %).** R106 suma 97 casos y conserva los 3446 de R105 por identidad y modo de arrays. Faltan 393 para los 3936 del 80 %.

Los hooks se ejecutan al leer propiedades con foreach y get_object_vars. El cursor conserva las referencias a propiedades. Los hooks heredados comprueban la varianza de tipos y las llamadas al padre enlazan argumentos nombrados. El acceso indirecto resuelve los nombres calculados en el ámbito activo. Las constantes de clase con nombre calculado respetan el orden de evaluación. ArrayIterator conserva las referencias vivas de propiedades tipadas al recorrer objetos. Las expresiones compuestas de generadores conservan el orden al reanudarse y el ámbito del método. Las importaciones globales redundantes emiten su aviso durante la compilación. Las propiedades estáticas comprueban su inicialización, sus asignaciones tipadas y sus referencias. array_walk modifica campos vivos de objetos y las trazas de generadores conservan la ubicación del foreach. La asignación con ??= evalúa una sola vez los nombres de miembros y los índices. Pasaron las 72 comprobaciones de frameworks y 2781 pruebas en Rust Release.

## Execution time / Tiempo de ejecución

The table reports median elapsed milliseconds for fresh CLI processes. Each load uses 48 samples per engine, checks output and applies a 5% A/A threshold on R105. Positive deltas indicate longer times.

La tabla muestra la mediana en milisegundos por proceso nuevo. Cada carga usa 48 muestras por motor, verifica la salida y aplica un umbral A/A del 5 % sobre R105. Las diferencias positivas indican mayor tiempo.

| CLI load / Carga | R105 | R106 | PHP 8.4.27 | R106 vs R105 | R106 vs PHP |
|---|---:|---:|---:|---:|---:|
| `control` | 2.022 | 2.090 | 5.827 | +3.36% | -64.13% |
| `suma` | 6.013 | 6.069 | 6.962 | +0.93% | -12.83% |
| `funcion` | 4.720 | 4.400 | 6.555 | -6.79% | -32.88% |
| `propiedad` | 5.612 | 5.739 | 6.634 | +2.25% | -13.50% |
| `array` | 6.404 | 6.649 | 6.138 | +3.82% | +8.32% |
| `anidada` | 3.548 | 3.537 | 6.485 | -0.30% | -45.46% |
| `compuesta` | 6.057 | 6.334 | 7.136 | +4.58% | -11.23% |
| `referencia` | 3.459 | 3.455 | 6.395 | -0.11% | -45.97% |
| `expresion_unidad` | 2.752 | 2.710 | 5.836 | -1.54% | -53.57% |
| `metodo_unidad` | 4.853 | 4.864 | 5.731 | +0.22% | -15.13% |
| `polimorfico` | 8.804 | 8.779 | 6.354 | -0.28% | +38.18% |
| `clases` | 6.530 | 6.706 | 6.034 | +2.69% | +11.14% |
| `alternancia` | 8.756 | 8.755 | 6.549 | -0.01% | +33.68% |
| `inclusiones` | 9.273 | 9.717 | 8.675 | +4.79% | +12.01% |
| `closure_directa` | 10.102 | 10.304 | 6.656 | +2.00% | +54.81% |
| `packed_unidad` | 5.326 | 5.455 | 6.056 | +2.43% | -12.08% |
| `mixed_unidad` | 5.728 | 6.068 | 6.284 | +4.69% | -3.43% |

### 95th percentile / Percentil 95

| CLI load / Carga | R105 (ms) | R106 (ms) | PHP 8.4.27 (ms) |
|---|---:|---:|---:|
| `control` | 3.161 | 2.680 | 8.217 |
| `suma` | 6.831 | 7.078 | 9.328 |
| `funcion` | 5.842 | 6.327 | 8.968 |
| `propiedad` | 6.552 | 6.775 | 9.426 |
| `array` | 7.286 | 7.891 | 7.996 |
| `anidada` | 4.395 | 4.434 | 7.378 |
| `compuesta` | 7.134 | 7.443 | 9.790 |
| `referencia` | 4.596 | 4.476 | 8.019 |
| `expresion_unidad` | 3.825 | 3.847 | 7.894 |
| `metodo_unidad` | 5.969 | 5.996 | 7.542 |
| `polimorfico` | 9.638 | 9.885 | 8.883 |
| `clases` | 7.181 | 7.730 | 8.058 |
| `alternancia` | 9.810 | 9.768 | 8.252 |
| `inclusiones` | 10.709 | 10.721 | 11.789 |
| `closure_directa` | 11.181 | 11.213 | 8.600 |
| `packed_unidad` | 6.381 | 6.443 | 8.421 |
| `mixed_unidad` | 6.947 | 6.949 | 8.189 |

In the lab, the benchmark evidence includes raw samples, A/A controls and peak RSS.

La evidencia del laboratorio conserva muestras, controles A/A y picos de RSS.

Release CLI SHA-256 / SHA-256 de la CLI Release `a4369d5f0ae55998ea450500a5dc7d73a5383b15ed832afd03a238b7db97eb6c`.
