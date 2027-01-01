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
    elif result["estado"] == "PENDIENTE_ARNES" and "INI" not in sections:
        result["requisitos"] = ["SKIPIF", "PERFIL_PHP_NO_REPRODUCIDO"]
    return result


def supports_readonly_probes(raw):
    """Admit standalone guards whose calls only inspect the test process."""
    opener = re.match(rb"\s*<\?php\s+", raw, flags=re.IGNORECASE)
    if opener is None or len(raw) > 4096:
        return False
    text = raw[opener.end():].strip()
    if text.endswith(b"?>"):
        text = text[:-2].rstrip()

    literal = rb"""(?:"[A-Za-z0-9_.: <>+-]{0,120}"|'[A-Za-z0-9_.: <>+-]{0,120}')"""
    flag = rb"""(?:"(?:SKIP_[A-Z_]+|USE_ZEND_ALLOC|USE_TRACKED_ALLOC)"|'(?:SKIP_[A-Z_]+|USE_ZEND_ALLOC|USE_TRACKED_ALLOC)')"""
    predicate = rb"(?:[!]?[ \t]*(?:defined|extension_loaded|function_exists)\s*\(\s*" + literal + rb"\s*\)"
    predicate += rb"|[!]?[ \t]*method_exists\s*\(\s*" + literal + rb"\s*,\s*" + literal + rb"\s*\)"
    predicate += rb"|[!]?[ \t]*getenv\s*\(\s*" + flag + rb"\s*\)(?:\s*(?:===|!==|==|!=)\s*" + literal + rb")?"
    version = rb"""(?:"[0-9]+(?:\.[0-9]+){1,3}"|'[0-9]+(?:\.[0-9]+){1,3}')"""
    comparison = rb"""(?:"(?:<|<=|>|>=|==|!=)"|'(?:<|<=|>|>=|==|!=)')"""
    predicate += rb"|version_compare\s*\(\s*PHP_VERSION\s*,\s*" + version + rb"\s*,\s*" + comparison + rb"\s*\)"
    predicate += rb"|PHP_OS_FAMILY\s*(?:===|!==|==|!=)\s*" + literal
    predicate += rb"|PHP_INT_(?:SIZE|MAX)\s*(?:!==|!=|===|==|<=|>=|<|>)\s*[0-9]+)"
    notice = rb"""(?:"(?:skip|xfail)[^"$\\]*"|'(?:skip|xfail)[^'\\]*')"""
    clause = re.compile(
        rb"(?://[^\r\n]*[\r\n]+\s*)*if\s*\(\s*" + predicate
        + rb"(?:\s*(?:&&|\|\|)\s*" + predicate + rb")*\s*\)\s*(?P<body>\{\s*)?"
        + rb"(?:(?:die|exit)\s*\(\s*" + notice + rb"\s*\)|print\s+" + notice + rb")\s*;\s*(?(body)\}\s*)",
        flags=re.IGNORECASE,
    )
    for _ in range(8):
        matched = clause.match(text)
        if matched is None:
            return False
        text = text[matched.end():].lstrip()
        if not text:
            return True
    return False
