#!/usr/bin/env bash
set -euo pipefail
export LC_ALL=C
E="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd -P)"
BIN="${1:?CLI Release required}"
REF="${2:?PHP 8.4.27 reference required}"
OUT="${3:?Evidence directory required}"
[[ -x "$BIN" && -x "$REF" ]]
[[ "$("$REF" -n -r 'echo PHP_VERSION;')" == 8.4.27 ]]
mkdir -p -- "$OUT"
sha256sum -- "$BIN" "$REF" > "$OUT/binaries.sha256"
printf 'case\tmode\tphp_exit\trust_exit\tresult\n' > "$OUT/results.tsv"
fail=0; total=0
for source in "$E"/fixtures/r30/*.php; do
    case_id="${source##*/}"; case_id="${case_id%.php}"
    D="$OUT/$case_id"; mkdir -p -- "$D"
    php_rc=0
    timeout 30s "$REF" -n -d display_errors=1 -d error_reporting=32767 -d log_errors=0 "$source" > "$D/php.stdout" 2> "$D/php.stderr" || php_rc=$?
    oracle_ok=0
    python3 -I -B - "${source%.php}.expected" "$source" "$D/oracle.expected" <<'PY_EXPECTED'
from pathlib import Path
import os, sys
Path(sys.argv[3]).write_bytes(Path(sys.argv[1]).read_bytes().replace(b'@FIXTURE@',os.fsencode(sys.argv[2])))
PY_EXPECTED
    if [[ "$php_rc" == 0 && ! -s "$D/php.stderr" ]] && cmp -s "$D/php.stdout" "$D/oracle.expected"; then oracle_ok=1; fi
    for mode in contiguous segmented; do
        flags=(--php-fatal -d display_errors=1 -d error_reporting=32767)
        if [[ "$mode" == segmented ]]; then flags+=(--segmented-arrays); fi
        rc=0
        timeout 30s "$BIN" "${flags[@]}" "$source" > "$D/$mode.stdout" 2> "$D/$mode.stderr" || rc=$?
        result=FAIL
        if [[ "$oracle_ok" == 1 && "$rc" == "$php_rc" ]] && cmp -s "$D/php.stdout" "$D/$mode.stdout" && cmp -s "$D/php.stderr" "$D/$mode.stderr"; then
            result=PASS
        else
            fail=$((fail+1))
            diff -u "$D/php.stdout" "$D/$mode.stdout" > "$D/$mode.stdout.diff" || true
            diff -u "$D/php.stderr" "$D/$mode.stderr" > "$D/$mode.stderr.diff" || true
        fi
        total=$((total+1))
        printf '%s\t%s\t%s\t%s\t%s\n' "$case_id" "$mode" "$php_rc" "$rc" "$result" | tee -a "$OUT/results.tsv"
    done
done
sha256sum --check --quiet --strict "$OUT/binaries.sha256"
printf 'DIFFERENTIAL_TOTAL: %s\nDIFFERENTIAL_FAILURES: %s\n' "$total" "$fail"
[[ "$total" == 34 && "$fail" == 0 ]]
