# B36 R25 - Importaciones agrupadas y nombres lexicos

Candidata de desarrollo, no compilada en el entorno de preparacion.

Padre B36 R24: 317/4920 PHPT, 15 ganadas, 0 perdidas; 4610 ejecutadas; 1610 pruebas Rust incluyendo doctests y 40 diferenciales aprobados. Reproduccion estricta de R23 verificada. Rendimiento pendiente; PUBLICATION: HELD.

## Alcance R25

- Grupos de imports de clase y funcion, grupos mixtos y prefijos anidados, alias y coma final.
- Tabla separada de alias de constantes, sensible a mayusculas; consumo limitado al catalogo de constantes incorporadas ya implementado (PHP_INT_*, constantes de error y PHP_EOL). Se admiten declaraciones de imports no utilizados, sin cargar archivos ni afirmar que existen los simbolos.
- __CLASS__, __FUNCTION__, __METHOD__, __TRAIT__ (vacio fuera de traits), __NAMESPACE__, self::class y parent::class en el dominio de declaraciones admitido. Los defaults son resueltos en el ambito de declaracion. static::class sigue fuera de alcance.
- Preservacion de posiciones originales, presupuestos de nombres e imports; sin cambios en IR, VM, memoria o dependencias.
- 16 nuevos contratos Rust (12 fixtures positivos y 4 grupos de rechazo/limites); 24 diferenciales nuevos previstos en ambos modos. Los 32 fixtures PHP de R23/R24/R25 se ejecutaron y compararon con las salidas esperadas en PHP 8.4.24.
- Dos expectativas de rechazo R24 se precisaron para imports ahora validos: grupo malformado y uso de constante de usuario desconocida. No se eliminan contratos.

## Pendiente

Compilar y ejecutar en Rust 1.99.0 y PHP 8.4.27. Ejecutar suite Release, 64 diferenciales acumulados, PHPT y comprobar ausencia de perdidas. Sin promesa de ganancia PHPT. No se implementa const de usuario, define, constantes de clase, autoload, traits ni enlace estatico tardio. Rendimiento y seguridad integral pendientes. El arnes historico mantiene los hashes fisicos verificados en R24; sus IDs reportados son diferentes y se contrastan como tales.
