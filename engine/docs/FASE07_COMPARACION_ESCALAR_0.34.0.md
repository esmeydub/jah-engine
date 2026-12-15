# F07 — Comparación escalar 0.34.0
Base exacta publicada 0.33.0. Candidata: publicación condicionada al instalador.

- `==`, `!=`, `<>`, `<=>` en el grupo de precedencia de igualdad no asociativo; comparación relacional existente conserva precedencia superior.
- Dominio admitido: int, float, bool y null. Si interviene bool o null, se comparan las conversiones de verdad de ambos operandos. No se convierte así una cadena, un objeto ni un arreglo en esta fase.
- Dos enteros se comparan sin conversión a float; pares numéricos mixtos emplean f64 conforme a los casos diferenciales de PHP. NaN no es igual ni ordenado, y spaceship produce +1 ante comparación desordenada, en ambas orientaciones. Se conservan los casos de infinito y cero con signo.
- La VM numérica existente delega los nuevos operadores a `binary`; la VM general utiliza la misma implementación tras desreferenciar. Las comparaciones estrictas conservan sus rutas anteriores. No se añade unsafe, FFI ni dependencias.
- Se amplía la expectativa histórica de spaceship en control_contracts (caso positivo y rechazo de encadenamiento); el rechazo de igualdad débil de arrays permanece, ahora en ejecución, no en léxico. No se reduce ningún umbral.
- 253 casos positivos independientes, 11 rechazos y 6 cargas descriptivas en los tres modos. Comparación contra PHP 8.4.27 obligatoria para publicar. Pruebas de referencia auxiliares con PHP 8.4.24 no sustituyen la compilación Rust ni el laboratorio real.
- Pendientes: comparación de cadenas numéricas/no numéricas, coerciones generales, igualdad de arrays y objetos, diagnósticos, optimización integral. No se afirma compatibilidad completa.
