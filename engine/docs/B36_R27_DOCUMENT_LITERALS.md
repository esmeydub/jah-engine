# B36 R27 - Literales heredoc y nowdoc

Candidata de desarrollo sobre R26. La base confirmada es 356/4920 PHPT (21 ganadas y 0 perdidas respecto a R25). R26 registra 51 PHPT distintas con heredoc/nowdoc unsupported como bloqueo; no es una prediccion de nuevas aprobaciones.

## Implementacion

- Reconocimiento de etiquetas ASCII sin comillas, dobles o simples, prefijos binarios b/B, separacion de contenido y delimitador, LF/CRLF/CR.
- Sangria flexible con espacios o tabuladores, lineas vacias, contenido binario y preservacion de los finales de linea internos. Rechazo explicito de sangria invalida o etiquetas sin cierre.
- Heredoc reutiliza el decodificador de escapes y la interpolacion simple ya existentes; conserva la barra ante una comilla doble y la barra terminal, a diferencia del literal entre comillas. Nowdoc conserva los bytes sin interpretarlos.
- El lexer produce indices de documentos, no grandes tokens que penalicen todas las fuentes. Sus buffers temporales tienen una suma de longitudes no superior a SOURCE_LIMIT. Se usa reserva comprobada. No se modifican las posiciones de los tokens en el archivo original, ni se reescribe el programa PHP.
- Literales en expresiones, argumentos predeterminados, propiedades y arreglos dentro de los dominios existentes. Ninguna instruccion VM nueva, dependencia Cargo, FFI o cambio DataCore.

## Validacion y limites

14 fixtures positivos ejecutados con PHP 8.4.24; 18 contratos Rust preparados. Se requieren 1662 pruebas incluyendo doctests y 118 diferenciales acumulados contra PHP 8.4.27 en ambos modos. La puerta PHPT exige conservar las 356 aprobaciones de R26 y la identidad del protocolo y del catalogo. No hay compilacion Rust local: toolchain no disponible. No se declaran ganancias PHPT hasta medirlas.

Quedan fuera del alcance la interpolacion compleja, etiquetas no ASCII, expresiones dentro de llaves extendidas, advertencias de escapes octales fuera de rango y reproduccion exhaustiva de diagnosticos PHP para literales malformados o interpolaciones multilínea (incluidas posiciones dentro del texto tras retirar sangria). Rendimiento, memoria integral y seguridad integral pendientes. PUBLICATION: HELD.
