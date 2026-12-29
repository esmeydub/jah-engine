# R106 · Compatibility checkpoints / Avances de compatibilidad

Base R105 `1df7a98` · R106 `8b44431`

## English

**3,558 of 4,920 PHPT pass (72.32%).** R106 adds 112 cases so far. All 3,446 R105 passes were retained by identity and array mode. The 80% goal requires 3,936 passes. 378 remain.

Hooks run when iteration or get_object_vars reads a property. The iteration cursor also preserves property references. Inherited hooks check type variance and parent hook calls bind named arguments. Indirect variable access resolves computed names in the active frame. Computed class constant names follow class and expression evaluation order. Object-backed ArrayIterator preserves live typed property references. Compound generator expressions resume in order and preserve method scope. Ineffective global imports report their compile-time warning. Static properties check initialization, typed writes and aliases. Array walking updates live object fields, and generator traces retain the foreach call site. Coalescing assignment evaluates member names and offset expressions once. The unit runtime implements byte-oriented strtok and similar_text, mutable array cursors, and tick callbacks. Anonymous classes preserve lexical names and identity. SplObjectStorage serializes and restores its ordered payload with object identity intact. R106 still passes all 72 framework observations. The Release Rust suite passed 2781 tests.

## Español

**3558 de 4920 PHPT aprobados (72.32 %).** R106 suma 112 casos y conserva los 3446 de R105 por identidad y modo de arrays. Faltan 378 para los 3936 del 80 %.

Los hooks se ejecutan al leer propiedades con foreach y get_object_vars. El cursor conserva las referencias a propiedades. Los hooks heredados comprueban la varianza de tipos y las llamadas al padre enlazan argumentos nombrados. El acceso indirecto resuelve los nombres calculados en el ámbito activo. Las constantes de clase con nombre calculado respetan el orden de evaluación. ArrayIterator conserva las referencias vivas de propiedades tipadas al recorrer objetos. Las expresiones compuestas de generadores conservan el orden al reanudarse y el ámbito del método. Las importaciones globales redundantes emiten su aviso durante la compilación. Las propiedades estáticas comprueban su inicialización, sus asignaciones tipadas y sus referencias. array_walk modifica campos vivos de objetos y las trazas de generadores conservan la ubicación del foreach. La asignación con ??= evalúa una sola vez los nombres de miembros y los índices. El motor de unidades implementa strtok y similar_text sobre bytes, cursores mutables de arrays y callbacks de ticks. Las clases anónimas conservan su nombre léxico e identidad. SplObjectStorage serializa y restaura sus entradas en orden y conserva la identidad de los objetos. Pasaron las 72 comprobaciones de frameworks y 2781 pruebas en Rust Release.

## Execution time / Tiempo de ejecución

The table reports median elapsed milliseconds for fresh CLI processes. Each load uses 48 samples per engine, checks output and applies a 5% A/A threshold on R105. Positive deltas indicate longer times.

La tabla muestra la mediana en milisegundos por proceso nuevo. Cada carga usa 48 muestras por motor, verifica la salida y aplica un umbral A/A del 5 % sobre R105. Las diferencias positivas indican mayor tiempo.

| CLI load / Carga | R105 | R106 | PHP 8.4.27 | R106 vs R105 | R106 vs PHP |
|---|---:|---:|---:|---:|---:|
| `control` | 2.059 | 2.026 | 5.920 | -1.63% | -65.78% |
| `suma` | 6.286 | 6.180 | 6.914 | -1.68% | -10.61% |
| `funcion` | 4.282 | 4.344 | 6.271 | +1.46% | -30.72% |
| `propiedad` | 5.341 | 5.425 | 6.359 | +1.58% | -14.69% |
| `array` | 6.537 | 6.467 | 6.419 | -1.08% | +0.74% |
| `anidada` | 3.603 | 3.523 | 6.382 | -2.23% | -44.79% |
| `compuesta` | 6.028 | 6.111 | 6.992 | +1.38% | -12.60% |
| `referencia` | 3.589 | 3.721 | 6.074 | +3.68% | -38.73% |
| `expresion_unidad` | 2.605 | 2.801 | 5.679 | +7.50% | -50.68% |
| `metodo_unidad` | 4.806 | 5.065 | 5.885 | +5.39% | -13.93% |
| `polimorfico` | 8.907 | 8.755 | 6.453 | -1.71% | +35.67% |
| `clases` | 6.328 | 6.735 | 6.416 | +6.43% | +4.96% |
| `alternancia` | 8.544 | 8.828 | 6.192 | +3.33% | +42.58% |
| `inclusiones` | 9.436 | 9.560 | 9.013 | +1.32% | +6.08% |
| `closure_directa` | 10.450 | 10.461 | 6.299 | +0.10% | +66.06% |
| `packed_unidad` | 5.587 | 5.543 | 6.521 | -0.49% | -9.65% |
| `mixed_unidad` | 5.861 | 5.984 | 6.395 | +1.87% | -5.96% |

### 95th percentile / Percentil 95

| CLI load / Carga | R105 (ms) | R106 (ms) | PHP 8.4.27 (ms) |
|---|---:|---:|---:|
| `control` | 3.323 | 2.898 | 8.040 |
| `suma` | 7.199 | 7.286 | 9.294 |
| `funcion` | 5.682 | 5.318 | 8.986 |
| `propiedad` | 6.744 | 6.852 | 8.288 |
| `array` | 7.780 | 7.573 | 8.748 |
| `anidada` | 4.465 | 5.315 | 8.266 |
| `compuesta` | 7.150 | 7.073 | 9.787 |
| `referencia` | 4.721 | 4.989 | 8.817 |
| `expresion_unidad` | 3.667 | 3.561 | 7.684 |
| `metodo_unidad` | 5.791 | 5.857 | 7.782 |
| `polimorfico` | 10.009 | 9.884 | 9.519 |
| `clases` | 7.519 | 8.031 | 8.115 |
| `alternancia` | 9.648 | 9.995 | 8.787 |
| `inclusiones` | 10.999 | 10.752 | 11.490 |
| `closure_directa` | 11.762 | 12.256 | 9.728 |
| `packed_unidad` | 6.624 | 6.750 | 8.985 |
| `mixed_unidad` | 6.782 | 7.178 | 8.738 |

In the lab, the benchmark evidence includes raw samples, A/A controls and peak RSS.

La evidencia del laboratorio conserva muestras, controles A/A y picos de RSS.

Release CLI SHA-256 / SHA-256 de la CLI Release `b4f0394b1f9c5dc770c0537f2b558bfee0a18f3eff409cd9e3be82a6d0477669`.
