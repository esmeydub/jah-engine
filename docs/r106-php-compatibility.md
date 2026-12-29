# R106 · Compatibility checkpoints / Avances de compatibilidad

Base R105 `1df7a98` · R106 `66cac09`

## English

**3,457 of 4,920 PHPT pass (70.26%).** R106 adds 11 cases so far. All 3,446 R105 passes were retained by identity and array mode. The 80% goal requires 3,936 passes. 479 remain.

Hooks run when iteration or get_object_vars reads a property. The iteration cursor also preserves property references. Inherited hooks check type variance and parent hook calls bind named arguments. R106 still passes all 72 framework observations. The Release Rust suite passed 2781 tests.

## Español

**3457 de 4920 PHPT aprobados (70.26 %).** R106 suma 11 casos y conserva los 3446 de R105 por identidad y modo de arrays. Faltan 479 para los 3936 del 80 %.

Los hooks se ejecutan al leer propiedades con foreach y get_object_vars. El cursor conserva las referencias a propiedades. Los hooks heredados comprueban la varianza de tipos y las llamadas al padre enlazan argumentos nombrados. Pasaron las 72 comprobaciones de frameworks y 2781 pruebas en Rust Release.

## Execution time / Tiempo de ejecución

The table reports median elapsed milliseconds for fresh CLI processes. Each load uses 48 samples per engine, checks output and applies a 5% A/A threshold on R105. Positive deltas indicate longer times.

La tabla muestra la mediana en milisegundos por proceso nuevo. Cada carga usa 48 muestras por motor, verifica la salida y aplica un umbral A/A del 5 % sobre R105. Las diferencias positivas indican mayor tiempo.

| CLI load / Carga | R105 | R106 | PHP 8.4.27 | R106 vs R105 | R106 vs PHP |
|---|---:|---:|---:|---:|---:|
| `control` | 2.179 | 2.031 | 5.793 | -6.81% | -64.94% |
| `suma` | 5.968 | 6.152 | 6.749 | +3.07% | -8.85% |
| `funcion` | 4.479 | 4.388 | 6.517 | -2.02% | -32.66% |
| `propiedad` | 5.324 | 5.315 | 6.185 | -0.16% | -14.05% |
| `array` | 6.463 | 6.635 | 6.471 | +2.66% | +2.53% |
| `anidada` | 3.842 | 3.702 | 6.634 | -3.63% | -44.19% |
| `compuesta` | 6.251 | 6.196 | 6.550 | -0.88% | -5.40% |
| `referencia` | 3.635 | 3.648 | 6.107 | +0.35% | -40.27% |
| `expresion_unidad` | 2.722 | 2.800 | 5.733 | +2.88% | -51.16% |
| `metodo_unidad` | 4.860 | 4.847 | 5.620 | -0.27% | -13.76% |
| `polimorfico` | 8.929 | 8.706 | 6.064 | -2.49% | +43.57% |
| `clases` | 6.497 | 6.336 | 5.832 | -2.48% | +8.63% |
| `alternancia` | 8.564 | 8.387 | 6.016 | -2.07% | +39.42% |
| `inclusiones` | 9.276 | 9.400 | 8.389 | +1.34% | +12.05% |
| `closure_directa` | 10.276 | 9.962 | 6.091 | -3.05% | +63.56% |
| `packed_unidad` | 5.396 | 6.454 | 5.874 | +19.61% | +9.88% |
| `mixed_unidad` | 5.568 | 6.315 | 5.788 | +13.41% | +9.11% |

Release CLI SHA-256 / SHA-256 de la CLI Release `77c079fd6d4dfead1ae1dda3a234bb86ca88200ffd096fdfc54847657a585a06`.
