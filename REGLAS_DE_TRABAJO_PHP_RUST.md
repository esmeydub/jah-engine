# Reglas de trabajo del motor PHP–Rust

## Arquitectura y código

1. Implementar en la arquitectura propia del motor y en Safe Rust. Conservar `#![forbid(unsafe_code)]`. Incorporar cero código de Zend y evitar traducciones de su implementación.
2. Usar PHP oficial 8.4.27 como referencia de comportamiento. Reproducir el contrato de PHP en sintaxis, bytes, orden de evaluación, coerciones, diagnósticos, efectos, identidad y referencias según lo que cambie.
3. Reutilizar los mecanismos del compilador, la VM y DataCore. Mantener propiedad, localidad y reutilización. Usar Mano Amiga para preparar o especializar trabajo cuando el beneficio se pueda demostrar. Predictor debe conservar la equivalencia determinista. Transformer puede proponer cambios y el motor los valida antes de decidir.
4. Implementar capacidades completas dentro del alcance acordado. Evitar atajos, placeholders, resultados simulados y ramas que detecten una prueba para hacerla pasar. Las dependencias nuevas, FFI y cambios de fronteras inseguras requieren decisión del propietario.

## Flujo de cada ronda

5. Identificar la candidata padre por su manifiesto de fuentes, el SHA-256 de la CLI Release y su informe PHPT. Trabajar en un staging nuevo y conservar intactos el padre, el árbol publicado y las pruebas oficiales.
6. Agrupar los PHPT por primer bloqueo y leer casos representativos. Elegir una capacidad compartida. Usar una cohorte fija para distinguir casos ganados, regresiones y casos que alcanzaron otro bloqueo. La corrida del catálogo completo confirma el total.
7. Integrar todos los cambios de la ronda antes de la compilación oficial. Cuando se trabaja en paralelo, asignar responsabilidades separadas y hacer que el coordinador compile una sola vez en Release y ejecute una sola tanda con esa CLI. En el laboratorio, tomar primero `parallel/.benchmark.lock` y después `results/.engine-update.lock`.
8. Compilar con Cargo `--offline --locked`, mantener el perfil Release del proyecto y usar `CARGO_NET_OFFLINE=true`, `CARGO_INCREMENTAL=0`, `LC_ALL=C` y `RUSTFLAGS='-Dunsafe-code -Dwarnings'` para la validación. En una ronda integrada, `cargo test --release --offline --locked --no-fail-fast` ejecuta la suite Rust y genera la CLI para los diferenciales y PHPT.

### Desarrollo rápido y cambios de infraestructura

- Antes de congelar la candidata se permiten compilaciones y pruebas exploratorias en una copia de trabajo con Cargo offline y locked. Usar el perfil desarrollo cuando esté disponible, CARGO_INCREMENTAL=1, directorio de artefactos propio y las mismas restricciones de seguridad y advertencias. Se puede reutilizar esa caché dentro de la copia y ejecutar grupos o casos concretos. Las mediciones exploratorias y los cambios simulados se aíslan de la candidata oficial. Respetar el orden de cerrojos del laboratorio.
- Mantener un inventario verificable al agrupar pruebas. Registrar cada archivo de integración nuevo en su grupo y comprobar que se ejecuta una sola vez. Para una reorganización pura, comparar las identidades completas contra el padre, incluidas las pruebas de compilación negativa. Documentar las altas y cualquier cambio intencional. Una prueba omitida o ignorada requiere investigación.
- En rondas de infraestructura la cohorte fija incluye todas las aprobaciones del padre. Verificar por caso y modo, conservar el catálogo completo y separar tiempos de construcción fría, recompilación tras un cambio descrito, ejecución de pruebas y validación. Indicar si la referencia es histórica. Comparar alternativas de compilación en copias aisladas antes de adoptarlas.
- Para el cierre rigen las reglas 7 a 12. Usar un directorio Release limpio y la CLI de esa única construcción para todos los diferenciales, PHPT y comparaciones oficiales. Los resultados parciales o incrementales son sólo de desarrollo. Si falla una candidata congelada, preservar su evidencia y corregir en otra.

## Estrategia de compatibilidad a partir de R72

- **Trabajo paralelo.** Cuando esté autorizado, asignar archivos disjuntos por capacidad y registrar quién integra los cambios compartidos. Coordinar el acceso al laboratorio. El coordinador valida las interacciones y conserva una sola construcción oficial por candidata.
- **Dependencias.** Priorizar capacidades compartidas según el primer bloqueo observado, las operaciones que coexisten en el código y los casos que esperan salida normal. Inspeccionar ejemplos antes de elegir el diseño. Una coincidencia léxica es una hipótesis que necesita comprobación.
- **Análisis automático.** Conservar por caso su identidad, bloqueo del padre, familias detectadas y transición final. Separar las ganancias normales de los errores esperados, las pérdidas por modo y los cambios de bloqueo. No sumar familias solapadas ni contabilizar avances parciales como PASS.
- **Iteración rápida.** Reutilizar la caché incremental local y seleccionar pruebas por familia para explorar. Invalidar índices cuando cambien entradas, analizador o referencia. Comparar herramientas de compilación en copias aisladas, sin cambiar el perfil oficial. Ningún resultado en caché sustituye las ejecuciones de cierre.
- **Plan de versiones.** Documentar la distancia al objetivo y priorizar el siguiente conjunto de capacidades según los bloqueos restantes y el coste observado. Los objetivos por ronda son orientativos. Conservar todas las aprobaciones por identidad y modo y comparar tiempos con el padre y PHP oficial, incluyendo las cargas desfavorables.

## Indicadores de cierre desde R77

Registrar los tres indicadores en cada ronda con la misma CLI Release verificada. Publicar los resultados por separado en el informe local, incluidos los fallos y los cambios frente al padre.

1. **Compatibilidad PHPT.** Mantener el denominador oficial de 4920 casos y la lista de aprobaciones por identidad y modo. Separar la ejecución normal de los errores fatales esperados. Documentar los límites del arnés. Las reproducciones complementarias con archivos auxiliares se informan aparte, sin incrementar el total oficial.
2. **Frameworks.** Reutilizar la matriz fijada de Laravel, Symfony, CodeIgniter, Slim y Flight con sus versiones de Composer y los controles de PHP 8.4.27. Verificar por separado la carga de dependencias, el arranque y una petición GET a /ping que devuelva 200 y el cuerpo pong. Exigir salida y estado esperados sin stderr en ambos modos. Registrar el primer bloqueo, comparar con el padre y repetir también Flight sin Composer. Mantener las aplicaciones y dependencias externas fuera del motor. No delegar la ejecución en PHP ni sustituir el framework o sus cargadores por simulaciones.
3. **Velocidad de ejecución.** Comparar la candidata, su padre inmediato y PHP 8.4.27 en el mismo equipo, con el protocolo previo de muestras, control A/A, medianas y p95. Validar la salida y publicar también cargas desfavorables o inconclusas. Medir el arranque de una aplicación solo cuando pueda ejecutar el mismo trabajo correctamente. Separar el consumo de memoria y los tiempos de compilación de los tiempos de ejecución.

## Validación y cierre

9. Comparar los bytes de salida, stderr y el código de salida con PHP oficial. Ejecutar casos normales, negativos y de límite en ambos modos de arrays cuando corresponda. Conservar las PHPT aprobadas por identidad de caso. Registrar el primer bloqueo de las pendientes, incluido el estado del arnés.
10. Verificar los contratos de memoria afectados. Revisar propiedad y vida útil, alias, copia al escribir, raíces del GC, finalización, capacidad retenida, presupuestos y estado después de fallos. Medir el consumo por separado. RSS mide el pico residente del proceso.
11. Al volver a optimización, usar cargas equivalentes y salidas verificadas. Fijar antes el protocolo y los umbrales. Usar A/A para comprobar estabilidad y A/B para comparar con la candidata padre y con PHP oficial. Conservar todas las mediciones. En la fase actual se prioriza la compatibilidad y la aceptación de rendimiento queda pendiente.
12. Registrar en `ESTADO_CONTINUIDAD.md` la revisión padre, cambios, pruebas, ganadas, regresiones, bloqueos y SHA-256. Preservar fuentes, delta y evidencia, incluso si una ronda falla. Una candidata validada queda en staging. Publicar, instalar o desplegar requiere autorización explícita.

## Validación fuera del laboratorio

El manifiesto de R80 cubre el motor y sus pruebas. Los comandos de compilación y pruebas se encuentran en el [README](README.md). Para repetir la comparación PHPT y las mediciones de velocidad se necesitan además el catálogo fijado, el arnés y los binarios de referencia del laboratorio.
