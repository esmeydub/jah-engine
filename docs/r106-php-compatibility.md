# R106 · Compatibility checkpoints / Avances de compatibilidad

Base R105 `1df7a98` · R106 `86bb014`

## English

**3,451 of 4,920 PHPT pass (70.14%).** R106 adds 5 cases so far. All 3,446 R105 passes were retained by identity and array mode. The 80% goal requires 3,936 passes. 485 remain.

Hooks run when iteration or get_object_vars reads a property. The iteration cursor also preserves property references. R106 still passes all 72 framework observations. The Release Rust suite passed 2781 tests.

## Español

**3451 de 4920 PHPT aprobados (70.14 %).** R106 suma 5 casos y conserva los 3446 de R105 por identidad y modo de arrays. Faltan 485 para los 3936 del 80 %.

Los hooks se ejecutan al leer propiedades con foreach y get_object_vars. El cursor conserva las referencias a propiedades. Pasaron las 72 comprobaciones de frameworks y 2781 pruebas en Rust Release.

## Execution time / Tiempo de ejecución

The table reports median elapsed milliseconds for fresh CLI processes. Each load uses 48 samples per engine, checks output and applies a 5% A/A threshold on R105. Positive deltas indicate longer times.

La tabla muestra la mediana en milisegundos por proceso nuevo. Cada carga usa 48 muestras por motor, verifica la salida y aplica un umbral A/A del 5 % sobre R105. Las diferencias positivas indican mayor tiempo.

| CLI load / Carga | R105 | R106 | PHP 8.4.27 | R106 vs R105 | R106 vs PHP |
|---|---:|---:|---:|---:|---:|
| `control` | 2.085 | 2.067 | 5.988 | -0.86% | -65.48% |
| `suma` | 5.977 | 6.037 | 6.818 | +1.00% | -11.46% |
| `funcion` | 4.614 | 4.464 | 6.916 | -3.25% | -35.45% |
| `propiedad` | 5.516 | 5.523 | 6.723 | +0.12% | -17.85% |
| `array` | 6.383 | 6.539 | 6.569 | +2.45% | -0.46% |
| `anidada` | 3.555 | 3.567 | 6.350 | +0.33% | -43.84% |
| `compuesta` | 6.438 | 6.140 | 6.693 | -4.62% | -8.25% |
| `referencia` | 3.503 | 3.572 | 6.250 | +1.95% | -42.85% |
| `expresion_unidad` | 2.626 | 2.784 | 5.995 | +6.02% | -53.56% |
| `metodo_unidad` | 5.085 | 4.981 | 6.659 | -2.06% | -25.20% |
| `polimorfico` | 9.289 | 8.878 | 6.355 | -4.43% | +39.69% |
| `clases` | 6.490 | 6.161 | 5.673 | -5.07% | +8.60% |
| `alternancia` | 8.624 | 8.355 | 5.891 | -3.12% | +41.83% |
| `inclusiones` | 9.277 | 9.273 | 8.503 | -0.04% | +9.06% |
| `closure_directa` | 10.092 | 10.051 | 5.993 | -0.41% | +67.70% |
| `packed_unidad` | 5.404 | 5.658 | 6.096 | +4.70% | -7.18% |
| `mixed_unidad` | 5.578 | 5.744 | 5.933 | +2.96% | -3.19% |

Release CLI SHA-256 / SHA-256 de la CLI Release `e347c44946af29dafd29b5c36a501f5bfd9ebe2592325f2a4ec9814f1d366704`.
