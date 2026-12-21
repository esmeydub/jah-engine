# R87 · Benchmark protocol / Protocolo de medición

[English](#english) · [Español](#español) · [Results / Resultados](INFORME.md) · [README](../README.md)

## English

For warm timings, alternate two cached workers on CPU 15. Exclude five warm-up pairs, then run 24 pairs. Test ten pairs of R86 against itself first. Retry once if the absolute median difference exceeds 5%. A second failure marks the result inconclusive.

### CLI

Compare R86 and R87 in contiguous mode with `--php-fatal` against PHP 8.4.27 with `-n`. Pin sequential processes to logical CPU 15 on the same Linux host. Check SHA-256 hashes for inputs and binaries. Measure from process launch to completion, including reading and compiling the file. Require exact stdout, empty stderr and exit code zero. Retain all observations.

Each series includes five warm-ups per engine, 30 alternating pairs of R86 against itself and 48 measured rounds in eight cycles of all six engine orders. Report median and nearest-rank p95. An A/A difference above 5% of the first median triggers one retry. If both attempts exceed that threshold, the series is inconclusive.

Run three interleaved series for each of `funcion`, `anidada`, `referencia` and the six programs under [unidades](unidades). Run the other five workloads once. Report the median of stable series medians and compute percentage changes separately by series. Review repeated workloads with fewer than two stable series within 10% of R86 and individual stable controls with an increase above 10%. Measure peak RSS in three separate processes per engine and workload. The protocol covers 32 series and 126 memory observations. The PHP comparison is descriptive. Overall performance acceptance remains open.

### Applications and Predictor

Use the fixed Composer applications and existing production caches. Run `GET /ping` inside a fresh CLI process. Require `200 pong`, empty stderr and exit code zero within 12 seconds. Use PHP 8.4.27 with `intl` for CodeIgniter. For each application, use five warm-ups and ten alternating A/A pairs of R86 with the same 5% threshold and one retry. Then warm each engine five times and measure 24 rounds in four cycles of six orders. Review increases over 10% with a stable control. Measure peak RSS separately in both R87 array modes, R86 and PHP.

For the separate Predictor comparison, run the same R87 binary with and without `--no-predictor`. Use five warm-up pairs, ten A/A pairs with prediction off and 24 alternating A/B pairs after five more warm-up pairs. Keep the same A/A threshold and retry policy. Both variants retain the unit cache. Run `--predictor-stats` separately from timing. The laboratory applications and reference binaries are external.

---

## Español

Para medir en caliente, alternar dos trabajadores con caché en la CPU 15. Descartar cinco pares de calentamiento y medir 24 pares. Comprobar primero diez pares de R86 contra sí misma. Repetir una vez si la diferencia absoluta de medianas supera el 5 %. Un segundo fallo deja el resultado inconcluso.

### Procesos de CLI

Comparar R86 y R87 en modo contiguo con `--php-fatal` frente a PHP 8.4.27 con `-n`. Fijar los procesos sucesivos a la CPU lógica 15 del mismo equipo Linux. Verificar los SHA-256 de entradas y binarios. Medir desde el lanzamiento del proceso hasta su terminación, incluida la lectura y compilación del archivo. Exigir salida estándar exacta, stderr vacío y código cero. Conservar todas las observaciones.

Cada serie incluye cinco calentamientos por motor, 30 pares alternados de R86 contra sí misma y 48 rondas medidas en ocho ciclos de las seis permutaciones. Informar la mediana y el p95 de rango más cercano. Si la diferencia A/A supera el 5 % de la primera mediana, repetir una vez. Si ambos intentos exceden el umbral, la serie queda inconclusa.

Intercalar tres series por cada una de las cargas `funcion`, `anidada`, `referencia` y los seis programas de [unidades](unidades). Ejecutar una serie de las otras cinco cargas. Informar la mediana de las medianas estables y calcular los cambios porcentuales por serie de forma separada. Revisar las cargas repetidas con menos de dos series estables dentro del 10 % de R86 y los controles individuales estables con aumentos superiores al 10 %. Medir el pico RSS con tres procesos separados por motor y carga. El protocolo cubre 32 series y 126 observaciones de memoria. La comparación con PHP es descriptiva. La aceptación general de rendimiento sigue pendiente.

### Aplicaciones y Predictor

Usar las aplicaciones fijadas con Composer y sus cachés de producción existentes. Ejecutar `GET /ping` dentro de un proceso nuevo de CLI. Exigir `200 pong`, stderr vacío y código cero en un máximo de 12 segundos. Usar PHP 8.4.27 con `intl` para CodeIgniter. Por aplicación, realizar cinco calentamientos y diez pares alternados A/A de R86 con el mismo umbral del 5 % y una repetición. Después, realizar cinco calentamientos por motor y medir 24 rondas en cuatro ciclos de seis órdenes. Revisar aumentos superiores al 10 % con control estable. Medir el pico RSS por separado en ambos modos de arrays de R87, R86 y PHP.

Para la comparación independiente de Predictor, ejecutar el mismo binario R87 con y sin `--no-predictor`. Realizar cinco pares de calentamiento, diez pares A/A con la predicción desactivada y 24 pares A/B alternados tras otros cinco pares de calentamiento. Mantener el umbral y la política de repetición A/A. Ambas variantes conservan la caché de unidades. Ejecutar `--predictor-stats` fuera del cronometraje. Las aplicaciones y los binarios de referencia pertenecen al laboratorio externo.
