# Isolated PHPT workers / Trabajadores PHPT aislados

Generate the worker adapter from the pinned laboratory runner. Pass the runner path and its SHA-256 from the laboratory input manifest, followed by a new output path. Invoke the generated adapter with the laboratory runner arguments and `--jobs 4`. Each PHPT uses its own directory, both array modes run in order, and reports retain catalog order.

Genera el adaptador a partir del arnés fijado en el laboratorio. Pasa la ruta y el SHA-256 del arnés tomados del manifiesto de entradas, seguidos de una ruta de salida nueva. Ejecuta el adaptador con los argumentos del arnés del laboratorio y `--jobs 4`. Cada PHPT tiene su propio directorio, ambos modos se ejecutan en orden y los informes conservan el orden del catálogo.

```text
python3 build_parallel_runner.py RUNNER RUNNER_SHA256 NEW_ADAPTER
python3 check_parallel_harness.py SERIAL_REPORT_DIR PARALLEL_REPORT_DIR
```

The audit compares catalog and test identities, verdicts, exit codes and expectation matches per mode. It reports differences in the observed equality of output between modes. In the R106 trial, the two affected cases use `random_int` and their expectations accept either result. The sequential run took 41.505 s and the four-worker run took 8.790 s on the same Release CLI. All 5,050 catalog entries matched by verdict.

La auditoría compara la identidad del catálogo y de cada caso, el veredicto, el código de salida y la coincidencia con la expectativa por modo. También informa cambios en la igualdad observada de la salida entre modos. En la prueba de R106, los dos casos afectados usan `random_int` y sus expectativas admiten ambos resultados. Con la misma CLI Release, la ejecución secuencial tardó 41,505 s y la de cuatro trabajadores tardó 8,790 s. Coincidieron los veredictos de las 5.050 entradas.

Each isolated directory retains the original `Zend/tests` path suffix. Tests
that inspect paths or match fatal diagnostics can therefore use their original
expectations. The adapter still runs only the source sections supported by the
pinned runner.

Cada directorio aislado conserva el sufijo original `Zend/tests`. Las pruebas
que consultan rutas o verifican diagnósticos fatales conservan así sus
expectativas originales. El adaptador ejecuta las secciones de código que
admite el arnés fijado.

The optional `--extended-ini` profile accepts bounded values for
`assert.exception`, `precision`, `zend.assertions`, and
`zend.exception_ignore_args`. PHP 8.4.27 must first match the unchanged PHPT
expectation with those settings. The isolated JAH Engine processes then run in
both array modes and must match the same expectation and PHP exit status.

El perfil opcional `--extended-ini` admite valores acotados para
`assert.exception`, `precision`, `zend.assertions` y
`zend.exception_ignore_args`. PHP 8.4.27 debe cumplir primero la expectativa
original del PHPT con esos ajustes. Luego JAH Engine se ejecuta en ambos modos
de arrays y debe coincidir con la expectativa y el código de salida de PHP.

The optional `--architecture-skipif` profile admits simple integer-width
checks with a literal skip message. The original SKIPIF runs first under PHP
8.4.27 and under both array modes. The original FILE then runs in isolated
directories and must meet its unchanged expectation and PHP exit status.

El perfil opcional `--architecture-skipif` admite comprobaciones simples del
ancho de enteros con un mensaje literal de omisión. El SKIPIF original se
ejecuta primero en PHP 8.4.27 y en ambos modos de arrays. Después se ejecuta
el FILE original en directorios aislados y debe coincidir con la expectativa
original y el código de salida de PHP.

The expanded profile admits the explicit enabled startup setting
`zend.enable_gc=1`. Cases with this setting must reproduce on PHP 8.4.27
and on both array modes with the original configuration.

El perfil ampliado admite el ajuste explícito de arranque
`zend.enable_gc=1`. Sus casos deben reproducirse en PHP 8.4.27 y en ambos
modos de arrays con la configuración original.

The additional `--readonly-skipif` option runs the original guards that
only query capabilities or the test process environment. Both runtimes
must run the guard without emitting a skip or XFAIL message before the
original FILE runs and can qualify.

La opción adicional `--readonly-skipif` ejecuta los controles originales que
sólo consultan capacidades o el entorno del proceso. Ambos motores deben
ejecutar el control sin emitir un aviso de omisión o XFAIL antes de ejecutar
el FILE original y evaluar si aprueba.

The extended profile also admits `ignore_repeated_errors` and
`ignore_repeated_source` with values of 0 or 1. The runner verifies the
same settings against PHP 8.4.27 before evaluating both engine modes.

El perfil ampliado también admite `ignore_repeated_errors` e
`ignore_repeated_source` con valores de 0 o 1. El arnés verifica los
mismos ajustes con PHP 8.4.27 antes de evaluar ambos modos del motor.

The read-only guard profile also recognizes version comparisons against
literal PHP versions. The original guards and test code still run
independently in PHP 8.4.27 and both JAH Engine array modes.

El perfil de controles de solo lectura también reconoce comparaciones con
versiones literales de PHP. El arnés ejecuta los controles y el código
originales en PHP 8.4.27 y en ambos modos de arrays de JAH Engine.
