# JAH Engine

[English](#english) · [Español](#español) · [Technical notes / Notas técnicas](docs/README.md) · [MIT](LICENSE)

## English

JAH Engine is an experimental PHP runtime built in safe Rust. Its own compiler, virtual machine and interpreter run a subset of the PHP language. Albedrio System develops it independently. The project has no affiliation with, sponsorship from or endorsement by The PHP Group or Zend Technologies.

### Build and run

Use a current stable Rust toolchain with Cargo on Linux. The engine has no third-party Cargo dependencies. From the repository root, verify the engine files against the manifest and run a sample that prints `50000`.

```sh
sha256sum --quiet -c ENGINE.sha256
cargo build --manifest-path engine/Cargo.toml --release --offline --locked --bin php_rust
./engine/target/release/php_rust --php-fatal benchmark/funcion.php
```

### R114 compatibility and performance

In the maintainer's laboratory, R114 passes **3,938 of 4,920 PHPT cases (80.04%)** against PHP 8.4.27 in both array modes. It retains every R109 pass. The same Release build passed 2,781 Rust tests and 72 checks across Laravel, Symfony, CodeIgniter, Slim and Flight, including `GET /ping` in both array modes. The fixed catalog includes 167 cases awaiting harness support.

On the Linux x86-64 CLI benchmark, R114 reduced median time compared with PHP 8.4.27 by **10.8% for dense array reads**, **18.1% for mixed array writes**, **24.3% for the main inclusion workload** and **4.4% for direct closures**. In three accepted series per mode, the relative inclusion workload took **1.00% less time** with contiguous arrays and **0.12% more time** with segmented arrays. The relative comparison uses the median of the changes measured within each series.

[R114 compatibility and performance report](docs/r114-performance.md#english) · [R110–R114 reports](docs/README.md) · [R106 compatibility milestone](docs/r106-php-compatibility.md#english)

### Tests and documentation

```sh
bash tools/verify-r105.sh --rust-tests
```

From the repository root, the command runs the public Rust suite and verifies exact CLI output for three PHP programs in both array modes. Run it without `--rust-tests` for the CLI checks alone. [Public R105 verification](docs/r105-public-verification.md#english)

For incremental development, run `CARGO_INCREMENTAL=1 cargo test --profile desarrollo --offline --locked` in `engine`. Use `python3 engine/tools/group_tests.py` from the repository root to verify the integration test inventory. Reproducing the PHPT, framework and performance results requires the external laboratory with its pinned inputs and reference binaries.

- [Source](engine/src) · [Tests](engine/tests) · [Fixtures](engine/fixtures) · [Technical notes](docs/README.md)
- [Historical R87 benchmarks](benchmark/INFORME.md#english) · [R87 protocol](benchmark/PROTOCOLO.md#english) · [PHP workloads](benchmark)
- [Project rules](REGLAS_DE_TRABAJO_PHP_RUST.md#english) · [MIT license](LICENSE)

**Author** — Victor Manuel Gutierrez Flores ([@esmeydub](https://github.com/esmeydub))

**Development organization** — Albedrio System

---

## Español

JAH Engine es un motor experimental de PHP escrito en Rust seguro. Su compilador, máquina virtual e intérprete propios ejecutan un subconjunto del lenguaje PHP. Albedrio System lo desarrolla de forma independiente. El proyecto no está afiliado a The PHP Group ni a Zend Technologies y no cuenta con su patrocinio ni respaldo.

### Compilar y ejecutar

Usa una versión estable reciente de Rust con Cargo en Linux. El motor no requiere dependencias externas de Cargo. Desde la raíz del repositorio, verifica los archivos del motor con el manifiesto y ejecuta un ejemplo que imprime `50000`.

```sh
sha256sum --quiet -c ENGINE.sha256
cargo build --manifest-path engine/Cargo.toml --release --offline --locked --bin php_rust
./engine/target/release/php_rust --php-fatal benchmark/funcion.php
```

### Compatibilidad y rendimiento de R114

En el laboratorio del mantenedor, R114 aprueba **3.938 de 4.920 PHPT (80,04 %)** con las expectativas de PHP 8.4.27 en ambos modos de arrays. Conserva todas las aprobaciones de R109. La misma compilación Release pasó 2.781 pruebas Rust y 72 comprobaciones en Laravel, Symfony, CodeIgniter, Slim y Flight, incluida la petición `GET /ping` en ambos modos. El catálogo fijo incluye 167 casos pendientes de soporte en el arnés.

En las pruebas por CLI en Linux x86-64, R114 redujo el tiempo mediano frente a PHP 8.4.27 un **10,8 % en lecturas de arrays densos**, un **18,1 % en escrituras de arrays mixtos**, un **24,3 % en la carga principal de inclusiones** y un **4,4 % en llamadas directas a cierres**. En tres series aceptadas por modo, la carga de inclusiones relativas tardó un **1,00 % menos** con arrays contiguos y un **0,12 % más** con arrays segmentados. La comparación de inclusiones relativas usa la mediana de los cambios medidos dentro de cada serie.

[Informe de compatibilidad y rendimiento de R114](docs/r114-performance.md#español) · [Informes de R110 a R114](docs/README.md) · [Hito de compatibilidad de R106](docs/r106-php-compatibility.md#español)

### Pruebas y documentación

```sh
bash tools/verify-r105.sh --rust-tests
```

Desde la raíz del repositorio, el comando ejecuta la suite pública de Rust y comprueba la salida exacta de tres programas PHP por CLI en ambos modos de arrays. Ejecútalo sin `--rust-tests` si solo necesitas las comprobaciones de CLI. [Verificación pública de R105](docs/r105-public-verification.md#español)

Para desarrollo incremental, ejecuta `CARGO_INCREMENTAL=1 cargo test --profile desarrollo --offline --locked` en `engine`. Usa `python3 engine/tools/group_tests.py` desde la raíz del repositorio para comprobar el inventario de pruebas de integración. Reproducir los resultados de PHPT, frameworks y rendimiento requiere el laboratorio externo con sus entradas y binarios de referencia fijados.

- [Código](engine/src) · [Pruebas](engine/tests) · [Ejemplos](engine/fixtures) · [Notas técnicas](docs/README.md)
- [Rendimiento histórico de R87](benchmark/INFORME.md#español) · [Protocolo de R87](benchmark/PROTOCOLO.md#español) · [Cargas PHP](benchmark)
- [Reglas del proyecto](REGLAS_DE_TRABAJO_PHP_RUST.md#español) · [Licencia MIT](LICENSE)

**Autor** — Victor Manuel Gutierrez Flores ([@esmeydub](https://github.com/esmeydub))

**Organización de desarrollo** — Albedrio System
