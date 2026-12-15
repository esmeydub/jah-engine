# B36 R28 - Navegacion nullsafe

Candidata de desarrollo sobre R27. Base confirmada 368/4920 PHPT, 12 ganadas y ninguna perdida respecto a R26. El alcance se eligio por su relacion con objetos y control de flujo, no por una estimacion cuantificada de ganancias PHPT.

## Implementacion

- Lexer nativo para ?->; acceso a propiedades y llamadas de metodos dentro del dominio existente. Salto de la cadena completa al encontrar un receptor null, sin evaluar argumentos, claves ni accesos posteriores. Se conserva la cadena pendiente a traves de parentesis transparentes.
- Cada cadena produce un registro de resultado normal o null. NullsafeCheck prueba nulidad, no truthiness, y valida operandos aun en IR inalcanzable. No se introduce un valor centinela ni se reescribe el PHP fuente.
- Integracion de isset, empty y ?? con las lecturas silenciosas existentes; cadenas anidadas independientes, orden de evaluacion y alias ordinarios conservados. Destinos de escritura y referencias nullsafe se rechazan.
- Diagnosticos PHP para lectura ordinaria de propiedades ausentes y receptores escalares en el perfil de diagnosticos; la API estricta conserva sus errores. Se conservan las restricciones de visibilidad, identidad y dominios de metodos del padre.
- Sin dependencias Cargo nuevas, unsafe ni FFI. Verificadores de IR y analisis de temporales y dominios actualizados para la nueva instruccion. Sin rediseño de DataCore.

## Validacion y limites

17 programas ejecutados en PHP 8.4.24 como oraculo preliminar; 21 contratos Rust preparados. Se requieren 1683 pruebas incluyendo doctests y 152 diferenciales acumulados (34 nuevos) contra PHP 8.4.27 en ambos modos. La puerta PHPT exige conservar las 368 aprobaciones de R27 y la identidad del protocolo y catalogo. No hay compilacion Rust local: toolchain no disponible. No se declaran ganancias PHPT sin medirlas.

Quedan fuera del dominio la resolucion dinamica general de miembros o callables, las cadenas con acceso estatico ::, metodos fuera de los contratos del padre y la reproduccion exhaustiva de diagnosticos complejos. Se mantienen los rechazos de llamadas que el compilador no puede resolver, incluso si un receptor podria ser null. La ampliacion de diagnosticos ordinarios de propiedades requiere la puerta de regresion completa. Rendimiento, memoria integral y seguridad integral pendientes. PUBLICATION: HELD.
