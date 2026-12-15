# B36 R26 - Desestructuracion por valor

Candidata de desarrollo preparada sobre R25, sin compilacion Rust local. R25 confirmo 335/4920 PHPT en ambos modos, 18 ganadas, 0 perdidas y 1626 pruebas incluyendo doctests. El catalogo registra 52 PHPT distintas con list como primer bloqueo; no es una prediccion de ganancias.

## Alcance

- list() y [] en asignaciones por valor: posicionales, huecos, claves explicitas, anidamiento de la misma sintaxis, coma final, variables, propiedades y destinos de dimension admitidos. Asignacion como expresion y encadenamiento.
- foreach por valor con patrones, incluida la publicacion de la clave despues de las asignaciones del patron.
- Nueva instruccion DestructureGet: consulta de tabla, claves normalizadas por el mecanismo existente, null para fuentes escalares, diagnostico de clave ausente en modo PHP. La API estricta conserva su rechazo de claves ausentes. Verificacion de operandos incluso en IR inalcanzable.
- RHS evaluado una vez y conservado mediante la copia logica COW existente. Evaluacion de claves y destinos en orden; registros temporales retirados tras su consumo. No se crea un segundo almacen de datos ni se introducen dependencias Cargo.
- Limites de escaneo acumulado, profundidad, slots, instrucciones y trabajo de claves binarias. Se conserva el inventario de accesos del analisis de temporales. La nueva instruccion queda fuera de los dominios cerrados de referencias a elementos y de metodos escalares.

## Validacion

13 fixtures positivos ejecutados en PHP 8.4.24; 18 contratos Rust nuevos preparados, incluidos diagnosticos, rechazo, limites y verificacion IR. Se requieren 1644 pruebas Rust incluyendo doctests, 90 diferenciales acumulados en PHP 8.4.27 y el catalogo PHPT contra R25. El rendimiento del escaneo adicional no ha sido medido.

Pendientes: patrones por referencia, claves de tipo flotante, ArrayAccess, ampliacion del dominio cerrado de referencias y metodos, diagnosticos fatales completos de sintaxis y objetos. No se garantiza equivalencia de todas las ubicaciones de diagnosticos hasta la validacion. Las constantes de usuario, define, constantes de clase, visibilidad, traits e interfaces permanecen pendientes. Rendimiento y seguridad integral pendientes. PUBLICATION: HELD.
