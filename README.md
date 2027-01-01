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

### R109 results

In the maintainer's laboratory, R109 passes **3,938 of 4,920 PHPT cases (80.04%)** against PHP 8.4.27 expectations in both array modes, retaining every R108 pass. The same Release build passed 2,781 Rust tests and 72 checks across Laravel, Symfony, CodeIgniter, Slim and Flight, including `GET /ping` in both array modes.

In three repeated benchmark series, R109 reduced median CLI time compared with PHP 8.4.27 by **3.1% for method alternation** and **7.5% for polymorphic dispatch** with contiguous arrays. With segmented arrays, the respective reductions were **7.4%** and **6.2%**. R109 also had lower 95th-percentile times in all four comparisons.

The fixed catalog includes 167 cases awaiting harness support. The report covers 17 workloads against R108 and PHP 8.4.27 as well as the offline Transformer experiment. [R109 compatibility and performance report](docs/r109-performance.md#english) · [R106 report](docs/r106-php-compatibility.md#english)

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

### Resultados de R109

En el laboratorio del mantenedor, R109 aprueba **3.938 de 4.920 PHPT (80,04 %)** con las expectativas de PHP 8.4.27 en ambos modos de arrays y conserva todas las aprobaciones de R108. La misma compilación Release pasó 2.781 pruebas Rust y 72 comprobaciones en Laravel, Symfony, CodeIgniter, Slim y Flight, incluida la petición `GET /ping` en ambos modos.

En tres series repetidas de medición, R109 redujo el tiempo mediano frente a PHP 8.4.27 un **3,1 % en alternancia de métodos** y un **7,5 % en despacho polimórfico** con arrays contiguos. Con arrays segmentados, las reducciones fueron de **7,4 %** y **6,2 %**, respectivamente. R109 también registró un percentil 95 menor en las cuatro comparaciones.

El catálogo fijo incluye 167 casos pendientes de soporte en el arnés. El informe compara 17 cargas con R108 y PHP 8.4.27 y documenta el experimento offline con Transformer. [Informe de compatibilidad y rendimiento de R109](docs/r109-performance.md#español) · [Informe de R106](docs/r106-php-compatibility.md#español)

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
