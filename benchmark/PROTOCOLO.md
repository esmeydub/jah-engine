# R53 · Protocolo de comparación

Ocho archivos sin cambios de R52C2. CPU lógica 15, procesos sucesivos, PHP oficial 8.4.27 con -n y R52C2 y R53 con --php-fatal en modo contiguo. Medir desde el arranque hasta recibir las salidas, incluida la compilación. Verificar SHA-256 de cargas y binarios, stdout exacto, stderr vacío y salida cero. Conservar todas las observaciones.

Por serie realizar cinco calentamientos por motor y 30 pares alternados R52C2 contra sí misma. Ejecutar 48 rondas con ocho ciclos de las seis permutaciones. Informar medianas y p95 de rango más cercano. Estabilidad A/A hasta el 5 % de diferencia absoluta respecto de la primera mediana. Repetir una sola vez cada serie inestable y dejarla inconclusa si ambos intentos exceden el umbral.

Tres series para funcion.php intercaladas al inicio, en medio y al final. Mediana de las medianas estables. Revisar si menos de dos series estables quedan dentro del 10 % de aumento respecto a R52C2 o algún control estable supera ese aumento. Comparación descriptiva con PHP. Medir RSS por separado con tres procesos por motor y carga. La aceptación global de rendimiento permanece pendiente. Prioridad a preservar los 1121 casos por identidad y modo.
