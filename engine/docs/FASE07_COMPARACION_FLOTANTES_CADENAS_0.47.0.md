# Fase 07 — 0.47.0: comparación entre flotantes y cadenas

Base obligatoria: 0.46.0 publicada en `results/phase07-float-text.yGNOHvor`. Referencia PHP 8.4.27 NTS x86_64, `-n`, precision=14, LC_ALL=C.

## Semántica

- Si el flotante es NaN, la comparación no tiene orden: igualdad falsa, desigualdad verdadera, todas las relaciones de orden falsas, spaceship +1 en ambas direcciones. El límite de longitud se verifica antes de esta ruta.
- Si la cadena es completamente numérica, se conserva la clasificación de 0.35.0 y la comparación numérica existente. No se convierte a texto.
- En otro caso, `FloatText` de 0.46.0 genera la representación decimal binaria con precisión predeterminada de 14 cifras significativas. Comparación lexicográfica por bytes, incluso con NUL y bytes no UTF-8. INF y -INF pueden igualar sus representaciones textuales. El orden se invierte solo si existe orden.
- Se reutiliza la misma ruta en comparaciones estructurales de arreglos y stdClass mediante el despacho existente. No cambia el compilador, el conversor textual, el GC, ni las operaciones aritméticas o estrictas.

## Recursos

No se materializa una cadena dinámica para representar el flotante durante la comparación. Se conserva el límite individual de cadena y el presupuesto compartido de comparaciones estructurales. Las comparaciones escalares aún no disponen de un presupuesto acumulado de bytes específico; conservan fuel y límite individual. No equivale a un límite global de RAM. Precision configurable y diagnósticos de objetos numéricos pendientes.

## Evidencia y publicación

205 programas positivos nuevos: 196 pares con 16 comprobaciones por par (ocho operadores en ambos sentidos), y nueve casos de integración. Cuatro rechazos en ambas representaciones; ocho contratos Rust nuevos. Siete antiguos rechazos promovidos a positivos en cuatro validadores previos, y cinco contratos previos ajustados al nuevo alcance. Los 2074 positivos anteriores, 205 nuevos y seis cargas descriptivas coinciden con PHP auxiliar 8.4.24. No hay rustc ni Cargo disponibles en el entorno de preparación: compilación Rust, 410 ejecuciones diferenciales nuevas, ocho rechazos y 126 mediciones de laboratorio pendientes. Mantener todos los controles y los instrumentos de regresión anteriores. No alterar PHP del sistema ni DataCore. Publicar solo tras aprobación completa.
