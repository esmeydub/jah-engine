# JAH Engine

JAH Engine es un motor experimental escrito en Rust seguro. Ejecuta un subconjunto del lenguaje PHP con un compilador y una máquina virtual propios.

## Aviso de independencia

Albedrio System desarrolla JAH Engine de forma independiente. El proyecto no está afiliado a The PHP Group ni a Zend Technologies y no cuenta con su patrocinio ni respaldo. Se utiliza PHP 8.4.27 como referencia para las pruebas de compatibilidad.

## Compilar y ejecutar

Se necesitan Cargo y Rust con soporte para la edición 2021. El motor no requiere dependencias externas de Cargo. Desde la raíz del repositorio se puede verificar el código y ejecutar la carga de ejemplo en Linux.

```sh
sha256sum -c ENGINE.sha256
cargo build --manifest-path engine/Cargo.toml --release --offline --locked --bin php_rust
./engine/target/release/php_rust --php-fatal benchmark/funcion.php
```

La salida esperada es `50000`.

## Pruebas

```sh
cd engine
export CARGO_NET_OFFLINE=true CARGO_INCREMENTAL=0 LC_ALL=C
export RUSTFLAGS='-Dunsafe-code -Dwarnings'
cargo test --release --offline --locked --no-fail-fast
```

## Estado de R53C2

| Indicador | Resultado |
|---|---:|
| PHPT aprobados en ambos modos de arrays | 1,228 de 4,920 (24.96 %) |
| Ganancias frente a R52C2 | 107 |
| Pruebas previamente aprobadas que se perdieron | 0 |
| Pruebas Rust aprobadas | 2,164 |
| Comparaciones diferenciales aprobadas | 1,266 |

De las 107 ganancias, 92 terminaron con salida normal y 15 reprodujeron diagnósticos fatales. El porcentaje se refiere al catálogo Zend seleccionado de PHP 8.4.27 e incluye 310 casos pendientes del arnés. La compatibilidad con el lenguaje sigue siendo parcial.

Esta revisión amplía el soporte de traits, constantes, enums, promoción de propiedades, saltos y operaciones de arrays. Entre los límites pendientes están los generadores, los métodos mágicos y las funciones internas.

## Contenido

- [Motor](engine/src), [pruebas](engine/tests), [casos de ejemplo](engine/fixtures) y [documentación técnica](engine/docs).
- [Comparación de velocidad y memoria](benchmark/INFORME.md) frente a R52C2 y PHP oficial, con [protocolo](benchmark/PROTOCOLO.md) y [cargas PHP](benchmark). La columna R53 identifica R53C2.
- [Reglas del proyecto](REGLAS_DE_TRABAJO_PHP_RUST.md).

El manifiesto cubre los 1,418 archivos del motor. Las herramientas de laboratorio requieren recursos externos, entre ellos el catálogo PHPT, el arnés y los binarios de referencia. Los resultados anteriores corresponden a la validación de R53C2 en el laboratorio.

## Autor y organización de desarrollo

- **Autor** — Victor Manuel Gutierrez Flores [@esmeydub](https://github.com/esmeydub)
- **Organización de desarrollo** — Albedrio System

## Licencia

Este proyecto se distribuye bajo la [licencia MIT](LICENSE).
