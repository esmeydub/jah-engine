# R43 — Funciones flecha e integración al runtime Closure

## Identidad
- Padre de fuentes: R42 `staging/B36-R42.Sge2EuIs` (registro de instalación recibido).
- Ancestro compilado: R38 `staging/B36-R38.PwrFvCQ8` (621/4.920 PHPT, sin pérdidas reportadas).
- R39–R42 solo contienen fuentes preparadas y **no** están compiladas ni funcionalmente validadas.

## Código construido
- Token léxico independiente `Fn` para `fn`, sin confundirlo con el operador `=>`.
- Nuevo frontend `arrow_function` que compila parámetros simples y un cuerpo de expresión al IR `CreateClosure` existente.
- Captura léxica implícita por valor de las variables **ya declaradas** en el ámbito exterior, conservando el valor vigente al crear la Closure.
- Sombreado correcto: un parámetro de la función flecha tiene precedencia sobre una variable con el mismo nombre en el ámbito exterior.
- Frames y snapshot de capturas de R42 reutilizados, sin una segunda representación de heap o de GC.
- Soporte de `static fn` y `static function` de ámbito global, sin `$this`.
- Nuevo contrato Rust de 9 pruebas, ejecutable en dos modos de arrays, y cinco fixtures PHP con expectativas auxiliares obtenidas desde PHP 8.4.24.

## Fronteras pendientes
- No se implementan closures anidadas dentro de la expresión flecha, captura transitiva de ámbitos anidados, `$this`, `Closure::bind`, variádicos, parámetros por referencia, argumentos default, parámetros/retornos tipados ni ámbito de método/clase.
- El token `fn` queda reservado como keyword. Las variables léxicas no existentes se rechazan explícitamente hasta modelar sus warnings/construcción PHP; no se inventan valores `null` silenciosamente.
- R43 conserva los PHPT oficiales intactos. Un resultado de fixture bajo PHP 8.4.24 NO acredita equivalencia a PHP 8.4.27.
- No se han ejecutado Cargo, pruebas Rust, diferenciales ni PHPT de la candidata. No se asegura compilación ni ausencia de regresiones, ni métricas de seguridad/memoria/rendimiento.
- El instalador solo prepara staging de fuentes; no instala binarios, no sustituye el PHP del sistema y no publica el motor.

## Próximo trabajo arquitectónico
- Reconocer ámbitos de método y vinculación léxica de `$this` con identidad y GC.
- Captura transitiva y anidada de arrow/Closure.
- Tipado completo de parámetros y retorno, enlace/desenlace de aliases.
- Ejecutar una única tanda Release integrada cuando se decida cerrar el subsistema funcional y resolver los errores reales de compilación.
