# R106 · Compatibility checkpoints / Avances de compatibilidad

Base R105 `1df7a98` · R106 `5c98526`

## English

**3,473 of 4,920 PHPT pass (70.59%).** R106 adds 27 cases so far. All 3,446 R105 passes were retained by identity and array mode. The 80% goal requires 3,936 passes. 463 remain.

Hooks run when iteration or get_object_vars reads a property. The iteration cursor also preserves property references. Inherited hooks check type variance and parent hook calls bind named arguments. Indirect variable access resolves computed names in the active frame. Computed class constant names follow class and expression evaluation order. R106 still passes all 72 framework observations. The Release Rust suite passed 2781 tests.

## Español

**3473 de 4920 PHPT aprobados (70.59 %).** R106 suma 27 casos y conserva los 3446 de R105 por identidad y modo de arrays. Faltan 463 para los 3936 del 80 %.

Los hooks se ejecutan al leer propiedades con foreach y get_object_vars. El cursor conserva las referencias a propiedades. Los hooks heredados comprueban la varianza de tipos y las llamadas al padre enlazan argumentos nombrados. El acceso indirecto resuelve los nombres calculados en el ámbito activo. Las constantes de clase con nombre calculado respetan el orden de evaluación. Pasaron las 72 comprobaciones de frameworks y 2781 pruebas en Rust Release.

## Execution time / Tiempo de ejecución

The table reports median elapsed milliseconds for fresh CLI processes. Each load uses 48 samples per engine, checks output and applies a 5% A/A threshold on R105. Positive deltas indicate longer times.

La tabla muestra la mediana en milisegundos por proceso nuevo. Cada carga usa 48 muestras por motor, verifica la salida y aplica un umbral A/A del 5 % sobre R105. Las diferencias positivas indican mayor tiempo.

| CLI load / Carga | R105 | R106 | PHP 8.4.27 | R106 vs R105 | R106 vs PHP |
|---|---:|---:|---:|---:|---:|
| `control` | 2.012 | 1.960 | 5.379 | -2.62% | -63.57% |
| `suma` | 6.057 | 5.902 | 6.252 | -2.56% | -5.60% |
| `funcion` | 4.672 | 4.775 | 6.682 | +2.21% | -28.54% |
| `propiedad` | 5.253 | 5.263 | 5.928 | +0.19% | -11.23% |
| `array` | 6.226 | 6.277 | 5.911 | +0.81% | +6.20% |
| `anidada` | 3.670 | 3.627 | 6.737 | -1.17% | -46.16% |
| `compuesta` | 5.964 | 5.957 | 6.405 | -0.11% | -6.99% |
| `referencia` | 3.356 | 3.289 | 5.706 | -1.99% | -42.35% |
| `expresion_unidad` | 2.516 | 2.538 | 5.336 | +0.88% | -52.44% |
| `metodo_unidad` | 4.775 | 4.777 | 5.764 | +0.05% | -17.12% |
| `polimorfico` | 8.659 | 8.524 | 6.119 | -1.56% | +39.31% |
| `clases` | 6.491 | 6.758 | 5.952 | +4.12% | +13.55% |
| `alternancia` | 8.688 | 8.469 | 6.083 | -2.52% | +39.22% |
| `inclusiones` | 9.486 | 9.244 | 8.607 | -2.55% | +7.40% |
| `closure_directa` | 10.331 | 10.377 | 6.210 | +0.44% | +67.10% |
| `packed_unidad` | 5.455 | 6.741 | 5.930 | +23.58% | +13.67% |
| `mixed_unidad` | 5.650 | 5.865 | 5.880 | +3.80% | -0.25% |

Release CLI SHA-256 / SHA-256 de la CLI Release `60ffa041b6f10e6e535a18e93dc0dc8e70acec7cf85765b99b8b1def0ca1a2f5`.
