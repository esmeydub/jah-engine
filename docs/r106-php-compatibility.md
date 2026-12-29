# R106 · Compatibility checkpoints / Avances de compatibilidad

Base R105 `1df7a98` · R106 `e5a3fb2`

## English

**3,481 of 4,920 PHPT pass (70.75%).** R106 adds 35 cases so far. All 3,446 R105 passes were retained by identity and array mode. The 80% goal requires 3,936 passes. 455 remain.

Hooks run when iteration or get_object_vars reads a property. The iteration cursor also preserves property references. Inherited hooks check type variance and parent hook calls bind named arguments. Indirect variable access resolves computed names in the active frame. Computed class constant names follow class and expression evaluation order. Object-backed ArrayIterator preserves live typed property references. Compound generator expressions resume in order and preserve method scope. Ineffective global imports report their compile-time warning. R106 still passes all 72 framework observations. The Release Rust suite passed 2781 tests.

## Español

**3481 de 4920 PHPT aprobados (70.75 %).** R106 suma 35 casos y conserva los 3446 de R105 por identidad y modo de arrays. Faltan 455 para los 3936 del 80 %.

Los hooks se ejecutan al leer propiedades con foreach y get_object_vars. El cursor conserva las referencias a propiedades. Los hooks heredados comprueban la varianza de tipos y las llamadas al padre enlazan argumentos nombrados. El acceso indirecto resuelve los nombres calculados en el ámbito activo. Las constantes de clase con nombre calculado respetan el orden de evaluación. ArrayIterator conserva las referencias vivas de propiedades tipadas al recorrer objetos. Las expresiones compuestas de generadores conservan el orden al reanudarse y el ámbito del método. Las importaciones globales redundantes emiten su aviso durante la compilación. Pasaron las 72 comprobaciones de frameworks y 2781 pruebas en Rust Release.

## Execution time / Tiempo de ejecución

The table reports median elapsed milliseconds for fresh CLI processes. Each load uses 48 samples per engine, checks output and applies a 5% A/A threshold on R105. Positive deltas indicate longer times.

La tabla muestra la mediana en milisegundos por proceso nuevo. Cada carga usa 48 muestras por motor, verifica la salida y aplica un umbral A/A del 5 % sobre R105. Las diferencias positivas indican mayor tiempo.

| CLI load / Carga | R105 | R106 | PHP 8.4.27 | R106 vs R105 | R106 vs PHP |
|---|---:|---:|---:|---:|---:|
| `control` | 2.018 | 2.006 | 5.802 | -0.60% | -65.42% |
| `suma` | 6.122 | 6.332 | 7.389 | +3.43% | -14.30% |
| `funcion` | 4.421 | 4.738 | 7.019 | +7.18% | -32.49% |
| `propiedad` | 5.857 | 6.760 | 7.184 | +15.40% | -5.91% |
| `array` | 6.593 | 6.706 | 7.058 | +1.70% | -4.99% |
| `anidada` | 3.607 | 3.497 | 6.282 | -3.06% | -44.34% |
| `compuesta` | 6.413 | 6.302 | 7.038 | -1.74% | -10.46% |
| `referencia` | 3.530 | 3.687 | 6.801 | +4.45% | -45.78% |
| `expresion_unidad` | 2.672 | 2.693 | 6.246 | +0.78% | -56.88% |
| `metodo_unidad` | 5.062 | 5.099 | 6.489 | +0.75% | -21.41% |
| `polimorfico` | 9.091 | 9.017 | 6.806 | -0.81% | +32.48% |
| `clases` | 6.996 | 6.906 | 6.819 | -1.29% | +1.27% |
| `alternancia` | 9.019 | 9.206 | 6.472 | +2.07% | +42.24% |
| `inclusiones` | 9.636 | 9.725 | 9.576 | +0.92% | +1.55% |
| `closure_directa` | 10.707 | 10.652 | 7.513 | -0.52% | +41.77% |
| `packed_unidad` | 5.724 | 5.733 | 6.528 | +2.36% | -9.72% |
| `mixed_unidad` | 5.939 | 6.673 | 6.495 | +12.35% | +1.99% |

### 95th percentile / Percentil 95

| CLI load / Carga | R105 (ms) | R106 (ms) | PHP 8.4.27 (ms) |
|---|---:|---:|---:|
| `control` | 3.319 | 3.372 | 7.823 |
| `suma` | 7.131 | 7.187 | 9.281 |
| `funcion` | 5.677 | 5.512 | 8.907 |
| `propiedad` | 8.773 | 9.275 | 11.820 |
| `array` | 7.567 | 7.842 | 8.675 |
| `anidada` | 4.771 | 4.661 | 8.072 |
| `compuesta` | 7.456 | 7.548 | 9.611 |
| `referencia` | 4.815 | 4.746 | 9.500 |
| `expresion_unidad` | 3.743 | 3.710 | 8.456 |
| `metodo_unidad` | 6.087 | 6.109 | 8.707 |
| `polimorfico` | 10.480 | 10.069 | 8.950 |
| `clases` | 7.786 | 8.200 | 8.960 |
| `alternancia` | 10.135 | 10.248 | 8.317 |
| `inclusiones` | 11.188 | 10.979 | 12.302 |
| `closure_directa` | 12.053 | 12.183 | 9.891 |
| `packed_unidad` | 7.079 | 7.214 | 9.115 |
| `mixed_unidad` | 7.095 | 7.885 | 8.895 |

In the lab, the benchmark evidence includes raw samples, A/A controls and peak RSS.

La evidencia del laboratorio conserva muestras, controles A/A y picos de RSS.

Release CLI SHA-256 / SHA-256 de la CLI Release `ca5d4f55b85ce4895abda5749dd36dc733e325d918ad16934ee2001c7ef0f0f2`.
