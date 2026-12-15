# B36 R29 - Sintaxis alternativa de control y plantillas

Candidata de desarrollo sobre R28. Base confirmada 376/4920 PHPT, 8 ganadas y ninguna perdida respecto a R27. El alcance se eligio por la importancia de PHP/HTML y por reutilizar el control de flujo existente. No se dispone de una estimacion cuantificada de ganancias PHPT para esta familia: no se encuentra entre las 25 etiquetas principales del informe R28 y no se ha estudiado el catalogo individual original en este entorno.

## Implementacion

- Lexer nativo: endif, endwhile, endfor, endforeach y endswitch, insensibles a mayusculas como en PHP.
- Parser: if/elseif/else con dos puntos, cuerpos alternativos while/for/foreach y switch. Se conserva el enlace del else a la sentencia if interna. Se rechaza mezclar estilos dentro de una misma cadena if/elseif. Los cierres deben corresponder al cuerpo y consumir el punto y coma (incluido el implicito de ?>).
- Switch comparte la implementacion original, admite separadores case/default con dos puntos o punto y coma y un punto y coma inicial opcional (incluido el cierre de PHP). Se conserva el orden de evaluacion, fallthrough, default, break y continue multinivel dentro de los dominios existentes.
- Foreach usa los mismos cursores, propietarios y limpieza: por valor, por referencia en el dominio cerrado, modo cerrado por valor y desestructuracion por valor. Sin cambios en VM o DataCore. Cuerpos PHP/HTML usan los tokens de texto y echo existentes.
- El preprocesamiento lexico de namespaces cuenta cuerpos alternativos como ambitos delimitados para no eliminar imports invalidos dentro de control de flujo. Verifica el cierre correspondiente y los cruces con llaves. Preserva offsets y limites de tokens, profundidad e instrucciones.
- Sin nuevas dependencias Cargo, unsafe ni FFI. Un test negativo historico que rechazaba switch alternativo valido se actualiza a una mezcla de cierres realmente invalida; el antiguo caso positivo se cubre en los contratos nuevos.

## Validacion y limites

19 programas positivos y 16 construcciones gramaticales invalidas verificados con PHP 8.4.24 local. 24 contratos Rust nuevos preparados: 19 positivos, 5 de gramatica, ambito, propiedad, limites y equivalencia de IR/fuel. Compilacion Rust no ejecutada: toolchain ausente. Se requieren 1707 pruebas incluyendo doctests, y 190 diferenciales acumulados (38 nuevos) en ambos modos frente a PHP 8.4.27. Puerta PHPT conserva las 376 aprobaciones del padre, protocolo, catalogo e identidades. Rendimiento, memoria integral y seguridad integral siguen pendientes. PUBLICATION: HELD.

No se amplian los dominios de objetos, referencias, funciones, variables especiales ni declaraciones condicionales. No se implementan declare/enddeclare, diagnosticos de continue hacia switch ni equivalencia exhaustiva de mensajes de error sintactico PHP. Las pruebas invalidas Rust exigen rechazo, no igualdad byte por byte de diagnosticos. No se afirma compatibilidad completa con todas las plantillas PHP hasta ejecutar el catalogo y las pruebas de usuario.
