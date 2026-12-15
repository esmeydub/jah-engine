# Reglas de trabajo del motor PHP–Rust

## Arquitectura y código

1. Implementar en la arquitectura propia del motor y en Safe Rust. Conservar `#![forbid(unsafe_code)]`. Incorporar cero código de Zend y evitar traducciones de su implementación.
2. Usar PHP oficial 8.4.27 como referencia de comportamiento. Reproducir el contrato de PHP en sintaxis, bytes, orden de evaluación, coerciones, diagnósticos, efectos, identidad y referencias según lo que cambie.
3. Reutilizar los mecanismos del compilador, la VM y DataCore. Mantener propiedad, localidad y reutilización. Usar Mano Amiga para preparar o especializar trabajo cuando el beneficio se pueda demostrar. Predictor debe conservar la equivalencia determinista. Transformer puede proponer cambios y el motor los valida antes de decidir.
4. Implementar capacidades completas dentro del alcance acordado. Evitar atajos, placeholders, resultados simulados y ramas que detecten una prueba para hacerla pasar. Las dependencias nuevas, FFI y cambios de fronteras inseguras requieren decisión del propietario.

## Flujo de cada ronda

5. Identificar la candidata padre por su manifiesto de fuentes, el SHA-256 de la CLI Release y su informe PHPT. Trabajar en un staging nuevo y conservar intactos el padre, el árbol publicado y las pruebas oficiales.
6. Agrupar los PHPT por primer bloqueo y leer casos representativos. Elegir una capacidad compartida. Usar una cohorte fija para distinguir casos ganados, regresiones y casos que alcanzaron otro bloqueo. La corrida del catálogo completo confirma el total.
7. Integrar todos los cambios de la ronda antes de compilar. Cuando se trabaja en paralelo, asignar responsabilidades separadas y hacer que el coordinador compile una sola vez en Release y ejecute una sola tanda con esa CLI. En el laboratorio, tomar primero `parallel/.benchmark.lock` y después `results/.engine-update.lock`.
8. Compilar con Cargo `--offline --locked`, mantener el perfil Release del proyecto y usar `CARGO_NET_OFFLINE=true`, `CARGO_INCREMENTAL=0`, `LC_ALL=C` y `RUSTFLAGS='-Dunsafe-code -Dwarnings'` para la validación. En una ronda integrada, `cargo test --release --offline --locked --no-fail-fast` ejecuta la suite Rust y genera la CLI para los diferenciales y PHPT.

## Validación y cierre

9. Comparar los bytes de salida, stderr y el código de salida con PHP oficial. Ejecutar casos normales, negativos y de límite en ambos modos de arrays cuando corresponda. Conservar las PHPT aprobadas por identidad de caso. Registrar el primer bloqueo de las pendientes, incluido el estado del arnés.
10. Verificar los contratos de memoria afectados. Revisar propiedad y vida útil, alias, copia al escribir, raíces del GC, finalización, capacidad retenida, presupuestos y estado después de fallos. Medir el consumo por separado. RSS mide el pico residente del proceso.
11. Al volver a optimización, usar cargas equivalentes y salidas verificadas. Fijar antes el protocolo y los umbrales. Usar A/A para comprobar estabilidad y A/B para comparar con la candidata padre y con PHP oficial. Conservar todas las mediciones. En la fase actual se prioriza la compatibilidad y la aceptación de rendimiento queda pendiente.
12. Registrar en `ESTADO_CONTINUIDAD.md` la revisión padre, cambios, pruebas, ganadas, regresiones, bloqueos y SHA-256. Preservar fuentes, delta y evidencia, incluso si una ronda falla. Una candidata validada queda en staging. Publicar, instalar o desplegar requiere autorización explícita.

## Punto de partida fuera del laboratorio

El archivo de fuentes corresponde a R22. Desde la extracción limpia pasaron 1.580 pruebas Rust y 2 pruebas de compilación negativa. El informe del laboratorio registra 301 de 4.920 PHPT aprobadas en ambos modos y 310 casos pendientes del arnés. Para medir PHPT y rendimiento fuera del laboratorio se necesitan el catálogo fijado, el arnés y los binarios de referencia correspondientes.
