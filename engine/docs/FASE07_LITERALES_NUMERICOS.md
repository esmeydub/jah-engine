# Fase 07 — Literales numéricos (0.29.0)

Amplía el lexer y la conversión de literales compartida por expresiones y parámetros predeterminados. Admite hexadecimal, binario, octal explícito y tradicional, separadores entre dígitos, exponente con signo y fracciones sin dígito a un lado del punto. Los prefijos se reconocen antes del exponente; los separadores se validan por grupo y base. La normalización usa una reserva falible solamente cuando hay separadores. Se conservan los límites de fuente, profundidad y constantes; no se toca la VM.

Alcance: enteros de magnitud hasta i64::MAX y flotantes finitos; los literales enteros desbordados y flotantes infinitos se rechazan incluso cuando PHP los admite. No se amplía el tratamiento de signos unarios generales, conversiones de cadenas numéricas, concatenación adyacente sin espacios ni niveles de break/continue (solo decimal positivo sin separadores).

Validación: 24 programas diferenciales en ambos modos, 13 rechazos en ambos modos, 37 contratos Rust por perfil, 126 mediciones descriptivas de CLI. Conserva los criterios previos de regresión (incluidas ocho sesiones de lotes). No equivale a paridad completa de PHP.
