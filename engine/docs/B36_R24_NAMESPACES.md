# B36 R24: resolucion lexica de nombres

Padre: B36 R23 (Cargo 0.65.0), manifiesto `43bb6e9bf4afcd687721a919bb2c19739d6f22cc4987551f197b32068d58e59c`, CLI `8ec65a21a4d0836bb4188eff54d09dc84424cca20bd02f5d858239f90e03c027`. Evidencia R23: 302/4920 PHPT aprobados en ambos modos; 4610 ejecutados; 310 pendientes del arnes. Una ganada (`objects_015.phpt`), ninguna perdida en cambios.tsv, un cambio de primer bloqueo (`bug68215.phpt`).

## Justificacion

El resumen R23 registra 4275 rechazos de fuente, 31 errores de ejecucion y 2 salidas distintas. En el inventario suministrado hay 224 registros `unsupported keyword: namespace` y 119 `unsupported keyword: use`. No sumar esos conteos como pruebas distintas, ni prometer que se aprobaran todos: son primeros bloqueos y pueden aparecer otros.

## Diseno

El lexer emite tokens de namespace y use. Una pasada de resolucion lexical, previa a las firmas y planes de clase, delimita ambitos, registra importaciones en orden de fuente y resuelve nombres. Los delimitadores se sustituyen por marcadores de frontera que solo el compilador de nivel superior consume: una sentencia incompleta no puede continuar accidentalmente en otro ambito. Los nombres preparados son buffers propietarios acotados, prestados durante la compilacion; no se reescribe el texto PHP ni se cargan archivos. Las posiciones de los tokens siguen siendo offsets del texto original. No hay una tabla de busqueda adicional en la ruta caliente de la VM: los mismos IDs de funciones/clases se emiten en las instrucciones existentes. El camino sin namespaces/importaciones/literales de clase evita la asignacion del plan de nombres.

Capacidades dentro de los dominios R23: namespace con punto y coma o llaves, multiples ambitos y namespace global con llaves; nombres absolutos y relativos, referencias a clases y funciones, imports de clase/namespace y de funcion con alias y lista por comas, resolucion case-insensitive de funciones/clases, fallback global de llamadas no cualificadas, nombres en construccion, extends, instanceof, llamadas estaticas, catch y tipos de retorno existentes. Literales __NAMESPACE__ y Nombre::class, incluidos defaults escalares ya admitidos. El nombre declarado de clase conserva su grafia en metadatos de diagnosticos y get_class/get_debug_type. Las propiedades/metodos conservan sus reglas de identificador sin barras inversas, y la validacion de nombre de clase ahora admite segmentos validos.

Limites de la pasada: 256 entradas de ambito (incluido ambito inicial), 256 imports en el modulo, 128 bytes por nombre preparado, 1 MiB de contabilidad de bytes de nombres y 16 MiB de presupuesto de comparaciones estimadas; permanecen todos los limites R23. Son presupuestos logicos, no una medida de RSS. Sin dependencias, unsafe, FFI o cambio de perfil Cargo.

## Alcance no cubierto

No se implementan constantes de usuario/imports de constantes, imports agrupados, autoload, includes, nombres dinamicos de clase/funcion, scopes self/parent/static para ::class, $obj::class, closure use, traits, interfaces, visibilidad privada/protegida, namespaces que requieren componentes de palabra reservada que el lexer anterior rechaza, nombres no ASCII, o nuevas capacidades de objetos/metodos. La restriccion previa de clase padre declarada antes del hijo y los dominios escalares de metodos se conservan. No se pretende paridad de mensajes de errores de namespace, advertencias de imports globales redundantes, ni todas las combinaciones de tipos de retorno. No se han reproducido PHPT especificos de namespaces en el entorno de preparacion.

## Evidencia

12 fixtures con oraculos de PHP 8.4.24 (todos ejecutados sin stderr, exit 0); 16 nuevos contratos Rust declarados, incluidos 12 fixtures, resolucion de argumentos, rechazos y limites. El entorno de preparacion no dispone de rustc/Cargo; la compilacion y ejecucion Rust estan pendientes. El script local compara los 12 fixtures en ambos modos con PHP 8.4.27, repite diferenciales R23 y ejecuta exactamente el arnes y contratos historicos R22 contra la base PHPT R23. Exige conservar todas las aprobaciones registradas por el delta del arnes. Rendimiento y auditoria integral quedan pendientes; no se publica ni reemplaza el padre.
