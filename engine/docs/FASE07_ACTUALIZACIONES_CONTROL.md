# Fase 07 — Actualizaciones de variables y control (0.20.0)

Base exacta publicada: 0.19.1 Fat LTO. Se conserva sin cambios el ejecutor numérico, el ejecutor general, DataCore y Lifecycle. El frontend amplía el subconjunto PHP mediante instrucciones ya existentes, no mediante una segunda semántica aritmética.

- `+=`, `-=`, `*=`, `/=`, `%=` para operandos numéricos admitidos por Binary; `.=` para cadenas binarias. Destino: variable simple, también cuando es un alias. No se implementan coerciones nuevas ni la unión de arreglos con `+=`.
- `++` y `--` prefijos y posfijos como sentencias, y en inicialización/actualización de `for`; solamente valores int/float. Se descarta el resultado de la expresión. No se admiten como expresiones ni sobre índices o propiedades; no se implementan incrementos de strings, null o booleanos.
- Listas de asignaciones/actualizaciones simples en inicialización y actualización de `for`; una sola expresión de condición, no lista general. No se admite binding `=&` en estas listas.
- `elseif`, `else if` y `do { ... } while (...);` con bloques delimitados. El salto de `continue` en `do` pasa por la condición, `break` la omite. La profundidad y el combustible siguen limitados.

Las expresiones completas, efectos secundarios complejos, otros tipos, y diagnósticos exactos quedan pendientes. La validación diferencial compara 24 programas en dos representaciones, más seis rechazos en dos representaciones. Se actualizan dos antiguos rechazos que ahora son sintaxis admitida, manteniendo casos negativos malformados.

Regresión de almacenamiento: mismo protocolo ABBA/BAAB, seis sesiones y trece condiciones previas. Regresión escalar: las tres condiciones de mantenimiento se comparan ahora contra 0.19.1, límite 15 % y repetibilidad anterior; no se exige repetir una mejora de 20 % ya validada en 0.19.1. Se conserva su informe previo. Dos nuevas cargas de CLI con actualizaciones, 126 mediciones descriptivas, no un nuevo gate de aceleración.

La versión 0.20.0 no se publica si una prueba o condición obligatoria falla. Las verificaciones locales del paquete no equivalen a compilación Rust o aprobación de rendimiento. No se instala PHP en el sistema.

## R1 — Revalidación de repetibilidad

El primer intento conservó 0.19.1: ratio escalar 4096=1.0312, repetibilidad candidata=1.1821 (>1.15); las dos cargas grandes aprobaron. R1 conserva todo el código Rust, la configuración Cargo, el probe original, las pruebas y los trece criterios previos. Ejecuta una única nueva campaña completa. La medición escalar usa ocho sesiones ABBA/BAAB, 21 observaciones por bloque, cuatro calentamientos por bloque con verificación de checksum y registro separado, afinidad CPU y los mismos límites de ratio y repetibilidad (1.15). 2016 observaciones evaluadas y 384 calentamientos. No se descartan atípicos ni se reintenta automáticamente. Se archiva la evidencia del rechazo original. Los calentamientos son procesos independientes: buscan estabilizar condiciones del sistema, no calentar la VM dentro de un proceso. No se fija frecuencia CPU; no se atribuye la inestabilidad a una causa comprobada. Total previsto 8925 mediciones evaluadas, más 384 calentamientos.
