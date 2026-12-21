# Compiler and language

[Technical notes / Notas técnicas](README.md) · [JAH Engine](../README.md)

These are condensed English editions of the historical records. Each link opens the corresponding Spanish original. Version numbers and scope refer to the revision described.

<a id="note-0"></a>

## B36 R24 · Lexical name resolution

A pass before signature and class planning tracks namespace boundaries, records imports in source order and resolves names without rewriting PHP source. The VM receives its existing IDs and diagnostics retain byte offsets. Braced and semicolon namespaces, class and function aliases, global fallback for unqualified calls, `__NAMESPACE__` and class-name literals work within the R23 domains. The pass allows 256 scopes and imports, 128 bytes per prepared name, 1 MiB for names and 16 MiB of estimated comparisons. Grouped imports, dynamic names and autoloading remained open.

[Español · B36 R24 · Resolución léxica de nombres](../engine/docs/B36_R24_NAMESPACES.md) · [Index](README.md)

<a id="note-1"></a>

## B36 R25 · Grouped imports and lexical names

Grouped imports accept class, function and mixed entries, nested prefixes, aliases and a trailing comma. A separate case-sensitive alias table resolves supported built-in constants. Declaring an unused import does not load a file or establish that the symbol exists. Magic constants and `self::class` and `parent::class` use the declaration scope, including parameter defaults. Late binding via `static::class` remained outside this revision. Tests covered both array modes.

[Español · B36 R25 · Importaciones agrupadas y nombres léxicos](../engine/docs/B36_R25_LEXICAL_IMPORTS.md) · [Index](README.md)

<a id="note-2"></a>

## B36 R26 · Destructuring by value

Assignments using `list()` and square brackets support positional selection, skipped positions, explicit keys and nested patterns using the same syntax. The implementation works by value within the supported assignment domain. The 52 PHPT cases that first stopped at `list` in R25 represented candidates for investigation. A later blocker could still prevent a pass. The parent passed 335 cases in both modes.

[Español · B36 R26 · Desestructuración por valor](../engine/docs/B36_R26_DESTRUCTURING.md) · [Index](README.md)

<a id="note-3"></a>

## B36 R27 · Heredoc and nowdoc

The scanner recognizes ASCII labels with optional single or double quotes, binary prefixes and LF, CRLF or CR line endings. It separates the closing delimiter from the body and handles flexible indentation before processing the literal. The distinction between heredoc interpolation and literal nowdoc text remains significant. R26 had 356 passing cases. Its 51 first blockers in this family were an inventory for testing.

[Español · B36 R27 · Literales heredoc y nowdoc](../engine/docs/B36_R27_DOCUMENT_LITERALS.md) · [Index](README.md)

<a id="note-4"></a>

## B36 R28 · Nullsafe navigation

The lexer recognizes `?->` for supported property accesses and method calls. A null receiver skips the rest of the chain, including argument evaluation. A non-null receiver follows the normal object path. The scope is bounded by existing object and control-flow support. The design preserves the difference between a skipped operation and a method that runs and returns null.

[Español · B36 R28 · Navegación nullsafe](../engine/docs/B36_R28_NULLSAFE.md) · [Index](README.md)

<a id="note-5"></a>

## B36 R29 · Alternative control syntax and templates

The parser adapts PHP control structures written with colons and end keywords to the existing control-flow machinery. Template handling must retain literal text and respect transitions between PHP and HTML. This revision builds on the 376 PHPT passes of R28. Its validation scope covers the implemented constructs and combinations. General compatibility with arbitrary PHP templates remained unverified.

[Español · B36 R29 · Sintaxis alternativa de control y plantillas](../engine/docs/B36_R29_ALTERNATIVE_CONTROL.md) · [Index](README.md)

<a id="note-7"></a>

## R43 · Arrow functions and Closure integration

A distinct `Fn` token introduces an arrow function. The frontend distinguishes the parameter list from the expression after `=>`. Free variables are captured by value, and parameters shadow variables of the same name. The implementation reuses R42 call frames and capture snapshots. Global `static fn` and `static function` omit `$this`. Nested closures in arrow expressions, transitive captures and rebinding remained open. Nine Rust tests and five PHP fixtures were prepared.

[Español · R43 — Funciones flecha e integración al runtime Closure](../engine/docs/B36_R43_ARROW_CLOSURES.md) · [Index](README.md)
