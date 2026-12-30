# JAH Engine

[English](#english) · [Español](#español) · [Technical notes / Notas técnicas](docs/README.md) · [MIT](LICENSE)

## English

JAH Engine is an experimental PHP runtime built in safe Rust. Its own compiler, virtual machine and interpreter run a subset of the PHP language. Albedrio System develops it independently. The project has no affiliation with, sponsorship from or endorsement by The PHP Group or Zend Technologies.

### Build and run

Use a current stable Rust toolchain with Cargo on Linux. The engine has no third-party Cargo dependencies. From the repository root, verify the 1,617 engine files and run a sample that prints `50000`.

```sh
sha256sum --quiet -c ENGINE.sha256
cargo build --manifest-path engine/Cargo.toml --release --offline --locked --bin php_rust
./engine/target/release/php_rust --php-fatal benchmark/funcion.php
```

### R105 results

In the maintainer's laboratory, R105 passes **3,446 of 4,920 PHPT cases (70.04%)** with PHP 8.4.27 expectations in both array modes. It adds 490 cases over R104 and preserves all 2,956 R104 passes. The laboratory also recorded 2,781 Rust tests in Release and 72 checks across Laravel, Symfony, CodeIgniter, Slim and Flight.

The compatibility total uses the fixed catalog, which includes 310 cases awaiting test harness support. The report contains median CLI times for 17 workloads compared with R104 and PHP 8.4.27. [R105 compatibility and performance report](docs/r105-php-compatibility.md#english)

### Tests and documentation

```sh
bash tools/verify-r105.sh --rust-tests
```

From the repository root, the command runs the public Rust suite and verifies exact CLI output for three PHP programs in both array modes. Run it without `--rust-tests` for the CLI checks alone. [Public R105 verification](docs/r105-public-verification.md#english)

For incremental development, run `CARGO_INCREMENTAL=1 cargo test --profile desarrollo --offline --locked` in `engine`. Use `python3 tools/group_tests.py` to verify the integration test inventory. Reproducing the PHPT, framework and performance results requires the external laboratory with its pinned inputs and reference binaries.

- [Source](engine/src) · [Tests](engine/tests) · [Fixtures](engine/fixtures) · [Technical notes](docs/README.md)
- [Historical R87 benchmarks](benchmark/INFORME.md#english) · [R87 protocol](benchmark/PROTOCOLO.md#english) · [PHP workloads](benchmark)
- [Project rules](REGLAS_DE_TRABAJO_PHP_RUST.md#english) · [MIT license](LICENSE)

**Author** — Victor Manuel Gutierrez Flores ([@esmeydub](https://github.com/esmeydub))

**Development organization** — Albedrio System

---

## Español

JAH Engine es un motor experimental de PHP escrito en Rust seguro. Su compilador, máquina virtual e intérprete propios ejecutan un subconjunto del lenguaje PHP. Albedrio System lo desarrolla de forma independiente. El proyecto no está afiliado a The PHP Group ni a Zend Technologies y no cuenta con su patrocinio ni respaldo.

### Compilar y ejecutar

Usa una versión estable reciente de Rust con Cargo en Linux. El motor no requiere dependencias externas de Cargo. Desde la raíz del repositorio, verifica los 1.617 archivos del motor y ejecuta un ejemplo que imprime `50000`.

```sh
sha256sum --quiet -c ENGINE.sha256
cargo build --manifest-path engine/Cargo.toml --release --offline --locked --bin php_rust
./engine/target/release/php_rust --php-fatal benchmark/funcion.php
```

### Resultados de R105

En el laboratorio del mantenedor, R105 aprueba **3.446 de 4.920 PHPT (70,04 %)** con las expectativas de PHP 8.4.27 en ambos modos de arrays. Suma 490 casos frente a R104 y conserva sus 2.956 aprobaciones. El laboratorio también registró 2.781 pruebas de Rust en Release y 72 comprobaciones en Laravel, Symfony, CodeIgniter, Slim y Flight.

El catálogo fijo incluye 310 casos pendientes de soporte en el arnés. El informe recoge las medianas de 17 cargas CLI comparadas con R104 y PHP 8.4.27. [Informe de compatibilidad y rendimiento de R105](docs/r105-php-compatibility.md#español)

### Pruebas y documentación

```sh
bash tools/verify-r105.sh --rust-tests
```

Desde la raíz del repositorio, el comando ejecuta la suite pública de Rust y comprueba la salida exacta de tres programas PHP por CLI en ambos modos de arrays. Ejecútalo sin `--rust-tests` si solo necesitas las comprobaciones de CLI. [Verificación pública de R105](docs/r105-public-verification.md#español)

Para desarrollo incremental, ejecuta `CARGO_INCREMENTAL=1 cargo test --profile desarrollo --offline --locked` en `engine`. Usa `python3 tools/group_tests.py` para comprobar el inventario de pruebas de integración. Reproducir los resultados de PHPT, frameworks y rendimiento requiere el laboratorio externo con sus entradas y binarios de referencia fijados.

- [Código](engine/src) · [Pruebas](engine/tests) · [Ejemplos](engine/fixtures) · [Notas técnicas](docs/README.md)
- [Rendimiento histórico de R87](benchmark/INFORME.md#español) · [Protocolo de R87](benchmark/PROTOCOLO.md#español) · [Cargas PHP](benchmark)
- [Reglas del proyecto](REGLAS_DE_TRABAJO_PHP_RUST.md#español) · [Licencia MIT](LICENSE)

**Autor** — Victor Manuel Gutierrez Flores ([@esmeydub](https://github.com/esmeydub))

**Organización de desarrollo** — Albedrio System
