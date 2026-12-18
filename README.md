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

Para una comprobación incremental durante el desarrollo se puede ejecutar `CARGO_INCREMENTAL=1 cargo test --profile desarrollo --offline --locked` desde `engine`. El comando `python3 tools/group_tests.py` comprueba la agrupación de las pruebas de integración.

## Estado de R66

| Indicador | Resultado |
|---|---:|
| PHPT aprobados en ambos modos de arrays | 1.830 de 4.920 (37,20 %) |
| Ganancias frente a R65 | 50 |
| Aprobaciones de R65 perdidas | 0 |
| Pruebas Rust aprobadas | 2.286 |
| Comparaciones diferenciales aprobadas | 1.928 |

El porcentaje corresponde al catálogo Zend seleccionado de PHP 8.4.27 e incluye 310 casos pendientes del arnés. De las 50 nuevas aprobaciones, 46 terminaron normalmente y cuatro reprodujeron errores fatales esperados. En ambos modos se verificaron la salida estándar, la salida de error y el código de retorno frente a PHP oficial.

R66 incorpora el operador `@` y restaura el nivel de avisos al terminar la expresión o salir por excepción. También amplía el acceso a propiedades mediante `__get`, `__set`, `__isset` y `__unset`, y añade soporte parcial de `ArrayAccess`. La nueva ruta de acceso requiere una clase de receptor conocida y claves simples. Quedan pendientes la herencia general y las referencias devueltas por `offsetGet`.

## Contenido

- [Motor](engine/src), [pruebas](engine/tests), [casos de ejemplo](engine/fixtures) y [documentación técnica](engine/docs).
- [Comparación de velocidad y memoria](benchmark/INFORME.md) frente a R65 y PHP oficial, con [protocolo](benchmark/PROTOCOLO.md) y [cargas PHP](benchmark).
- [Reglas del proyecto](REGLAS_DE_TRABAJO_PHP_RUST.md).

El manifiesto cubre los 1.454 archivos del motor. Las herramientas de laboratorio requieren recursos externos, entre ellos el catálogo PHPT, el arnés y los binarios de referencia. Los resultados anteriores corresponden a la validación de R66 en el laboratorio.

## Autor y organización de desarrollo

- **Autor** — Victor Manuel Gutierrez Flores [@esmeydub](https://github.com/esmeydub)
- **Organización de desarrollo** — Albedrio System

## Licencia

Este proyecto se distribuye bajo la [licencia MIT](LICENSE).
