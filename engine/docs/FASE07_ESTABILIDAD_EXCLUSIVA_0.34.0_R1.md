# 0.34.0 R1 — Revisión del instrumento de escritura exclusiva

La candidata funcional 0.34.0 aprobó 506 diferenciales y 22 rechazos dos veces; no fue publicada. Se conserva el motor 0.33.0 activo. R1 mantiene exactamente las fuentes de producción y los contratos de la candidata original, incluida la versión Cargo 0.34.0. Solo cambia el protocolo de medición y su instalación controlada.

## Evidencia previa

TAR de diagnóstico SHA256 `4afa29e177ca2a9c82e128212cab75d853d40d094aee61c7022385035f1a3305`. Los binarios de phase05_probe 0.33.0 y 0.34.0 son ELF PIE x86_64. Su sección .text de 298554 bytes tiene el mismo SHA256 `c2ca5a2cf32877229726ca977af084d6996f5e89317e9df137ea4c8bf48df593`; también coinciden todas las secciones salvo .note.gnu.build-id, .symtab, .strtab. main tiene dirección relativa 0x13e20 y tamaño 0x37d3. No se ejecutaron los binarios en el entorno de análisis. Los dos rechazos se preservan con hash y los originales no se alteran.

La prueba antigua mide 64 iteraciones en aproximadamente 0.8–1.3 microsegundos. A/B 1.0469 y 1.0398; repetibilidad B/B 1.1580 y 1.2858. El mismo binario 0.33.0 pasó de 1.0127 a 1.0702 de repetibilidad. El gobernador powersave es una observación posterior a los ensayos, no prueba causal. El código máquina idéntico descarta una diferencia de instrucciones de este probe, no variaciones de CPU, caché, ASLR, sistema o librerías.

## EXCLUSIVE_FIXED_BATCH_V1

Instrumento idéntico en copias temporales de ambas versiones, con compilación FAT LTO, sin modificación de configuración global. Se conserva la secuencia de dos escrituras, dos lecturas y black_box por iteración; 65536 iteraciones medidas en lugar de 64 y 4096 previas de calentamiento por muestra. Arreglo nuevo para cada muestra, creación fuera del intervalo cronometrado. Se comprueban checksum, longitud, primer y último elemento. Tiempo por iteración = ns totales / 65536; no se compara directamente con los tiempos crudos históricos.

Tamaños 4096,65536,262144. Afinidad a la primera CPU permitida distinta de 0, como antes. Calificación A1/A2 con el mismo binario de la base: seis sesiones ABBA/BAAB, 4 bloques por tamaño, 7 muestras medidas + 1 calentamiento registrado por bloque. 504 mediciones y 72 calentamientos. A1/A2 exige ratio mediano en [1/1.15,1.15], repetibilidad mediana por etiqueta <=1.15 en cada tamaño. Solo si pasa, A/B base/candidata con igual diseño, 504 mediciones y 72 calentamientos; ratio <=1.15 y repetibilidad <=1.15 en ambos. Sin reintentos, descarte de atípicos, ni elección posterior de tamaños. Los datos se guardan íntegros como JSONL.

El protocolo anterior se ejecuta también íntegro tras aprobar el nuevo, con 4536 observaciones, sus veredictos originales y los diez criterios no exclusivos sin cambios. Las tres decisiones de publicación exclusivas pasan al protocolo nuevo; el JSON conserva `results` y `legacy_gate` históricos y añade `publication_criteria` con los 13 criterios efectivos. El contador `measurements` conserva su significado histórico y se agrega `exclusive_measurements=1008`. Los otros gates de segmentos, preparación y despacho escalar permanecen intactos. Si falla la calificación o cualquier gate no se publica nada.

La revisión es explícita, no una declaración de aprobación de las pruebas anteriores. La compilación y las medidas nuevas requieren el laboratorio del usuario. No se interviene PHP del sistema ni DataCore.
