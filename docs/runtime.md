# Runtime design

[Technical notes / Notas técnicas](README.md) · [JAH Engine](../README.md)

These are condensed English editions of the historical records. Each link opens the corresponding Spanish original. Version numbers and scope refer to the revision described.

<a id="note-12"></a>

## Phase 04 · Deterministic core

The initial safe Rust core represents internal undefined values, null, booleans, signed 64-bit integers, binary64 floats and byte strings. Byte strings may contain arbitrary bytes. PackedValues holds contiguous temporaries. On failed insertion or out-of-bounds replacement the unconsumed value is returned to its caller. PHP conversions and operators were deferred. Tests used offline, locked debug and Release builds, compile-fail checks and PHP 8.4.27 reference observations. Global memory budgets and physical locality remained open.

[Español · PHP–Rust Engine — Fase 04, núcleo determinista inicial](../engine/docs/FASE04.md) · [Index](README.md)

<a id="note-13"></a>

## Phase 05 · Value semantics

Version 0.2.0 introduced shared ownership for byte strings and arrays. Mutations must preserve the observable independence of values after copying. The earlier design used 32 bytes for Value, ByteString and PackedValues on x86-64. The revision treats representation size, allocation behavior and execution time as separate measurements. Its installation procedure keeps a prior copy for recovery but cannot guarantee atomic recovery from power loss between renames.

[Español · Fase 05 — primera integración de estructuras con semántica de valor (0.2.0)](../engine/docs/FASE05.md) · [Index](README.md)

<a id="note-17"></a>

## Phase 05 · Identity and explicit roots

Heap slots store objects, reference cells and roots. Identifiers combine a 32-bit slot index with a 32-bit serial to detect stale handles. Object and reference tokens are non-owning. Live variables and temporaries must register roots explicitly. The initial model used ordered dynamic properties with binary keys and linear lookup. Tests checked identity and collection separately from the cost of making Value smaller.

[Español · Fase 05 — 0.3.0: identidad y raíces explícitas](../engine/docs/FASE05_IDENTIDAD.md) · [Index](README.md)

<a id="note-15"></a>

## Phase 05 · Stabilization candidate 0.3.1

The validated 0.3.0 build had a 16-byte Value, yet growth and preallocated tests for 262,144 slots were slower than 0.1.0. The candidate examined the fast path of PackedValues push. Reservation, ABI, inlining and drop behavior were all potential contributors. The design required measurements on the target system before promotion, alongside functional and compile-fail checks.

[Español · Fase 05: estabilización 0.3.1 (candidata)](../engine/docs/FASE05_ESTABILIZACION.md) · [Index](README.md)

<a id="note-14"></a>

## Phase 05 · Code generation and stabilization

The 0.3.2 candidate retained the behavior and benchmarks of 0.3.1 after that candidate missed the temporary-storage performance threshold. It tested the effect of code generation across the library and executable boundary. The earlier four ratios were 0.9292, 0.9471, 0.9333 and 0.9469. This step kept the semantic scope fixed while investigating the performance change.

[Español · Fase 05: estabilización por generación de código (0.3.2 candidata)](../engine/docs/FASE05_CODEGEN.md) · [Index](README.md)

<a id="note-16"></a>

## Phase 05 · Finalization and weak references

Version 0.4.0 adds a sparse registry for objects requiring finalization. Ordinary collection avoids the finalizer search when the registry is empty. A weak object identifier does not keep the object alive. Upgrading it either creates a registered strong root or reports that the object is unavailable. The protocol keeps the Value layout and copy-on-write behavior unchanged. This was a native lifetime model before PHP destructor execution.

[Español · F05 — protocolo de finalización y referencias débiles (0.4.0)](../engine/docs/FASE05_FINALIZACION.md) · [Index](README.md)

<a id="note-19"></a>

## Phase 06 · Segmented arrays

Version 0.5.0 adds an opt-in segmented representation. The directory owns shared blocks of 256 values each. Copies initially share the array root. The first write to a shared copy duplicates the directory and detaches the affected block. Directory work grows with the number of blocks. The default constructor keeps contiguous storage. The design is an internal array representation with separate memory and performance tradeoffs.

[Español · Fase 06 — representación segmentada experimental (0.5.0)](../engine/docs/FASE06_SEGMENTOS.md) · [Index](README.md)

<a id="note-18"></a>

## Phase 06 · Explicit layout preparation

The 0.6.0 preparation operations convert dense arrays between contiguous and segmented layouts. They preserve order, the next automatic index, logical limits and identity edges. The new representation becomes visible only after fallible reservations complete. Preparation copies values once and has its own allocation cost. Associative layouts remain outside these conversions, and the default stays contiguous.

[Español · Fase 06: preparación explícita y temporales homogéneos (0.6.0)](../engine/docs/FASE06_ORGANIZACION.md) · [Index](README.md)

<a id="note-8"></a>

## C01-B01 R1 · Array root ownership

In the domain activated by ElementAlias and ElementBind, the earlier states for undefined values, scalars, flat arrays and scalar references gain a distinct state for a reference cell containing a flat array. The root determines which table a read or write reaches. Aliases must observe the same cell, while an independent copy can detach on write. The model tracks access and lifetime separately. Returning a flat array requires additional result inference and temporary-lifetime analysis, deferred to the next subtask.

[Español · C01-B01-R1 — Subbloque A: autoridad de raíz de tabla](../engine/docs/C01_B01_R1_RAIZ_TABLA.md) · [Index](README.md)

<a id="note-9"></a>

## C01-B01 R2 · Array roots and return values

The second candidate combines root ownership with by-value flat-array returns. A call result is inferred as a scalar or an array. Reading through a scalar reference yields the scalar, and reading through an array cell yields the array. A call cannot return the reference identifier itself. Parameter shapes remain monomorphic. The result must remain alive for its consumer, then release its temporary owner. Consumers are restricted conservatively until general liveness analysis can establish safety.

[Español · C01-B01-R2 - Subbloques A+B (candidato, no publicado)](../engine/docs/C01_B01_R2_RETORNO_TABLA.md) · [Index](README.md)

<a id="note-10"></a>

## C01-B01 R4 · Write costs after copy-on-write separation

The 65,536-element local fixture must print `65535:9`, exit successfully and leave stderr empty. The segmented path had charged a later write as if it had to materialize the block again. The proposed correction charges a smaller bounded cost only when the earlier separation has already made that block private. The diagnostic example changes the total from 1029+c to 805+c. Its instrumentation records the failure path separately from performance measurements.

[Español · C01-B01-R4 — Cobro de escritura posterior a colapso COW](../engine/docs/C01_B01_R4_PRESUPUESTO.md) · [Index](README.md)

<a id="note-11"></a>

## C01-B05 R1 · User classes and instance methods

The proposal combines object identity and method calls. Immutable class descriptors store a canonical ASCII name, ordered public untyped properties with literal scalar or null defaults, and methods. Instance state belongs to the heap. This first design restricts dispatch to explicit public methods with a unique normalized target across module classes. Inheritance and magic dispatch are outside its scope. The proposed limits include 65,536 source bytes, 16,384 instructions and 4,096 slots. The original note inventories 132 new tests awaiting integrated validation.

[Español · C01-B05-R1 — clases de usuario y métodos de instancia acotados](../engine/docs/C01_B05_R1_CLASES_USUARIO.md) · [Index](README.md)
