def supports_architecture_skipif(raw):
    """Recognize side-effect-free architecture predicates with a literal skip explanation."""
    return re.fullmatch(
        rb"""(?is)\s*<\?php\s+if\s*\(\s*
             (?:PHP_INT_(?:SIZE|MAX)\s*(?:!==|!=|===|==|<=|>=|<|>)\s*[0-9]+
                |\(\s*1\s*<<\s*31\s*\)\s*<\s*0)
             \s*\)\s*(?P<braced>\{\s*)?
             (?:(?:die|exit)\s*\(\s*(?:"skip[^"$\\]*"|'skip[^'\\]*')\s*\)
                |print\s+(?:"skip[^"$\\]*"|'skip[^'\\]*'))
             \s*;\s*(?(braced)\}\s*)(?:\?>)?\s*""",
        raw,
        flags=re.VERBOSE,
    ) is not None


def measure_architecture_skipif(binary, php, matcher, path, sections, reference_exit, php_fatal, ini, reference_path):
    source = sections["SKIPIF"]
    controls = [(php, [*php_reference_profile(reference_path), *ini], reference_path.parent)]
    diagnostics = ["--php-fatal"] if php_fatal else []
    controls.extend((binary, [*flags, *diagnostics, *ini], path.parent) for flags in MODES.values())
    for executable, options, directory in controls:
        control = directory / ".architecture-skipif.php"
        control.parent.mkdir(parents=True, exist_ok=True)
        control.write_bytes(source)
        code, stdout, stderr = run_mode(executable, options, control)
        if code != 0 or stdout or stderr:
            return {"estado": "PENDIENTE_ARNES", "requisitos": ["SKIPIF", "PERFIL_NO_REPRODUCIDO"]}
    result = measure_supported_ini(binary, php, matcher, path, sections, reference_exit, php_fatal, ini, reference_path)
    if "referencia_perfil_ini" in result:
        result["referencia_skipif"] = result.pop("referencia_perfil_ini")
    return result
