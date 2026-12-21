# R80 · Protocolo de comparación

Ocho archivos sin cambios de R79. CPU lógica 15, procesos sucesivos, PHP oficial 8.4.27 con -n y R79 y R80 con --php-fatal en modo contiguo. Medir desde el arranque hasta recibir las salidas, incluida la compilación. Verificar SHA-256 de cargas y binarios, stdout exacto, stderr vacío y salida cero. Conservar todas las observaciones.

Por serie realizar cinco calentamientos por motor y 30 pares alternados R79 contra sí misma. Ejecutar 48 rondas con ocho ciclos de las seis permutaciones. Informar medianas y p95 de rango más cercano. Estabilidad A/A hasta el 5 % de diferencia absoluta respecto de la primera mediana. Repetir una sola vez cada serie inestable y dejarla inconclusa si ambos intentos exceden el umbral.

Tres series intercaladas para cada una de las cargas funcion.php, anidada.php y referencia.php. Mediana de las medianas estables. Revisar si menos de dos series estables quedan dentro del 10 % de aumento respecto a R79 o algún control estable supera ese aumento. Comparación descriptiva con PHP. Medir RSS por separado con tres procesos por motor y carga. La aceptación global de rendimiento permanece pendiente. Prioridad a preservar los 2265 casos por identidad y modo.

## Peticiones de frameworks

Se comparan procesos nuevos con cinco calentamientos y 24 muestras por motor y aplicación, rotando todas las permutaciones. Se verifica cada salida y se informa la mediana, el p95 de rango más cercano y el pico RSS de tres procesos separados. El tiempo incluye inicio y compilación. Estas mediciones de petición son descriptivas.

R79, R80 y PHP 8.4.27 completan las peticiones de Flight, Slim y CodeIgniter. Para CodeIgniter se usa PHP con intl. Laravel y Symfony solo son comparables entre R80 y PHP del laboratorio porque R79 falla al arrancar. Las pruebas temporizadas usan el modo contiguo. El modo segmentado se comprueba por separado. La aceptación general del rendimiento queda pendiente.
