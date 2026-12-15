# Fase 07 — 0.45.0: conversiones numéricas explícitas

Base obligatoria: 0.44.0 R1 publicada en `results/phase07-scalar-cast-r1.fU4qOdgh`. Referencia local obligatoria: PHP 8.4.27 NTS x86_64. PHP auxiliar: 8.4.24.

## Alcance y decisiones

- `(int)` y `(float)` sobre cadenas binarias: se toma el prefijo decimal ASCII (signo, dígitos, punto, exponente completo; se omite espacio ASCII inicial). Si no existe prefijo se devuelve cero. Un exponente incompleto termina el prefijo antes de la `e`. NUL y bytes no ASCII terminan el prefijo, no se valida UTF-8 de la cadena completa. El flotante se analiza directamente para preservar cero negativo. El entero exacto se conserva antes de convertir a flotante; los resultados finitos fuera del rango de int se saturan y los no finitos se convierten a cero.
- `(int)` de flotante nativo: truncamiento en rango; magnitud módulo 2^64 fuera de rango y signo aplicado con wrapping definido; NaN e infinito a cero. No utilizar la conversión saturada de Rust directamente para este dominio. La aritmética de resto usa números binarios representables y potencia de dos exacta.
- La gramática de prefijo queda aislada en `execution/scalar_cast/numeric.rs`; no cambia `numeric_string.rs`, `arithmetic_coercion.rs`, `integer_coercion.rs` ni la semántica de claves de arreglos. Aritmética implícita con diagnóstico sigue rechazada. Tampoco cambia compilador, representación, GC ni ruta numérica especializada.
- El análisis de prefijo toma prestados los bytes y no crea una cadena temporal. Ya no clasifica y vuelve a analizar el mismo texto al convertir a float. No se añade una caché ni se afirma ganancia de rendimiento hasta medir.
- Los presupuestos de 0.44.0 permanecen: 64 MiB de trabajo lógico compartido, longitud de cadena + 1 cobrada antes de examinarla, límite individual de 1 MiB, fuel existente para operaciones constantes. No hay límite global de RAM. Sin dependencias nuevas ni unsafe propio.
- Flotante a texto y diagnósticos de objetos pendientes, no afirmar paridad total.

## Validación

1177 casos positivos nuevos (2354 ejecuciones en ambos modos), 8 rechazos (16 ejecuciones), 11 contratos Rust. El validador anterior conserva los 645 positivos de R1 y promueve tres rechazos a resultados positivos (648 positivos y 13 rechazos). Se verificaron estos 1825 casos contra PHP auxiliar 8.4.24 y las seis nuevas cargas descriptivas (126 observaciones en laboratorio). El entorno de preparación no dispone de rustc/Cargo; no se ha ejecutado el motor candidato aquí. La instalación conserva todas las validaciones obligatorias, protocolos y umbrales de la base. No modificar PHP del sistema. Si falla algún control no publicar.
