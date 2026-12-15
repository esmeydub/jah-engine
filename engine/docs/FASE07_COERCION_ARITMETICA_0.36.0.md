# Fase 07 — Coerción aritmética escalar, 0.36.0

Base publicada: 0.35.0, results/phase07-string-comparison.2bdm6Z0f.

## Alcance

`+`, `-`, `*`, `/`, `**` binarios, signos unarios `+`/`-` y las asignaciones compuestas ya admitidas para esos operadores. Enteros y flotantes conservan las operaciones originales, `bool` se convierte a 0/1, `null` a 0, y las cadenas ASCII decimales completas se clasifican con `numeric_string::classify` (validado en 0.35.0). No se cambia el valor original, no se convierte la cadena a UTF-8 asignando una copia y no se añade dependencia al crate. El límite individual de bytes se comprueba antes de la clasificación. Las conversiones se realizan fuera de la ruta de enteros especializada. La semántica numérica existente conserva promociones comprobadas, división exacta, división por cero y potencia acotada. Cero con exponente negativo se sigue rechazando hasta implementar diagnósticos de PHP.

Los operadores `IncrementNumeric` y `DecrementNumeric` separan la semántica experimental previa de `++`/`--` de las operaciones `+`/`-` y sus asignaciones. La forma IR conserva los operandos numéricos; la ruta especializada conserva la suma entera comprobada y envía los demás casos al mismo evaluador. No admitir por accidente incrementos de booleanos, null, cadenas alfanuméricas ni cadenas numéricas: son un dominio pendiente de PHP, no errores universales de PHP.

## Exclusiones

Cadenas con prefijo numérico y sufijo no numérico (PHP requiere emitir E_WARNING), cadenas no numéricas, coerción general de módulo y bits, conversión a texto de flotantes, unión de arreglos, operadores de incremento/decremento fuera de su subconjunto numérico, asignaciones como expresiones y defaults de expresiones. Sin presupuesto global de bytes acumulados: cada entrada se limita, pero una secuencia repetida de clasificaciones puede consumir trabajo proporcional a sus longitudes. No es un sandbox ni prueba de paridad completa. Los límites del clasificador de 0.35.0 y las diferencias de redondeo de plataforma siguen aplicando.

## Validación

500 casos positivos independientes (matriz de valores escalares, tipos, signos, bordes, efectos y alias) en ambos modos de arreglos; 24 rechazos por modo. Ocho antiguos casos negativos pasan a positivos, conservando su cobertura y las demás restricciones. Diez contratos Rust adicionales. Seis cargas de referencia, 126 observaciones descriptivas de proceso. Se mantienen sin cambio ambos instrumentos FIXED_BATCH_V1 y EXCLUSIVE_FIXED_BATCH_V1, la validación histórica y todos los criterios obligatorios, incluidos los dos informes de rechazo de 0.34.0. Publicación solo después de validar en laboratorio contra PHP oficial 8.4.27. En preparación se usó PHP 8.4.24 como oráculo auxiliar; la compilación Rust y las mediciones locales no se ejecutaron en este entorno.

Referencia de reglas: https://www.php.net/manual/es/language.types.numeric-strings.php y https://www.php.net/manual/es/language.types.type-juggling.php .
