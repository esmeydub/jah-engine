# Fase 07 — Literales estáticos de cadenas (0.30.0 candidata)

Base publicada 0.29.0, TAR SHA-256 c7eb3f74df98a99e015101b6dfb175287a794b1a6e86c00857a25162a6027c47. No reinstalar la base. Motor sin dependencias nuevas, sin unsafe propio ni fallback Zend. Se mantiene el VM, GC, COW, representación de valores y despacho escalar intactos.

## Contrato

- `compiler/string_literal.rs` concentra escaneo de tokens prestados y decodificación para expresiones y defaults. Comillas simples conservan escapes de PHP anteriores; dobles sin interpolación añaden `\n`, `\r`, `\t`, `\v`, `\e`, `\f`, `\\`, `\$`, `\"`, octal (1–3 dígitos hasta 255), hexadecimal x/X (1–2 dígitos), y `\u{...}` (hasta 0x10ffff). Se preserva la barra de escapes desconocidos. Prefijos b/B de ambas comillas. Incluye bytes NUL y no UTF-8; se codifican también sustitutos Unicode, como PHP, no se convierten en Rust str.
- Escaneo lineal acotado por SOURCE_LIMIT; reserva falible de hasta longitud de entrada; ninguna expansión supera esa longitud. Se verifica límite de cadena decodificada por ByteString. No se añade límite global de RAM ni se afirma manejo completo de OOM.
- Interpolación activa o potencialmente activa se rechaza (incluidas variantes con identificador no ASCII y sintaxis de llaves); no se convierte silenciosamente en texto. Se permite dólar literal antes de dígitos, escapes de dólar y dólares producidos al decodificar escapes. Interpolación, heredoc/nowdoc, coerciones generales, offsets, canal de warnings y gramática completa siguen pendientes. Octal >255 se rechaza explícitamente, porque PHP emite un warning y el motor aún no reproduce ese canal.
- Contratos anteriores que rechazaban todas las dobles comillas cambian únicamente ese caso a interpolación no soportada: el caso ahora válido tiene nuevos contratos positivos. Todas las demás pruebas y gates permanecen.

## Validación

34 programas positivos (68 ejecuciones diferenciales en dos modos), 18 programas de rechazo (36 ejecuciones), 11 contratos Rust, 126 observaciones descriptivas previstas (tiempo total de proceso, no costo aislado de lexer ni prueba de aceleración). Los 34 resultados esperados y 6 combinaciones de workload se verificaron con PHP auxiliar 8.4.24; falta compilar Rust y ejecutar todos los tests/gates en el laboratorio con PHP oficial 8.4.27. No declarar publicada 0.30.0 antes del PASS local. Se preservan la metodología de regresión 13+3 criterios y las mediciones de segmentación/preparación.
