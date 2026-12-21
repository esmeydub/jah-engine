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

## Estado de R80

| Indicador | Resultado |
|---|---:|
| PHPT aprobados en ambos modos de arrays | 2.488 de 4.920 (50,57 %) |
| Ejecuciones normales | 1.562 |
| Errores fatales esperados | 926 |
| Ganancias frente a R79 | 223 |
| Aprobaciones de R79 perdidas | 0 |
| Pruebas Rust aprobadas | 2.613 |
| Comparaciones diferenciales aprobadas | 2.768 |

La actualización desde R68 reúne las revisiones R69 a R80. Se conservaron los 2.265 PHPT aprobados en R79. Los 223 casos nuevos terminaron normalmente y coincidieron con PHP 8.4.27 en salida estándar, salida de error y código de retorno en ambos modos. El denominador incluye 310 casos pendientes del arnés.

R80 incorpora la suspensión y reanudación de generadores en el intérprete de unidades, incluida la delegación con `yield from`. También amplía el soporte de iteradores, referencias, enumeraciones, traits, reflexión y recolección de ciclos. Siguen pendientes algunas expresiones anidadas con `yield`, generadores por referencia y casos de cierre excepcional.

### Aplicaciones probadas

| Aplicación | Composer | Arranque | GET /ping con 200 pong |
|---|---|---|---|
| flight v3.19.5 | Sí | Sí | Sí |
| slim 4.16.2 | Sí | Sí | Sí |
| codeigniter v4.7.7 | Sí | Sí | Sí |
| laravel v12.77.0 | Sí | Sí | Sí |
| symfony v7.4.27 | Sí | Sí | Sí |

Las cinco aplicaciones cargaron Composer, arrancaron y procesaron una petición dentro de la CLI en los dos modos. Laravel y Symfony completaron por primera vez las tres etapas en R80. Symfony usó la caché de producción ya generada. Las pruebas cubren estos recorridos concretos y no acreditan compatibilidad completa con los frameworks.

Las ocho cargas pequeñas tuvieron una mediana menor que PHP en el equipo de prueba. En las peticiones de aplicación, PHP fue más rápido en cuatro de las cinco. Frente a R79, el tiempo mediano subió un 6,5 % en Flight, un 6,6 % en Slim y un 15,2 % en CodeIgniter.

## Contenido

- [Motor](engine/src), [pruebas](engine/tests), [casos de ejemplo](engine/fixtures) y [documentación técnica](engine/docs).
- [Comparación de velocidad y memoria](benchmark/INFORME.md) frente a R79 y PHP oficial, con [protocolo](benchmark/PROTOCOLO.md) y [cargas PHP](benchmark).
- [Reglas del proyecto](REGLAS_DE_TRABAJO_PHP_RUST.md).

El manifiesto cubre los 1.492 archivos del motor. Las herramientas de laboratorio requieren recursos externos, entre ellos el catálogo PHPT, el arnés y los binarios de referencia. Los resultados anteriores corresponden a la validación de R80 en el laboratorio.

## Autor y organización de desarrollo

- **Autor** — Victor Manuel Gutierrez Flores [@esmeydub](https://github.com/esmeydub)
- **Organización de desarrollo** — Albedrio System

## Licencia

Este proyecto se distribuye bajo la [licencia MIT](LICENSE).
