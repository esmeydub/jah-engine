# R39: contrato de despacho de callbacks

- Se conservan las rutas R38 (`$f(...)` y `call_user_func()`).
- Se añaden los callbacks de clase estática (`"Clase::metodo"` y `["Clase", "metodo"]`), la pareja de instancia `[objeto, "metodo"]` y objetos con `__invoke` público y concreto.
- El índice de función se obtiene del descriptor de clase o de la tabla de funciones ya vinculada. No hay creación de funciones en tiempo de ejecución, FFI ni Zend.
- Se añade `call_user_func_array()` para argumentos posicionales de valor escalar, incluidos arrays con claves numéricas no contiguas en orden de iteración. El paso de argumentos está limitado a `MAX_ARGS`.
- Las referencias de parámetros, las claves de argumento de cadena, arrays u objetos como argumento, los métodos de throwables built-in, `Closure`, autoload y callbacks de builtins siguen fuera de este alcance. Su rechazo es explícito; no se convierten en resultados simulados.
- Cada invocación verifica permisos de método, límites de recursión y slots, y preserva los snapshots de callback y argumentos antes de crear el nuevo frame.
