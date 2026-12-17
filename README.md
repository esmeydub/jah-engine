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

## Estado de R65

| Indicador | Resultado |
|---|---:|
| PHPT aprobados en ambos modos de arrays | 1.780 de 4.920 (36,18 %) |
| Ganancias frente a R64 | 41 |
| Aprobaciones de R64 perdidas | 0 |
| Pruebas Rust aprobadas | 2.267 |
| Comparaciones diferenciales aprobadas | 1.872 |

El porcentaje corresponde al catálogo Zend seleccionado de PHP 8.4.27 e incluye 310 casos pendientes del arnés. De las 41 nuevas aprobaciones, 20 terminaron normalmente y 21 reprodujeron errores fatales esperados. En ambos modos se verificaron la salida estándar, la salida de error y el código de retorno frente a PHP oficial.

R65 incorpora soporte parcial de `Fiber` para iniciar, suspender y reanudar funciones anónimas, entregar excepciones y recuperar el valor de retorno. Admite hasta ocho suspensiones lineales en una función sin parámetros ni capturas. Siguen pendientes la suspensión desde llamadas anidadas y la composición de varias fibras. También mejora la inspección de argumentos, los errores por argumentos faltantes y las propiedades de solo lectura de `Deprecated`.

## Contenido

- [Motor](engine/src), [pruebas](engine/tests), [casos de ejemplo](engine/fixtures) y [documentación técnica](engine/docs).
- [Comparación de velocidad y memoria](benchmark/INFORME.md) frente a R64 y PHP oficial, con [protocolo](benchmark/PROTOCOLO.md) y [cargas PHP](benchmark).
- [Reglas del proyecto](REGLAS_DE_TRABAJO_PHP_RUST.md).

El manifiesto cubre los 1.452 archivos del motor. Las herramientas de laboratorio requieren recursos externos, entre ellos el catálogo PHPT, el arnés y los binarios de referencia. Los resultados anteriores corresponden a la validación de R65 en el laboratorio.

## Autor y organización de desarrollo

- **Autor** — Victor Manuel Gutierrez Flores [@esmeydub](https://github.com/esmeydub)
- **Organización de desarrollo** — Albedrio System

## Licencia

Este proyecto se distribuye bajo la [licencia MIT](LICENSE).
