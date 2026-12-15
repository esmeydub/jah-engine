# Fase 07 — Operadores numéricos unarios y de bits (0.31.0)

Candidata sobre la versión publicada 0.30.0, sin modificar el PHP del sistema.

## Contrato

- Signos unarios `+` y `-` sobre enteros y floats (literales, variables, paréntesis, llamadas, acceso a propiedades y elementos). Conservación de tipo y signo de cero; `-i64::MIN` promueve a float. Los literales con signo conservan su lowering previo; `+` literal también se admite como default escalar.
- Complemento `~`, `&`, `|`, `^`, `<<`, `>>` sobre enteros i64 exclusivamente. El signo del desplazamiento derecho es aritmético; desplazamientos >=64 dan cero o -1 según PHP, y negativos retornan `NegativeShift`. El izquierdo descarta los bits altos intencionalmente; no usa el comportamiento de conteo módulo 64 para desplazamientos >=64.
- `&=`, `|=`, `^=`, `<<=`, `>>=` en sentencias de variable simple y actualizaciones de for, incluidas celdas alias existentes. No se amplían aún lvalues compuestos o asignaciones como expresiones.
- Precedencias: unarios antes de aritmética; desplazamiento debajo de suma y encima de concatenación; bitwise AND, XOR, OR debajo de igualdad estricta y encima de `&&`/`||`. Asociatividad izquierda de binarios de bits. `&` conserva su uso contextual para alias y parámetros por referencia.
- Nuevo `Instruction::Unary` validado incluso inalcanzable; el helper semántico es compartido por ejecución general y numérica. Los operadores binarios se integran en `binary` y en el lowering existente. No hay fallback a Zend ni FFI. Sin cambios a almacenamiento, GC, COW, segmentación ni límites.

## Alcance y validación

No se implementan todavía coerciones generales de null/bool/string, conversión float a entero para bitwise/shift, bitwise de cadenas binarias, potencia, operadores de comparación débil, asignaciones con resultado, interpolación ni destructores PHP. Los rechazos del subconjunto no significan que PHP oficial rechace todas esas expresiones. Se conservan pruebas anteriores y sus umbrales. Los 47 programas positivos y seis combinaciones de benchmark se comprobaron con el PHP auxiliar 8.4.24; 94 diferenciales, 38 rechazos y 11 contratos Rust nuevos, además de 126 observaciones descriptivas, quedan condicionados al instalador local con PHP oficial 8.4.27. En el entorno de preparación no hay rustc/Cargo; no se afirma compilación ni aceptación de rendimiento. La publicación se condiciona a todos los gates existentes y pruebas nuevas.
