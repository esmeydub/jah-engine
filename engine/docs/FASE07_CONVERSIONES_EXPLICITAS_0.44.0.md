# Fase 07 — 0.44.0: conversiones explícitas y concatenación escalar

Base obligatoria: 0.43.0 publicada en `results/phase07-object-comparison.Z0lZ111j`.
Referencia: PHP 8.4.27 NTS x86_64 verificado; comprobación auxiliar local PHP 8.4.24.

## Alcance

- Lexer: tokens `(int)`, `(integer)`, `(float)`, `(double)`, `(bool)`, `(boolean)`, `(string)`, `(binary)`, sin distinguir mayúsculas; espacios y tabuladores interiores. Precedencia de los signos unarios, inferior a potencia. No se admiten casts en defaults estáticos en este bloque.
- Booleano: reutiliza `Truth` y la semántica ya existente de escalares, arreglos y stdClass. No genera diagnósticos adicionales.
- Entero explícito: int/bool/null, arreglos vacíos/no vacíos, flotantes finitos dentro de rango con truncamiento, no finitos a cero; cadenas numéricas completas int exacto o flotante finito saturado, no finito a cero. Native float fuera de rango permanece rechazado (no sustituir por saturación).
- Flotante explícito: int/float/bool/null, arreglos vacíos/no vacíos y cadenas numéricas completas. La conversión decimal directa de cadenas preserva el signo de `-0` y `-00`. No se usa el entero intermedio para esa conversión.
- Cadena explícita y concatenación: cadenas binarias, enteros (buffer fijo decimal de 20 bytes), bool y null. Conversión a cadena del flotante pendiente de formato/precisión PHP; conversión de arreglo y objeto a cadena también pendiente. Cadenas parcialmente numéricas o no numéricas en casts numéricos siguen rechazadas; son casos de PHP aún no implementados, no errores equivalentes.
- Concatenación usa operandos prestados, calcula tamaño antes de reservar, una sola reserva para resultado no vacío de dos operandos, comparte almacenamiento existente si un operando es vacío y el límite de resultado coincide con el original. La copia posterior conserva COW. El cast de una cadena a cadena comparte el buffer con el mismo límite. No hay dependencia DataCore ni Predictor formal.
- `Cast` es una instrucción general validada por slots. La ruta especializada numérica conserva su criterio de selección: los casts int/float/string usan VM general, cast bool usa Truth ya existente.

## Recursos

64 MiB de unidades lógicas compartidas por concatenación (longitud resultante + 1), cast a cadena (longitud + 1), cast numérico de cadena (longitud + 1). La carga se computa incluso cuando los bytes son compartidos; representa tamaño lógico, no tiempo ni bytes copiados. Las otras conversiones de tamaño constante quedan acotadas por fuel. Se cobra antes de materializar o clasificar. Las funciones no reinician el presupuesto. Límite de cadena individual y salida existentes sin cambios. No hay presupuesto global de RSS ni diagnósticos completos.

## Validación

- 631 casos positivos independientes, 1262 ejecuciones en los dos modos; 11 rechazos, 22 ejecuciones. 12 contratos Rust nuevos; 6 cargas descriptivas, 126 observaciones previstas. Se verificó el oráculo auxiliar de los 631 casos y de las 6 cargas; no se ejecutó Rust en el entorno de preparación (no rustc/Cargo disponibles).
- Conservar todos los validadores, pruebas y umbrales de 0.43.0. Registrar diferencias contra referencia 8.4.27 antes de publicar.
- La instalación verifica conjunto y hashes de fuentes de la base y candidata, evidencia previa, compila offline debug/release, preserva código sin unsafe propio y ejecuta los instrumentos anteriores. No modifica PHP del sistema. 0.43.0 permanece estable si falla una prueba obligatoria.

## Revisión R1 — corrección del compilador

La candidata original no fue publicada: `compound_and_alias` falló en debug por `CompileError { offset: 25, message: "unexpected token" }`, al encontrar `.=` en `$b[0].='x'`. Evidencia: `results/phase07-scalar-cast.QSLAEyui`. No se modifica la base 0.43.0 ni se elimina el contrato fallido.

R1 admite `.=` en sentencias sobre elementos existentes de arreglos, rutas anidadas y propiedades estáticas simples, incluyendo arreglos de propiedades. Evalúa el RHS antes de recuperar el destino; los índices computados se evalúan una sola vez y los registros de variables simples conservan su carácter vivo. Reutiliza las instrucciones existentes de lectura, concatenación, escritura y limpieza de temporales. No altera la VM ni los presupuestos. Las rutas ausentes, append, otros operadores de asignación compuesta sobre rutas, `.=` como expresión y `.=` compuesto en cláusulas for permanecen fuera del alcance de esta revisión.

Conserva las 631 pruebas positivas y los 11 rechazos originales; agrega 14 positivos, 5 rechazos y 5 contratos Rust. Total previsto: 645 casos positivos / 1290 ejecuciones, 16 rechazos / 32 ejecuciones, 17 contratos Rust. Los instrumentos y umbrales se conservan. Se genera un directorio de resultados R1 separado, sin borrar el fallo anterior.
