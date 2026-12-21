# R30 · Expresiones escalares en declaraciones

[English](../engine/docs/B36_R30_CONSTANT_EXPRESSIONS.md) · [Notas técnicas](README.md)

El análisis previo y el compilador comparten `compiler/constant_expression.rs`. Un cursor reconoce la sintaxis de la expresión escalar y deja el separador al llamador. Otro evalúa las ramas seleccionadas con las operaciones binarias, unarias y de verdad existentes y el decodificador de literales. Ambos usan las reglas de precedencia de `compiler/precedence.rs`, incluida la potencia asociativa a la derecha y las restricciones de las comparaciones y el ternario completo. Las ramas omitidas también deben tener sintaxis válida y solo pueden incluir operaciones admitidas.

El resultado es un `Value` escalar para parámetros predeterminados o metadatos de propiedades. Se conservan las instrucciones, la propiedad del heap y las dependencias existentes. El contador acumulado limita el trabajo del módulo a 16 × 1024 × 1024 unidades lógicas, además de los límites de cadena y fuente. Se rechazan expresiones activas que podrían fallar para conservar los diagnósticos. Quedan fuera la evaluación diferida de valores predeterminados y las constantes de usuario. El presupuesto lógico no mide la memoria física.

Los 23 contratos de `tests/constant_expression_contracts.rs` incluyen 17 ejemplos PHP independientes en `fixtures/r30`. El script `tools/validate_constant_expressions_r30.sh` comprueba salida, stderr y código de retorno contra PHP 8.4.27 en ambos modos. Las pruebas históricas de Rust y Python reemplazaron un rechazo obsoleto por el de una variable inválida. La validación Release, los PHPT, el rendimiento y la seguridad se comprueban por separado.

R30-C completó la migración de `function_contracts.rs` y `validate_functions.py` y añadió casos con argumentos omitidos y suministrados en ambos modos. Conservó los 23 contratos específicos y los mismos archivos de implementación y ejemplos que R30. El total previsto entonces era de 1.731 pruebas, incluidos los ejemplos compilados de documentación.
