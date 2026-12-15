# F07 — Comparación de cadenas 0.35.0

Base publicada: 0.34.0 R1 (186 archivos del motor; EXCLUSIVE_FIXED_BATCH_V1).
Referencia semántica: PHP 8.4.27, Zend/zend_operators.c, compare_long_to_string,
compare_double_to_string, zend_compare, zendi_smart_strcmp, _is_numeric_string_ex.
La implementación es Rust seguro independiente; no se incorpora código C.

- Comparación no estricta de dos cadenas: igualdad binaria inmediata, comparación
  numérica cuando ambas cadenas son números decimales completos; si alguna no
  lo es, orden lexicográfico de bytes. NUL y bytes no UTF-8 son datos.
- Clasificador decimal separado de los literales fuente; reconoce espacios ASCII
  de PHP, signos, dígitos, punto y exponente completo. No acepta prefijos,
  separadores, sufijos ni espacios Unicode. Enteros i64 y flotantes f64; conserva
  metadatos del desbordamiento léxico de Zend 64 bits, incluso el caso de un
  mínimo entero negativo con espacio final y prefijos de 20 dígitos significativos.
- Ante colisiones de redondeo de dos cadenas desbordadas del mismo signo o dos
  infinitos iguales, se compara el contenido binario. El par entero representable
  y cadena desbordada conserva la regla especial de Zend. No se aplica esa regla
  a un operando que ya es un entero nativo frente a una cadena.
- Bool/cadena usa verdad PHP; null/cadena distingue vacío de no vacío ("0" no
  equivale a null). Entero/cadena no numérica usa representación decimal en
  buffer de 20 bytes. Float/cadena numérica usa comparación f64; NaN desordenado
  da false en relaciones, true en desigualdad y +1 en spaceship.
- Sin copias de payload ni buffers auxiliares propios de tamaño variable; el
  parser decimal estándar de Rust permanece dentro de la TCB. Se respeta el
  límite individual de bytes de la VM antes de comparar. No existe todavía un
  presupuesto acumulado de trabajo por bytes; no se afirma resistencia universal
  a agotamiento de recursos. No cambia el layout de Value ni la VM numérica.
- Comparación float/cadena no numérica (incluido INF textual) se rechaza hasta
  implementar formato de flotantes y precisión configurable. También quedan
  fuera la coerción aritmética, comparación débil de arrays/objetos y diagnósticos.
- Los cuatro rechazos de 0.34 ahora son positivos; se conserva rechazo de float
  con texto no numérico y todos los restantes. 776 casos nuevos con expectativas
  independientes, dos modos (1552 ejecuciones); 9 rechazos (18 ejecuciones),
  10 contratos Rust adicionales y 6 cargas (126 mediciones descriptivas).
  Los 257 casos positivos de comparación escalar incluyen los cuatro promovidos.
- Se conservan sin modificación los instrumentos y umbrales R1, la calificación
  A/A, los resultados rechazados originales, y las validaciones 0.34 publicadas.
  PHP auxiliar 8.4.24 verifica solo el oráculo; cargo y PHP 8.4.27 en el laboratorio
  deben validar la implementación real antes de publicar.
