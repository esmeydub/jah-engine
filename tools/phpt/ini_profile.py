EXTENDED_INI_VALUES = {
    "ignore_repeated_errors": r"0|1",
    "ignore_repeated_source": r"0|1",
    "precision": r"-1|[0-9]|1[0-7]",
    "zend.assertions": r"-1|0|1",
    "zend.enable_gc": r"1",
    "assert.exception": r"0|1|on|off|true|false|yes|no",
    "zend.exception_ignore_args": r"0|1|On|Off|on|off",
}


def supported_ini_flags(raw):
    """Parse bounded INI values accepted by both CLI settings implementations."""
    try:
        directives = raw.decode("ascii").splitlines()
    except UnicodeDecodeError:
        return None
    flags = []
    for line in directives:
        line = line.strip()
        if not line or line.startswith(";"):
            continue
        name, separator, value = map(str.strip, line.partition("="))
        if separator and name in EXTENDED_INI_VALUES:
            if re.fullmatch(EXTENDED_INI_VALUES[name], value) is None:
                return None
            flags.extend(("-d", f"{name}={value}"))
        else:
            configured = ini_flags(line.encode("ascii"))
            if configured is None:
                return None
            flags.extend(configured)
    return flags


def php_reference_profile(reference_path):
    return [
        "-n", "-d", "display_errors=1", "-d", "error_reporting=32767", "-d", "log_errors=0",
        "-d", f"open_basedir={reference_path.parent}", "-d", "allow_url_fopen=0",
        "-d", "memory_limit=32M", "-d", "max_execution_time=3", "-d",
        "disable_functions=exec,shell_exec,popen,proc_open,system,passthru,file_put_contents,unlink,rename,copy,fsockopen,stream_socket_client",
    ]


def measure_supported_ini(binary, php, matcher, path, sections, reference_exit, php_fatal, ini, reference_path):
    source = sections.get("FILE")
    if source is None:
        source = sections["FILEEOF"].rstrip(b"\r\n")
    reference_path.parent.mkdir(parents=True, exist_ok=True)
    reference_path.write_bytes(source)
    kind, = EXPECTATIONS & sections.keys()
    expected = normalize(sections[kind])
    code, stdout, stderr = run_mode(php, [*php_reference_profile(reference_path), *ini], reference_path)
    matched, = official_matcher(php, matcher, expected, kind, [normalize(stdout + stderr)])
    if code is None or not 0 <= code <= 255 or stderr or not matched:
        return {"estado": "PENDIENTE_ARNES", "requisitos": ["INI", "PERFIL_PHP_NO_REPRODUCIDO"]}
    if reference_exit is not None and reference_exit != code:
        raise ValueError(f"El perfil INI cambió el código de referencia para {reference_path.name}")
    result = measure_case(binary, php, matcher, path, sections, code, php_fatal, ini)
    result["referencia_perfil_ini"] = {"exit": code, "stdout_sha256": digest(stdout)}
    return result
