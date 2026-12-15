# F07 — Alias de propiedades stdClass (0.17.0)

- `$v =& $o->x`, `$o->x =& $v`, `$o->x =& $p->y`, `f($o->x)` cuando el parámetro es por referencia, `unset($o->x)`.
- Una propiedad ausente se inicializa a null al tomar su referencia. El objeto debe existir y ser un objeto válido. Los nombres son estáticos. No hay clases propias, magic methods, propiedades tipadas, rutas compuestas de lvalues, alias de elementos, retorno por referencia ni diagnóstico PHP completo.
- La propiedad guarda el ReferenceId del mismo heap; la lectura ordinaria desreferencia, la asignación escribe a través de la celda, la vinculación reemplaza el vínculo y unset elimina solamente la propiedad. El trazado del heap sigue las celdas. Se aplica GC antes de crear posibles celdas, con todos los marcos activos como raíces.
- No se añaden dependencias ni unsafe. No se modifica el almacenamiento de arreglos. Se preservan las pruebas y los 13 criterios de regresión, ahora con techo de 1.15 frente a la base optimizada 0.16.1 (la meta de recuperación 0.80 fue específica de 0.16.1 respecto a 0.16.0). Nuevas cargas descriptivas: actualización directa y mediante alias de propiedad.
- Pendiente: alias de elementos y su semántica COW de referencias compartidas/singulares, destrucción inmediata, destructores y presupuesto global de memoria. Sin paridad integral.
