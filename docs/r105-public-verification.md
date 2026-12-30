# R105 · Public verification / Verificación pública

[English](#english) · [Español](#español)

## English

On December 29, 2026, an independent reviewer built the R105 CLI in Release on Debian 13 x86-64 with Rust and Cargo 1.101.0. Cargo used the lockfile offline, with unsafe Rust and compiler warnings denied. All 1,617 entries in `ENGINE.sha256` matched before and after the build. The function example and both PHP/HTML templates produced byte-identical expected stdout in both array modes (six checks). The build took 5 min 25 s in that environment. [Original public R105 snapshot](https://github.com/esmeydub/jah-engine/tree/9318a669e1923900514f48542231936d20e37e61)

The original snapshot's default `cargo test` tried to compile the external Transformer module, which was absent from the public checkout. The correction makes that module and its dependent tests opt-in through `transformer-lab`. The default public Rust suite runs from the checkout. The feature requires access to the external laboratory.

Run either command from the repository root with stable Rust, Cargo, Bash and GNU Coreutils on Linux.

```bash
bash tools/verify-r105.sh
bash tools/verify-r105.sh --rust-tests
```

Both commands use a temporary build directory, verify the engine manifest before and after the build, and check exit status, stdout and stderr for each CLI example in both array modes. The second command also runs the public Rust suite in Release. The executable SHA-256 identifies that particular build. It can vary with the toolchain and build environment.

In a separate run with Rust and Cargo 1.99.0, the original public commit and the corrected checkout each passed the six CLI checks. The corrected checkout also passed 2,765 public Rust tests in Release. With `transformer-lab` enabled in a laboratory copy, 2,781 Rust tests passed in Release.

The independent review covered the CLI. The 3,446 of 4,920 PHPT passes, 2,781 Rust tests, 72 framework checks and CLI performance comparisons are results from the maintainer's laboratory. [R105 laboratory report](r105-php-compatibility.md#english)

## Español

El 29 de diciembre de 2026, una persona revisora independiente compiló la CLI de R105 en Release en Debian 13 x86-64 con Rust y Cargo 1.101.0. Cargo usó el lockfile sin red y la compilación rechazó código Rust `unsafe` y advertencias. Las 1.617 entradas de `ENGINE.sha256` coincidieron antes y después de la compilación. El ejemplo de funciones y las dos plantillas PHP/HTML produjeron la salida estándar esperada byte a byte en ambos modos de arrays (seis comprobaciones). La compilación tardó 5 min 25 s en ese entorno. [Corte público original de R105](https://github.com/esmeydub/jah-engine/tree/9318a669e1923900514f48542231936d20e37e61)

El `cargo test` predeterminado del corte original intentaba compilar el módulo externo de Transformer, ausente en la copia pública. Con la corrección, ese módulo y sus pruebas dependientes se habilitan mediante la opción explícita `transformer-lab`. La suite pública de Rust se ejecuta desde la copia del repositorio. La opción requiere acceso al laboratorio externo.

Ejecuta cualquiera de estos comandos desde la raíz del repositorio con Rust estable, Cargo, Bash y GNU Coreutils en Linux.

```bash
bash tools/verify-r105.sh
bash tools/verify-r105.sh --rust-tests
```

Ambos comandos usan un directorio temporal, verifican el manifiesto del motor antes y después de compilar y comprueban el estado de salida, stdout y stderr de cada ejemplo de CLI en ambos modos de arrays. El segundo comando también ejecuta la suite pública de Rust en Release. El SHA-256 del ejecutable identifica esa compilación concreta. Puede variar con la cadena de herramientas y el entorno.

En una ejecución aparte con Rust y Cargo 1.99.0, el commit público original y la copia corregida superaron las seis comprobaciones de CLI. La copia corregida también superó 2.765 pruebas públicas de Rust en Release. Con `transformer-lab` habilitado en una copia de laboratorio, pasaron 2.781 pruebas de Rust en Release.

La revisión independiente abarcó la CLI. Los 3.446 de 4.920 PHPT aprobados, las 2.781 pruebas de Rust, las 72 comprobaciones de frameworks y las comparaciones de rendimiento de la CLI son resultados del laboratorio del mantenedor. [Informe de laboratorio de R105](r105-php-compatibility.md#español)
