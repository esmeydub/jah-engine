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

## Estado de R68

| Indicador | Resultado |
|---|---:|
| PHPT aprobados en ambos modos de arrays | 1.976 de 4.920 (40,16 %) |
| Ganancias frente a R67 | 124 |
| Aprobaciones de R67 perdidas | 0 |
| Pruebas Rust aprobadas | 2.311 |
| Comparaciones diferenciales aprobadas | 2.058 |

El catálogo Zend seleccionado de PHP 8.4.27 incluye 310 casos pendientes del arnés. Se conservaron las 1.852 aprobaciones de R67. De las 124 nuevas, 57 terminaron normalmente y 67 reprodujeron errores esperados. Las 248 ejecuciones coincidieron con PHP oficial en salida estándar, salida de error y código de retorno.

R67 añadió soporte para cambiar el receptor de los cierres, conservar sus capturas y respetar la visibilidad de las propiedades. R68 amplía las conversiones entre objetos y arrays, la evaluación de parámetros opcionales, las lecturas de propiedades por nombre calculado y las trazas de llamadas. La evaluación diferida se limita al último parámetro simple sin tipo de funciones con nombre.

En las mediciones locales, las llamadas anidadas tardaron un 11,26 % más que en R67 y el paso por referencia un 10,69 % más. Ambas cargas superaron el umbral de revisión del 10 %.

## Contenido

- [Motor](engine/src), [pruebas](engine/tests), [casos de ejemplo](engine/fixtures) y [documentación técnica](engine/docs).
- [Comparación de velocidad y memoria](benchmark/INFORME.md) frente a R67 y PHP oficial, con [protocolo](benchmark/PROTOCOLO.md) y [cargas PHP](benchmark).
- [Reglas del proyecto](REGLAS_DE_TRABAJO_PHP_RUST.md).

El manifiesto cubre los 1.458 archivos del motor. Las herramientas de laboratorio requieren recursos externos, entre ellos el catálogo PHPT, el arnés y los binarios de referencia. Los resultados anteriores corresponden a la validación de R68 en el laboratorio.

## Autor y organización de desarrollo

- **Autor** — Victor Manuel Gutierrez Flores [@esmeydub](https://github.com/esmeydub)
- **Organización de desarrollo** — Albedrio System

## Licencia

Este proyecto se distribuye bajo la [licencia MIT](LICENSE).
