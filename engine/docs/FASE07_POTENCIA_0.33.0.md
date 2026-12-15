# Fase 07 — Potencia numérica 0.33.0
Base publicada 0.32.0. Candidata pendiente de compilación y gates en el laboratorio.

- `**` es asociativo a la derecha y tiene precedencia sobre signos y complemento unario. `**=` usa la asignación compuesta existente (variable simple y actualización for).
- La semántica es común a VM general y numérica. Multiplicación entera comprobada y exponenciación por cuadrados, con promoción a flotante en el primer producto no representable. Trabajo logarítmico y acotado por los 63 bits del exponente entero positivo. No hay bucles lineales en el exponente.
- Referencia conductual: PHP 8.4, `Zend/zend_operators.c`, `pow_function_base`, `safe_pow` (https://raw.githubusercontent.com/php/php-src/PHP-8.4/Zend/zend_operators.c). La implementación Rust utiliza `checked_mul` y `f64::powf` seguro de std; sin FFI propio. Los últimos bits del resultado flotante pueden depender de la plataforma/libm, y no se afirma paridad universal.
- Base cero con exponente negativo emite deprecación en PHP 8.4; se rechaza con `DeprecatedZeroPower` hasta disponer de diagnósticos. Coerciones, expresiones de default y asignación como expresión siguen pendientes. Se conserva el resto de rechazos.
- Tests Rust, diferenciales tipados y salida binaria en ambos modos, cargas descriptivas y todos los gates previos sin modificación de límites. Se sustituye solo el rechazo histórico `power_pending` por contrato positivo.
