# JAH Engine · Project rules / Reglas de trabajo

[English](#english) · [Español](#español) · [README](README.md)

## English

### Architecture and code

1. Work within the engine's own architecture in safe Rust. Keep `#![forbid(unsafe_code)]`. Do not import Zend code or translate its implementation.
2. Use official PHP 8.4.27 as the behavioral reference. Match syntax, exact bytes, evaluation order, coercions, diagnostics, side effects, identity and references where relevant to the change.
3. Reuse the compiler, VM and DataCore mechanisms. Preserve ownership, locality and reuse. Use Mano Amiga to prepare or specialize work when measurements justify it. Predictor must preserve deterministic behavior. Transformer may propose changes. The engine validates proposals before adopting them.
4. Complete features within the agreed scope. Avoid shortcuts, placeholders, simulated results and branches that recognize particular tests. New dependencies, FFI and changes to unsafe boundaries require the owner's decision.

### Revision workflow

5. Identify the parent using its source manifest, Release CLI SHA-256 and PHPT report. Use a fresh staging directory. Preserve the parent, published tree and official tests.
6. Group PHPT cases by the first blocker and read representative examples. Choose a capability shared by several cases. Track gains, regressions and changes of blocker in a fixed cohort. Confirm the total against the full catalog.
7. Integrate all changes before the official build. When working in parallel, assign separate responsibilities. The coordinator builds Release once and runs one official validation round with that CLI. In the laboratory acquire `parallel/.benchmark.lock` first, then `results/.engine-update.lock`.
8. Use Cargo `--offline --locked` with the project's Release profile. Validate with `CARGO_NET_OFFLINE=true`, `CARGO_INCREMENTAL=0`, `LC_ALL=C` and `RUSTFLAGS='-Dunsafe-code -Dwarnings'`. In an integrated round, `cargo test --release --offline --locked --no-fail-fast` runs the Rust suite and produces the CLI used for differential and PHPT checks. Add `--features transformer-lab` in the laboratory when validating Transformer and the tests that depend on it.

#### Fast development and infrastructure changes

- Before freezing the candidate, exploratory builds and tests may use a working copy with offline, locked Cargo. Use the `desarrollo` profile when available, `CARGO_INCREMENTAL=1`, a dedicated target directory and the same safety and warning settings. Reuse that cache only within the copy. Run individual cases or groups. Keep exploratory measurements and simulated changes separate from the official candidate. Observe the laboratory lock order.
- Maintain a verifiable inventory when grouping tests. Register each new integration file and confirm it runs exactly once. For a pure reorganization compare full identities with the parent, including compile-fail tests. Document additions and intentional changes. Investigate missing or ignored tests.
- For infrastructure work include every parent pass in the fixed cohort. Verify by case and mode and keep the full catalog. Report cold build, rebuild after a described change, test execution and validation times separately. Label historical baselines. Compare build alternatives in isolated copies before adoption.
- Rules 7–12 apply at sign-off. Start with a clean Release directory. Use that single build for all differential checks, PHPT and official comparisons. Partial and incremental results are for development only. If a frozen candidate fails, retain its evidence and correct the issue in another candidate.

### Compatibility strategy since R72

- **Parallel work.** When authorized, assign disjoint files by capability and name the integrator of shared changes. Coordinate laboratory access. The coordinator validates interactions and retains one official build per candidate.
- **Dependencies.** Prioritize shared capabilities using the first observed blocker, operations that occur together and cases expecting normal output. Inspect examples before choosing a design. Verify hypotheses based on lexical matches.
- **Automated analysis.** Record each case's identity, parent blocker, detected families and final transition. Separate ordinary gains, expected errors, per-mode losses and blocker changes. Avoid double-counting overlapping families. Partial progress does not count as a pass.
- **Fast iteration.** Reuse the local incremental cache and select families for exploration. Invalidate indexes when inputs, analyzer or reference change. Compare build tools in isolated copies with the official profile unchanged. Always execute final checks afresh.
- **Release planning.** Document the gap to the target and prioritize capabilities by remaining blockers and observed cost. Per-round targets are indicative. Preserve pass identities in each mode and report timings against the parent and official PHP, including unfavorable results.

### Three release measures since R77

Record all three measures with the same verified Release CLI in each round. Report them separately in the local report, including failures and changes from the parent.

1. **PHPT compatibility.** Keep the official denominator of 4,920 and the pass list by identity and mode. Separate normal exits from expected fatal errors. Document harness limitations. Report additional reproductions with auxiliary files separately from the official total.
2. **Frameworks.** Reuse the fixed Laravel, Symfony, CodeIgniter, Slim and Flight matrix, locked Composer versions and PHP 8.4.27 controls. Test dependency loading, startup and a GET request to `/ping` returning status 200 and body `pong` separately. Require exact output, expected exit status and empty stderr in both modes. Record the first blocker, compare with the parent and also run Flight without Composer. Keep external applications and dependencies outside the engine. Do not delegate execution to PHP or simulate frameworks or loaders.
3. **Execution speed.** Compare the candidate, its immediate parent and PHP 8.4.27 on the same machine under the established sampling protocol. Use A/A controls, medians and p95. Verify outputs and report unfavorable or inconclusive loads. Time applications only when they perform the same work correctly. Keep memory use, build times and execution times separate.

### Validation and sign-off

9. Compare output bytes, stderr and exit codes against official PHP. Where applicable, run normal, negative and boundary cases in both array modes. Preserve PHPT pass identities. Record the first blocker for pending cases, including harness status.
10. Check affected memory contracts. Review ownership and lifetimes, aliases, copy-on-write, GC roots, finalization, retained capacity, budgets and state after failure. Measure memory separately. Peak RSS measures the highest resident memory of the process.
11. For optimization use equivalent workloads and verified outputs. Set the protocol and thresholds in advance. Use A/A to assess stability and A/B to compare against the parent and official PHP. Retain all measurements. Compatibility remains the priority. Overall performance acceptance remains open.
12. Record the parent, changes, tests, gains, regressions, blockers and SHA-256 in `ESTADO_CONTINUIDAD.md`. Preserve sources, differences and evidence even when a round fails. Validated candidates stay in staging. Publication, installation and deployment require explicit authorization.

### Validation outside the laboratory

For public R105 verification, run `bash tools/verify-r105.sh --rust-tests` with stable Rust on Linux. It verifies the engine manifest before and after the public Rust suite and CLI checks in both array modes. The PHPT, framework and performance comparisons require the pinned inputs and reference binaries from the laboratory. [Public verification](docs/r105-public-verification.md#english)

---

## Español

### Arquitectura y código

1. Implementar en la arquitectura propia del motor y en Safe Rust. Conservar `#![forbid(unsafe_code)]`. Incorporar cero código de Zend y evitar traducciones de su implementación.
2. Usar PHP oficial 8.4.27 como referencia de comportamiento. Reproducir el contrato de PHP en sintaxis, bytes, orden de evaluación, coerciones, diagnósticos, efectos, identidad y referencias según lo que cambie.
3. Reutilizar los mecanismos del compilador, la VM y DataCore. Mantener propiedad, localidad y reutilización. Usar Mano Amiga para preparar o especializar trabajo cuando el beneficio se pueda demostrar. Predictor debe conservar la equivalencia determinista. Transformer puede proponer cambios y el motor los valida antes de decidir.
4. Implementar capacidades completas dentro del alcance acordado. Evitar atajos, placeholders, resultados simulados y ramas que detecten una prueba para hacerla pasar. Las dependencias nuevas, FFI y cambios de fronteras inseguras requieren decisión del propietario.

### Flujo de cada ronda

5. Identificar la candidata padre por su manifiesto de fuentes, el SHA-256 de la CLI Release y su informe PHPT. Trabajar en un staging nuevo y conservar intactos el padre, el árbol publicado y las pruebas oficiales.
6. Agrupar los PHPT por primer bloqueo y leer casos representativos. Elegir una capacidad compartida. Usar una cohorte fija para distinguir casos ganados, regresiones y casos que alcanzaron otro bloqueo. La corrida del catálogo completo confirma el total.
7. Integrar todos los cambios de la ronda antes de la compilación oficial. Cuando se trabaja en paralelo, asignar responsabilidades separadas y hacer que el coordinador compile una sola vez en Release y ejecute una sola tanda con esa CLI. En el laboratorio, tomar primero `parallel/.benchmark.lock` y después `results/.engine-update.lock`.
8. Compilar con Cargo `--offline --locked`, mantener el perfil Release del proyecto y usar `CARGO_NET_OFFLINE=true`, `CARGO_INCREMENTAL=0`, `LC_ALL=C` y `RUSTFLAGS='-Dunsafe-code -Dwarnings'` para la validación. En una ronda integrada, `cargo test --release --offline --locked --no-fail-fast` ejecuta la suite Rust y genera la CLI para los diferenciales y PHPT. En el laboratorio, agrega `--features transformer-lab` para validar Transformer y las pruebas que dependen de él.

#### Desarrollo rápido y cambios de infraestructura

- Antes de congelar la candidata se permiten compilaciones y pruebas exploratorias en una copia de trabajo con Cargo offline y locked. Usar el perfil desarrollo cuando esté disponible, CARGO_INCREMENTAL=1, directorio de artefactos propio y las mismas restricciones de seguridad y advertencias. Se puede reutilizar esa caché dentro de la copia y ejecutar grupos o casos concretos. Las mediciones exploratorias y los cambios simulados se aíslan de la candidata oficial. Respetar el orden de cerrojos del laboratorio.
- Mantener un inventario verificable al agrupar pruebas. Registrar cada archivo de integración nuevo en su grupo y comprobar que se ejecuta una sola vez. Para una reorganización pura, comparar las identidades completas contra el padre, incluidas las pruebas de compilación negativa. Documentar las altas y cualquier cambio intencional. Una prueba omitida o ignorada requiere investigación.
- En rondas de infraestructura la cohorte fija incluye todas las aprobaciones del padre. Verificar por caso y modo, conservar el catálogo completo y separar tiempos de construcción fría, recompilación tras un cambio descrito, ejecución de pruebas y validación. Indicar si la referencia es histórica. Comparar alternativas de compilación en copias aisladas antes de adoptarlas.
- Para el cierre rigen las reglas 7 a 12. Usar un directorio Release limpio y la CLI de esa única construcción para todos los diferenciales, PHPT y comparaciones oficiales. Los resultados parciales o incrementales son sólo de desarrollo. Si falla una candidata congelada, preservar su evidencia y corregir en otra.

### Estrategia de compatibilidad a partir de R72

- **Trabajo paralelo.** Cuando esté autorizado, asignar archivos disjuntos por capacidad y registrar quién integra los cambios compartidos. Coordinar el acceso al laboratorio. El coordinador valida las interacciones y conserva una sola construcción oficial por candidata.
- **Dependencias.** Priorizar capacidades compartidas según el primer bloqueo observado, las operaciones que coexisten en el código y los casos que esperan salida normal. Inspeccionar ejemplos antes de elegir el diseño. Una coincidencia léxica es una hipótesis que necesita comprobación.
- **Análisis automático.** Conservar por caso su identidad, bloqueo del padre, familias detectadas y transición final. Separar las ganancias normales de los errores esperados, las pérdidas por modo y los cambios de bloqueo. No sumar familias solapadas ni contabilizar avances parciales como PASS.
- **Iteración rápida.** Reutilizar la caché incremental local y seleccionar pruebas por familia para explorar. Invalidar índices cuando cambien entradas, analizador o referencia. Comparar herramientas de compilación en copias aisladas, sin cambiar el perfil oficial. Ningún resultado en caché sustituye las ejecuciones de cierre.
- **Plan de versiones.** Documentar la distancia al objetivo y priorizar el siguiente conjunto de capacidades según los bloqueos restantes y el coste observado. Los objetivos por ronda son orientativos. Conservar todas las aprobaciones por identidad y modo y comparar tiempos con el padre y PHP oficial, incluyendo las cargas desfavorables.

### Indicadores de cierre desde R77

Registrar los tres indicadores en cada ronda con la misma CLI Release verificada. Publicar los resultados por separado en el informe local, incluidos los fallos y los cambios frente al padre.

1. **Compatibilidad PHPT.** Mantener el denominador oficial de 4920 casos y la lista de aprobaciones por identidad y modo. Separar la ejecución normal de los errores fatales esperados. Documentar los límites del arnés. Las reproducciones complementarias con archivos auxiliares se informan aparte, sin incrementar el total oficial.
2. **Frameworks.** Reutilizar la matriz fijada de Laravel, Symfony, CodeIgniter, Slim y Flight con sus versiones de Composer y los controles de PHP 8.4.27. Verificar por separado la carga de dependencias, el arranque y una petición GET a /ping que devuelva 200 y el cuerpo pong. Exigir salida y estado esperados sin stderr en ambos modos. Registrar el primer bloqueo, comparar con el padre y repetir también Flight sin Composer. Mantener las aplicaciones y dependencias externas fuera del motor. No delegar la ejecución en PHP ni sustituir el framework o sus cargadores por simulaciones.
3. **Velocidad de ejecución.** Comparar la candidata, su padre inmediato y PHP 8.4.27 en el mismo equipo, con el protocolo previo de muestras, control A/A, medianas y p95. Validar la salida y publicar también cargas desfavorables o inconclusas. Medir el arranque de una aplicación solo cuando pueda ejecutar el mismo trabajo correctamente. Separar el consumo de memoria y los tiempos de compilación de los tiempos de ejecución.

### Validación y cierre

9. Comparar los bytes de salida, stderr y el código de salida con PHP oficial. Ejecutar casos normales, negativos y de límite en ambos modos de arrays cuando corresponda. Conservar las PHPT aprobadas por identidad de caso. Registrar el primer bloqueo de las pendientes, incluido el estado del arnés.
10. Verificar los contratos de memoria afectados. Revisar propiedad y vida útil, alias, copia al escribir, raíces del GC, finalización, capacidad retenida, presupuestos y estado después de fallos. Medir el consumo por separado. RSS mide el pico residente del proceso.
11. Al volver a optimización, usar cargas equivalentes y salidas verificadas. Fijar antes el protocolo y los umbrales. Usar A/A para comprobar estabilidad y A/B para comparar con la candidata padre y con PHP oficial. Conservar todas las mediciones. En la fase actual se prioriza la compatibilidad y la aceptación de rendimiento queda pendiente.
12. Registrar en `ESTADO_CONTINUIDAD.md` la revisión padre, cambios, pruebas, ganadas, regresiones, bloqueos y SHA-256. Preservar fuentes, delta y evidencia, incluso si una ronda falla. Una candidata validada queda en staging. Publicar, instalar o desplegar requiere autorización explícita.

### Validación fuera del laboratorio

Para verificar R105 fuera del laboratorio, ejecuta `bash tools/verify-r105.sh --rust-tests` con Rust estable en Linux. Comprueba el manifiesto del motor antes y después de la suite pública de Rust y las pruebas de CLI en ambos modos de arrays. Las comparaciones de PHPT, frameworks y rendimiento requieren las entradas y los binarios de referencia fijados en el laboratorio. [Verificación pública](docs/r105-public-verification.md#español)
