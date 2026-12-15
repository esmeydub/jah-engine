# Fase 07 — 0.46.0: formato textual de flotantes

Base obligatoria: 0.45.0 publicada en `results/phase07-numeric-cast.rfIZCLNT`. Referencia local PHP 8.4.27 NTS x86_64, `-n`, precision=14, LC_ALL=C. PHP auxiliar 8.4.24.

## Alcance

- Un único conversor en `execution/float_text.rs` para cast a string, concatenación de escalares y echo en ambas rutas VM. Usa el formateador científico de Rust con 13 cifras después del punto (14 significativas); elimina ceros finales y decide notación a partir del exponente redondeado. Exponente menor que -4 o mayor o igual que 14: E mayúscula, signo explícito, sin ceros iniciales y al menos un dígito después del punto. En decimal elimina fracción vacía. NaN, infinito y cero negativo tratados explícitamente.
- Dos buffers fijos de 32 bytes y un arreglo de 14 dígitos; sin String temporal ni dependencias externas. Comprueba capacidad y formato antes de copiar. No garantiza ausencia de toda asignación en la biblioteca estándar, ni superioridad de rendimiento. Mantiene la reserva acotada del resultado y los límites existentes de salida y cadena. El coste de formatear un binary64 es acotado; las instrucciones de echo siguen sujetas a fuel y límite de salida. Cast y concat mantienen el presupuesto de trabajo lógico acumulado de 64 MiB; no es un límite global de memoria.
- Se amplía la ruta de salida numérica sin modificar elegibilidad ni representación de Slot. No cambia la semántica de comparación entre flotantes y cadenas no numéricas, ni la conversión numérica explícita o implícita. Precisión configurable, locale dinámico, diagnósticos de conversiones de arreglos/objetos y paridad total pendientes. Este subconjunto fija la precisión de PHP por defecto a 14, no implementa ini_set.

## Validación

921 casos positivos (1842 ejecuciones en ambos modos), 6 rechazos (12 ejecuciones), 10 contratos Rust. Se promovieron los tres antiguos rechazos de float a texto/concat de los dos validadores anteriores a positivos; 650 + 1178 casos comprobados con PHP auxiliar. Matriz nueva: 300 flotantes finitos en tres contextos, valores especiales, límites de notación, efectos laterales y COW. El oráculo Python de formato a 14 cifras fue contrastado con PHP auxiliar. Seis cargas nuevas de referencia (126 observaciones de laboratorio). El entorno de preparación no dispone de rustc/Cargo: compilación Rust, pruebas diferenciales nativas y mediciones pendientes. Instrumentos y umbrales anteriores intactos. No modificar PHP del sistema. Si falla un control, no publicar.
