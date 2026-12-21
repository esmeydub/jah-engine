# JAH Engine

[English](#english) · [Español](#español) · [Technical notes / Notas técnicas](docs/README.md) · [MIT](LICENSE)

## English

JAH Engine is an experimental PHP runtime built in safe Rust. Its own compiler, virtual machine and interpreter run a subset of the PHP language. Albedrio System develops it independently. The project has no affiliation with, sponsorship from or endorsement by The PHP Group or Zend Technologies.

### Build and run

Use a current stable Rust toolchain with Cargo on Linux. The engine has no third-party Cargo dependencies. From the repository root, verify the 1,505 engine files and run a sample that prints `50000`.

```sh
sha256sum --quiet -c ENGINE.sha256
cargo build --manifest-path engine/Cargo.toml --release --offline --locked --bin php_rust
./engine/target/release/php_rust --php-fatal benchmark/funcion.php
```

### R87 results

| Check | Result |
|---|---:|
| PHP 8.4.27 PHPT cases passing in both array modes | **2,516 / 4,920 (51.14%)** |
| Normal exits / expected fatal errors | 1,590 / 926 |
| Cases gained / lost since R86 | 21 / 0 |
| Rust tests passed | 2,710 |
| Differential checks passed | 2,968 |

The denominator includes 310 cases awaiting test harness support. R85 introduced a resident worker. R86 improved method dispatch and class defaults. R87 adds 21 normal executions through numeric conversions, string offsets and object diagnostics. Use `--worker --php-fatal FILE` to reuse prepared code in RAM across sequential requests. Send `RUN` per request and `QUIT` to exit, each on its own line.

All five test applications loaded Composer, booted and returned `200 pong` for `GET /ping` in both array modes. The table shows median milliseconds for 24 fresh CLI processes per engine. Each process handled the request internally, including startup and compilation.

| Application | R86 | R87 | PHP 8.4.27 | R87 time vs. R86 | Peak RSS vs. R86 |
|---|---:|---:|---:|---:|---:|
| Laravel 12.77.0 | 89.12 | 88.44 | 47.15 | -0.77 % | +0.10 % |
| Symfony 7.4.27 | 26.45 | 25.72 | 19.16 | -2.75 % | -0.84 % |
| CodeIgniter 4.7.7 | 31.19 | 30.99 | 26.87 | -0.64 % | +1.93 % |
| Slim 4.16.2 | 10.32 | 10.23 | 9.76 | -0.86 % | +2.84 % |
| Flight 3.19.5 | 5.77 | 5.97 | 8.04 | +3.50 % | +4.48 % |

Symfony used an existing production cache. The CodeIgniter PHP baseline included `intl`. These results cover the tested paths only. PHP was faster on four of the five applications. Some small workloads also slowed down relative to R86.

### Tests and documentation

```sh
cd engine
export CARGO_NET_OFFLINE=true CARGO_INCREMENTAL=0 LC_ALL=C
export RUSTFLAGS='-Dunsafe-code -Dwarnings'
cargo test --release --offline --locked --no-fail-fast
```

For incremental development, run `CARGO_INCREMENTAL=1 cargo test --profile desarrollo --offline --locked` in `engine`. Use `python3 tools/group_tests.py` to verify the integration test inventory. Reproducing the PHPT and framework results requires the external laboratory, applications and reference binaries.

- [Source](engine/src) · [Tests](engine/tests) · [Fixtures](engine/fixtures) · [Technical notes](docs/README.md)
- [Benchmark results](benchmark/INFORME.md#english) · [Protocol](benchmark/PROTOCOLO.md#english) · [PHP workloads](benchmark)
- [Project rules](REGLAS_DE_TRABAJO_PHP_RUST.md#english) · [MIT license](LICENSE)

**Author** — Victor Manuel Gutierrez Flores ([@esmeydub](https://github.com/esmeydub))

**Development organization** — Albedrio System

---

## Español

JAH Engine es un motor experimental de PHP escrito en Rust seguro. Su compilador, máquina virtual e intérprete propios ejecutan un subconjunto del lenguaje PHP. Albedrio System lo desarrolla de forma independiente. El proyecto no está afiliado a The PHP Group ni a Zend Technologies y no cuenta con su patrocinio ni respaldo.

### Compilar y ejecutar

Usa una versión estable reciente de Rust con Cargo en Linux. El motor no requiere dependencias externas de Cargo. Desde la raíz del repositorio, verifica los 1.505 archivos del motor y ejecuta un ejemplo que imprime `50000`.

```sh
sha256sum --quiet -c ENGINE.sha256
cargo build --manifest-path engine/Cargo.toml --release --offline --locked --bin php_rust
./engine/target/release/php_rust --php-fatal benchmark/funcion.php
```

### Resultados de R87

| Comprobación | Resultado |
|---|---:|
| PHPT de PHP 8.4.27 aprobados en ambos modos de arrays | **2.516 / 4.920 (51,14 %)** |
| Salidas normales / errores fatales esperados | 1.590 / 926 |
| Casos ganados / perdidos desde R86 | 21 / 0 |
| Pruebas Rust aprobadas | 2.710 |
| Comparaciones diferenciales aprobadas | 2.968 |

El denominador incluye 310 casos pendientes de soporte en el arnés de pruebas. R85 incorporó un proceso residente. R86 mejoró las llamadas a métodos y los valores iniciales de las clases. R87 suma 21 ejecuciones normales mediante conversiones numéricas, índices de cadenas y diagnósticos de objetos. Usa `--worker --php-fatal ARCHIVO` para reutilizar código preparado en RAM entre peticiones secuenciales. Envía `RUN` por petición y `QUIT` para salir, cada uno en su propia línea.

Las cinco aplicaciones cargaron Composer, arrancaron y devolvieron `200 pong` para `GET /ping` en ambos modos de arrays. La tabla muestra las medianas en milisegundos de 24 procesos nuevos de CLI por motor. Cada proceso atendió la petición internamente, con el arranque y la compilación incluidos.

| Aplicación | R86 | R87 | PHP 8.4.27 | Tiempo de R87 frente a R86 | Pico RSS frente a R86 |
|---|---:|---:|---:|---:|---:|
| Laravel 12.77.0 | 89,12 | 88,44 | 47,15 | -0,77 % | +0,10 % |
| Symfony 7.4.27 | 26,45 | 25,72 | 19,16 | -2,75 % | -0,84 % |
| CodeIgniter 4.7.7 | 31,19 | 30,99 | 26,87 | -0,64 % | +1,93 % |
| Slim 4.16.2 | 10,32 | 10,23 | 9,76 | -0,86 % | +2,84 % |
| Flight 3.19.5 | 5,77 | 5,97 | 8,04 | +3,50 % | +4,48 % |

Symfony utilizó una caché de producción ya generada. La referencia de PHP para CodeIgniter incluyó `intl`. Los resultados cubren únicamente los recorridos probados. PHP fue más rápido en cuatro de las cinco aplicaciones. Algunas cargas pequeñas también tardaron más que en R86.

### Pruebas y documentación

```sh
cd engine
export CARGO_NET_OFFLINE=true CARGO_INCREMENTAL=0 LC_ALL=C
export RUSTFLAGS='-Dunsafe-code -Dwarnings'
cargo test --release --offline --locked --no-fail-fast
```

Para desarrollo incremental, ejecuta `CARGO_INCREMENTAL=1 cargo test --profile desarrollo --offline --locked` en `engine`. Usa `python3 tools/group_tests.py` para comprobar el inventario de pruebas de integración. Reproducir los resultados PHPT y de frameworks requiere el laboratorio externo, las aplicaciones y los binarios de referencia.

- [Código](engine/src) · [Pruebas](engine/tests) · [Ejemplos](engine/fixtures) · [Notas técnicas](docs/README.md)
- [Resultados de rendimiento](benchmark/INFORME.md#español) · [Protocolo](benchmark/PROTOCOLO.md#español) · [Cargas PHP](benchmark)
- [Reglas del proyecto](REGLAS_DE_TRABAJO_PHP_RUST.md#español) · [Licencia MIT](LICENSE)

**Autor** — Victor Manuel Gutierrez Flores ([@esmeydub](https://github.com/esmeydub))

**Organización de desarrollo** — Albedrio System
