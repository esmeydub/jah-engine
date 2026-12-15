# F07 — Referencias de elementos en fuente PHP, 0.61.0

Base aceptada: 0.60.0, resultado `phase07-registered-cow.X3B90ylP`. Referencia primaria PHP oficial 8.4.27. No Zend fallback, supervisor, dependencias ni código unsafe. Esta es la primera integración funcional de enlaces de elementos con el compilador y la VM, no paridad completa de referencias.

## Dominio cerrado

El compilador emite `ElementAlias {dst,array,key}` para `$r =& $a[$k];`. Tras el lowering de temporales, el análisis lineal de tipos de registro demuestra el dominio: arreglos planos creados por ArrayNew, elementos y celdas de referencia escalares, Copy de arreglos exclusivamente entre variables nombradas, Move de un temporal de arreglo exclusivamente hacia una variable nombrada, alias directos exclusivamente de escalares o variable indefinida. No se autorizan alias a un arreglo completo, elementos anidados, objetos, llamadas, control de flujo con saltos, retornos de arreglos, comparaciones/unión de arreglos ni sintaxis de destino de elemento por referencia. Los programas que no contienen ElementAlias conservan su dominio anterior. El validador existente de IR comprueba todos los operandos y, para el nuevo dominio, verifica los tipos de registros sin ejecutar instrucciones; la API IR explícita trata cada Copy como propietario declarado. No se recorren grafos de raíces por cada escritura.

El dominio mantiene un propietario semántico por ubicación de elemento en la tabla lógica, y por registro de alias. Los registros que representan arreglos compartidos se corresponden con copias legítimas o transferencias consumidas. No hay referencias crudas producidas por ArrayGet/QuietArrayGet: se devuelve el contenido por valor. Los registros alias se actualizan por replace_binding. No hay propietarios externos al heap de ejecución. No se declara que los contadores parciales sean equivalentes a Zend fuera de este dominio.

## Operaciones

- `ElementAlias`: evalúa la clave una vez, separa antes de vincular si la tabla es compartida, reutiliza la celda registrada existente o crea una celda escalar (null si falta la clave), registra la ubicación y vincula el registro de destino. Si se supera el umbral de GC, el safepoint ocurre antes de obtener el destino.
- `DimensionAssign` sin padres/propiedad y `ArraySet`: en el dominio, separan semánticamente toda tabla lógica compartida que tiene enlaces; escriben el contenido de una referencia conservada o reemplazan/insertan un escalar. Append aplica la misma separación. Se preserva el resultado por valor de asignación y el protocolo existente de operaciones compuestas.
- `ArrayUnset`: para una tabla compartida con enlaces, separa aun si la clave no existe (caso comprobado en PHP). Retira el elemento, no desvincula otros alias; `Clear` retira únicamente el registro correspondiente. Destruir/reescribir un arreglo libera sus enlaces por ownership.
- `duplicate_flat_vm_table`: reutiliza la política de 0.60, decide antes de duplicar, permite incluir los contadores de registros solo en este dominio cerrado. La API pública original sigue rechazando contadores de registros ambiguos. Las tablas sin enlaces y las rutas de escritura de programas previos mantienen la política física previa.

## Límites y fallos

El presupuesto de separación está limitado por `Heap::work_limit` por operación y 64 Mi unidades lógicas acumuladas en la nueva ruta, no bytes ni garantía de límite temporal global. Hay cargos por claves y bloques, por duplicación de tabla y por reemplazos semánticos; las copias físicas ordinarias sin enlaces conservan los límites previos. La reserva de análisis es comprobada. Preparar la tabla separada antes de publicar evita publicar una copia incompleta. La asignación de celdas es validada por identidad/generación. Las asignaciones del heap siguen sujetas a los límites previos. No hay recuperación de ejecución tras error (el heap es local al proceso de interpretación), ni paridad global de GC, diagnósticos o lifetimes. No se han implementado destructores. El dominio excluye ciclos y contenedores de referencias complejas deliberadamente.

## Pruebas

28 programas de referencia con stdout y retorno exactos, dos modos; 14 rechazos del dominio en dos modos. 14 contratos Rust de integración + 2 internos. Prueba directa de GC por presión, con >4096 celdas creadas y liberadas y una referencia conservada solo por tabla. Casos de alias activo, único, rebind, lectura por valor, tabla separada en otro bloque, eliminación, inserción, unset inexistente, claves mixtas y binarias, isset/empty, asignación compuesta y resultado por valor. Se reemplazan los 3 negativos históricos de alias simple por negativos anidados; el caso positivo se prueba en nueva suite. Conservación de todas las demás pruebas y gates.

8 cargas (4 tipos × 128/512 repeticiones desenrolladas sin bucles PHP) × 3 motores/modos × 7 muestras = 168 tiempos de proceso descriptivos. No se compara 0.60 con las nuevas cargas porque no admite la sintaxis; los gates históricos comparan 0.60 y 0.61 con PHP oficial de la misma versión. Los tiempos de nuevas cargas incluyen compilación y arranque, no son throughput aislado de la VM. En preparación se comprobó PHP auxiliar 8.4.24, no se compiló Rust por falta de toolchain. Instalador verifica referencia oficial, compila, ejecuta pruebas y solo publica tras todos los controles.

## Continuación

Integración de destino de elemento (`$a[$k] =& $r`), alias de raíz de arreglo, parámetros y retorno, bucles y CFG con tipos/propietarios comprobados, objetos, temporales complejos, ciclos y paridad GC. No asumir que el subconjunto se generaliza por cambiar el validador; deben demostrarse todas las rutas de mutación y propietarios reales.
