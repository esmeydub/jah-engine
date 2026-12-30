# R105 · Compatibility checkpoints / Avances de compatibilidad

## English

Laboratory revisions are R104 `09766d9` and R105 `686f974`. The public snapshot has its own commit. [Public verification](r105-public-verification.md#english)

**3,446 of 4,920 PHPT pass (70.04%).** This Release checkpoint adds 490 cases. All 2,956 R104 passes were retained by identity and array mode. The 70% goal requires 3,444 passes. The 70% target is verified.

The unit runtime checks callable arguments, preserves suspended fiber and generator frames, and follows PHP warning and exception dispatch. Reflection reads declaration metadata for classes and callables. R105 still passes all 72 framework observations. The laboratory's Release Rust suite passed 2,781 tests.

## Español

Las revisiones del laboratorio son R104 `09766d9` y R105 `686f974`. El corte público tiene su propio commit. [Verificación pública](r105-public-verification.md#español)

**3.446 de 4.920 PHPT aprobados (70,04 %).** Este corte Release suma 490 casos y conserva los 2.956 de R104 por identidad y modo de arrays. Se verificó la meta del 70 %.

El runtime de unidades comprueba argumentos, conserva los marcos suspendidos de fibras y generadores y aplica los avisos y excepciones de PHP. La reflexión lee los metadatos de clases y funciones. En el laboratorio pasaron las 72 comprobaciones de frameworks y 2.781 pruebas de Rust en Release.

## Assertion settings / Configuración de aserciones

R105 passes 22 of 38 cases with the additional assertion INI settings. R104 passes 0. The cases were run in both modes against PHP 8.4.27 and are reported separately from the sealed catalog.

R105 aprueba 22 de 38 casos con ajustes INI adicionales de aserciones. R104 aprueba 0. Se ejecutaron en ambos modos contra PHP 8.4.27 y se registran aparte del catálogo sellado.

## Supplementary runs / Ejecuciones complementarias

- Float precision / Precisión de flotantes · R105 9/10 · R104 0/10
- 64-bit portability / Portabilidad de 64 bits · R105 12/24 · R104 11/24

These runs use the original PHPTs in both array modes and compare their output and exit status with PHP 8.4.27. The sealed compatibility figure uses the established v4 runner.

Estas ejecuciones usan los PHPT originales en ambos modos de arrays y comparan su salida y código de salida con PHP 8.4.27. La cifra de compatibilidad sellada corresponde al arnés v4 establecido.

## Execution time / Tiempo de ejecución

The table reports median elapsed milliseconds for fresh CLI processes. Each load uses 48 samples per engine, checks output and applies a 5% A/A threshold on R104. Positive deltas indicate longer times.

La tabla muestra la mediana en milisegundos por proceso nuevo. Cada carga usa 48 muestras por motor, verifica la salida y aplica un umbral A/A del 5 % sobre R104. Las diferencias positivas indican mayor tiempo.

| CLI load / Carga | R104 | R105 | PHP 8.4.27 | R105 vs R104 | R105 vs PHP |
|---|---:|---:|---:|---:|---:|
| `control` | 2.141 | 2.067 | 5.404 | -3.46% | -61.75% |
| `suma` | 6.002 | 5.980 | 6.406 | -0.37% | -6.65% |
| `funcion` | 4.373 | 4.397 | 6.323 | +0.55% | -30.45% |
| `propiedad` | 5.267 | 5.345 | 6.114 | +1.48% | -12.58% |
| `array` | 6.360 | 6.368 | 6.368 | +0.13% | -0.00% |
| `anidada` | 3.389 | 3.362 | 5.866 | -0.80% | -42.68% |
| `compuesta` | 5.727 | 5.849 | 6.120 | +2.13% | -4.43% |
| `referencia` | 3.388 | 3.356 | 5.682 | -0.95% | -40.95% |
| `expresion_unidad` | 2.435 | 2.529 | 5.346 | +3.89% | -52.69% |
| `metodo_unidad` | 4.849 | 4.754 | 5.464 | -1.96% | -13.00% |
| `polimorfico` | 8.188 | 8.793 | 6.008 | +7.40% | +46.35% |
| `clases` | 5.969 | 6.217 | 5.588 | +4.15% | +11.26% |
| `alternancia` | 8.100 | 8.631 | 5.863 | +6.55% | +47.20% |
| `inclusiones` | 9.007 | 9.393 | 8.546 | +4.29% | +9.91% |
| `closure_directa` | 10.288 | 10.386 | 6.287 | +0.96% | +65.21% |
| `packed_unidad` | 5.342 | 5.251 | 5.606 | -1.71% | -6.34% |
| `mixed_unidad` | 5.505 | 5.626 | 5.648 | +2.21% | -0.38% |

Release CLI SHA-256 / SHA-256 de la CLI Release `4719ee1308e3ceae83f49addefd19b512ced6aec9b41ff5c690e81e1af20b253`.
