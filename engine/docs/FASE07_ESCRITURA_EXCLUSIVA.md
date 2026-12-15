# 0.16.1 — recuperación de rendimiento de escritura exclusiva

Base exacta 0.16.0 validada en phase07-compound.sJpVIY9c. Regresión emparejada de escritura exclusiva: 2.6434, 2.5968 y 2.6038 para 4096, 65536 y 262144 entradas. No se atribuye causalidad a una sola instrucción sin medir.

Ruta rápida: reemplazo Int -> Int de una posición existente en representación Packed con Rc::get_mut exitoso. No cambia profundidad física, contador de aristas, longitud, índice siguiente ni propiedad. No omite COW, no usa acceso sin comprobar. Las otras operaciones conservan el cuerpo general anterior, separado para limitar el tamaño de la ruta rápida. La escritura exclusiva medida también contiene lecturas y restauración; no es latencia de una sola instrucción.

Criterios: mantener todos los 10 criterios previos (ratio <=1.15 y repetibilidad <=1.15); añadir 3 criterios de escritura exclusiva (ratio <=0.80 y repetibilidad <=1.15). El objetivo de recuperación parcial del 20% es experimental y no implica recuperar completamente el rendimiento de 0.15.0. No cambiar cargas, perfil Fat LTO ni límites semánticos. Conservar resultado previo. No se afirma compilación ni mejora hasta ejecutar en Kali. Sin funcionalidades PHP nuevas.
