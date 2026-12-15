# Fase 07 — lectura de bytes en cadenas, 0.50.0 candidata

Base exacta 0.49.0, publicada en `phase07-string-operation-work.8c2CY6SA`.

## Semántica y alcance

El opcode ArrayGet sigue usando la tabla de arreglos para Value::Array. Para
Value::Bytes se resuelve el índice como entero firmado, o cadena decimal
completamente entera reconocida por numeric_string::classify. No se aplica la
normalización de claves de arreglos a los offsets de cadena. Los índices
negativos cuentan desde el final; la magnitud de i64::MIN se obtiene mediante
unsigned_abs y checked_sub, sin desbordar. El resultado es una cadena de un
byte, no un entero ni un carácter Unicode. Cuando la cadena ya contiene
un solo byte y su límite coincide, se reutiliza el almacenamiento Rc.

QuietArrayGet devuelve Null cuando un índice entero admitido está fuera de
rango, para isset/empty/??. Un acceso ordinario fuera de rango devuelve
MissingStringOffset, pues aún no implementamos el diagnóstico PHP más el
resultado vacío. ??= en un offset existente puede completar sin escritura;
si necesita escribir y el destino sigue siendo una cadena, se rechaza.
No se implementa escritura de cadenas, padding, referencias a offsets,
coerciones de bool/null/float, índices de texto no enteros, ni sus diagnósticos.
Se conserva el soporte anterior de arreglos y propiedades.

## Recursos

El índice de texto consume longitud + 1 en el presupuesto acumulado de
operaciones de cadenas (64 Mi unidades) ya existente. Se comprueba antes de
clasificar. No se cobra toda la longitud de la cadena destino porque se
consulta un solo byte por acceso; el combustible VM y el límite de cadena
resultante siguen activos. No es un límite global de memoria ni CPU.
Sin nuevas dependencias, unsafe propio ni cambios al compilador o ruta
numérica especializada.

## Validación

199 programas positivos PHP auxiliar 8.4.24; 398 ejecuciones diferenciales
contra PHP 8.4.27 en dos modos; 13 casos de rechazo (26 ejecuciones);
12 contratos Rust de integración. Se conservan las 24 pruebas positivas de
presencia y las 24 de coalesce assign: sus antiguos rechazos de lectura
ahora admitida se sustituyen por límites todavía no soportados (texto decimal
no entero y escritura en offset ausente), con casos positivos explícitos
para los anteriores rechazos. Seis cargas de benchmark descriptivo,
126 observaciones. Instrumentos de regresión y criterios de publicación
anteriores intactos. Rust pendiente de compilación y ejecución en laboratorio.
