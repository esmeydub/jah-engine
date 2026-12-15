# C01-B01-R4 — Cobro de escritura posterior a colapso COW

SYNC-002; padre exacto C01-B01-R3; base publicada 0.65.0. No publicación ni ampliación del dominio semántico. Validación central pendiente.

## Incidente y lowering estático

El fixture `fixtures/c01_r4/local_single-65536.php` es byte a byte el que genera `measure_array_returns.py` para `local_single` N=65536. Resultado PHP requerido `65535:9` (exit 0, stderr vacío). SYNC-002 registra ResourceLimit en segmentado de R3; no atribuir todavía a un contador confirmado dinámicamente.

El parser crea cada literal con ArrayNew + ArraySet (append); el binding de elemento baja a ElementAlias; la llamada produce Call y el retorno de tabla MoveTemporary/Clear según lifetime. Return transfiere el propietario antes de release_frame_bindings/recycle; Copy de tabla añade propietario de almacenamiento, no token por elemento. La escritura `$b[0]=9` va por DimensionAssign o ArraySet según lowering y ambas llaman a `element_alias::assign`. El diagnóstico separado imprime IR y funciones exactas para contrastar. La hipótesis requiere que el temporal del literal no permanezca propietario al bind, que tras el retorno no quede enlace directo a la celda, y que cada ledger de un token tenga capacidad c (no inferir c de len).

Por iteración prevista (claves enteras, un elemento, no otros cargos element):

| Evento | R3 segmentado | R4 segmentado |
|---|---:|---:|
| Append del literal local | 256 | 256 |
| ElementAlias | 256 | 256 |
| Copia COW: cargo 1+4*len+c, clave 0 bytes | 5+c | 5+c |
| Colapso y materialización de bloque | 256 | 256 |
| Escritura al mismo bloque ya privado | 256 | 32, sólo bajo prueba |
| Total | 1029+c | 805+c |

Dos literales iniciales añaden 512. Para c=3, hipótesis de R3: 65027 iteraciones completas, 488 unidades restantes; N=65536 requiere 67633664 unidades. R4: 83054 iteraciones completas, 720 restantes; N=65536 requiere 52953600 unidades; no fijar el límite de HashMap a 3 por norma. Contiguo conserva su cargo histórico. Con c variable, sumar las capacidades reales, no sustituirlas por len. Si c>16 o el predicado falla, R4 conserva 256. TOTAL_WORK permanece 67108864, único para todo el módulo y todos los frames. No reset ni aumento.

GC separado: GC_INTERVAL=4096; GC_TOTAL_WORK=64Mi; cada colección cobra 2*slot_span+active_slots y visited_values; Heap tiene work_limit GC_TRACE_LIMIT=1048576 para trabajo por llamada y COW. Fuel DEFAULT_LIMITS.steps=10000000, se cobra un paso por instrucción, incluyendo Clear. Heap MAX_IDENTITY_NODES=65536, depth/slots/entries y demás presupuestos intactos. En la hipótesis un bind crea una referencia por iteración y presión recolecta periódicamente; no demostrar causa GC/fuel por modelo. El diagnóstico reporta contadores, primer/último tramo de instrucciones y resultado de VM para distinguirlos.

## Corrección acotada y cota

No cambia ninguna ruta de `registered_cow`, `array`, `segments`, heap, IR o lifetime. Sólo `execution/element_alias.rs` cambia la admisión de un overwrite ya existente. El caso elegible exige clave entera 0, RHS Int, segmentado exactamente un elemento/un bloque, tabla compartida, ledger len=1 y capacidad <=16, celda raw Reference viva con payload Int, cero enlaces directos, un enlace de tabla. No confiar en raw: `prepare` aplica los chequeos históricos completos. El predicado no recorre entradas ni introduce búsquedas de ledger; sólo comprobaciones constantes de representación, índice, referencias y tipos. Fuera de él, cargo antiguo exacto.

La separación cobra íntegramente el coste anterior (escaneo, capacidad física del ledger y 256 por colapso). En R3, `duplicate_table` crea directorio separado mediante `share_directory`, clona Rc de los bloques de la fuente y tokens; `copy.set` sustituye el singleton por el Int, `Segments::replace` llama `exclusive_block`. El bloque inicialmente compartido se copia reservando BLOCK=256 (aunque sólo haya un Value), adquiere Rc nuevo y queda exclusivo, y `forget_link` elimina el ledger final vacío. Durante esta ruta no hay publicación, GC ni callback. Ningún otro propietario puede adquirir el bloque nuevo antes de la devolución. La unicidad del directorio aislada NO prueba la de los bloques. El poscheck constata una tabla nueva exclusiva con un bloque de un elemento no compartido con fuente, Int y ledger (0,0). Junto con la construcción privada anterior, eso demuestra que el siguiente `set(0,Int)` sólo reemplaza posición existente; no reserva, copia bloque, recorre directorio, añade entrada, promueve ni opera sobre ledger. Las comprobaciones de validez, metadatos/edges/next y acceso general siguen en el set normal.

Se carga 32 unidades antes de planificar/duplicar (cota lógica conservadora de operaciones constantes de admisión+poscheck+escritura, versus cargo histórico 1 del overwrite contiguo), no 0. No es una medición de ciclos, bytes o de latencia de allocator. La diferencia 224 representa únicamente no presupuestar otra materialización de bloque en un camino probado. En caso de poscondición no alcanzada se cobra 224 adicionales antes de tocar payload o publicar, sin devolución ni saturación; la copia temporal se destruye por RAII si falla. Para un éxito elegible se conserva el cargo de fuente, no se omite ninguna reserva ni error de validez de COW. Puede variar precedencia de errores de recurso dentro de la ruta elegible: un saldo que antes rechazaba en cargo de escritura ahora puede llegar a planificación y agotar WorkLimit; no se pretende paridad de diagnóstico. El límite exacto es objeto de pruebas unitarias con capacidad observada, y el modelo de bucle se verifica con traza. No modificar umbrales retrospectivamente.

No se afirma que la contabilidad histórica sea cota física completa para promociones, HashMap con tombstones, directorios grandes, growth, drop, OOM, mixed o tablas compartidas sin ledger. No se alteran esas rutas ni se usa len como sustituto de capacidad. Append, promoción, unset, claves binarias, bloque compartido bajo directorio exclusivo, multi-bloque, referencias activas, non-Int y packed conservan el cargo histórico. Sus posibles costes no contabilizados por completo son reservas heredadas para investigación C02/C04, no motivo para reducirlos aquí. El presupuesto lógico no es un presupuesto total de CPU/heap. C02 debe preservar la construcción privada de bloques de destino, sin cache ni alias externos, o C04 revisará esta prueba antes de combinar. El poscheck no es garantía general sobre otros diseños de storage.

## Pruebas escritas y separación de diagnóstico

`tests/array_return_budget_r4.rs`, casos PHP y `tools/validate_array_return_budget_r4.py` son pruebas normales. El instrumento no mide tiempo ni modifica el benchmark original. `diagnostic/prepare_trace.py` copia R3 o R4 exactos (manifiestos), sólo en staging nuevo, aplica trazas a seis fuentes (incluida geometría de directorio y primer bloque, sólo diagnóstico) y genera patch/manifiesto de la variante. No integra esas modificaciones en las fuentes candidatas. `diagnostic/run_trace.py` ejecutará binarios diagnósticos que C04 compile; logs raw, exit/timeout y JSONL; no usar para rendimiento. No ejecutar estos instrumentos como entrega autónoma al usuario.
