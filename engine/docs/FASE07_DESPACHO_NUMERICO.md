# Fase 07 — Despacho numérico 0.19.1

Base publicada: 0.18.0. 0.19.0 fue rechazada, no es base de instalación.
Su protocolo de 504 mediciones produjo ratios emparejados 0.8046, 0.9029,
1.0930; el primer tamaño también incumplió repetibilidad. No se reduce
ningún umbral. No se atribuye causalidad al código generado sin medirlo.

La candidata especializa sólo módulos de un marco sin instrucciones de
identidad, arrays, cadenas o concatenación. Se valida todo el programa
antes de clasificar. Se traduce a un código privado copiable y se asigna
un banco de registros numéricos `Copy` sin destructor. La suma entera
comprobada y la comparación entera se despachan directamente; para
desbordamiento, tipos restantes u otras operaciones se conserva `binary`
de 0.18.0. No se cambia el ejecutor general ni sus operaciones. No hay
replay, ejecución especulativa, FFI ni unsafe. Los saltos conservan los
índices de las instrucciones originales, un paso de fuel por instrucción.
La salida usa las funciones existentes. Las reservas de ambas estructuras
son fallibles y están acotadas por los límites lógicos ya validados; no
constituyen un presupuesto global de memoria física. La predecodificación
agrega costo de inicio y una segunda representación temporal de la IR.

La clasificación es determinista, no Predictor. Se excluyen las cadenas
para que los registros no contengan tipos con destrucción dinámica. Los
programas excluidos siguen usando el ejecutor general de 0.18.0. No se
cambia el compilador, DataCore ni Lifecycle. No se cambia execution_probe.

Validación: pruebas de equivalencia con el ejecutor general, incluyendo
límites, overflow, tipos, saltos y bucles generados. Se conservan los
13 criterios de regresión previa y los tres del despacho: ratio <=1.15
para 4096; <=0.80 para 65536 y 262144, repetibilidad <=1.15 en ambas
versiones. Se conservan las seis sesiones ABBA/BAAB, CPU fijada y 504
observaciones. El rechazo anterior se copia al nuevo directorio de
resultados si está disponible. No se modifica el directorio histórico.

No se ha compilado en el entorno de preparación ni hay una mejora medida
hasta ejecutar las pruebas en el laboratorio.
