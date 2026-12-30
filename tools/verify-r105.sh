#!/usr/bin/env bash
# Build and exercise the public R105 CLI without the external laboratory.
set -euo pipefail

case "$#" in
    0) rust_tests=false ;;
    1)
        if [[ "$1" != --rust-tests ]]; then
            printf 'Usage / Uso: %s [--rust-tests]\n' "$0" >&2
            exit 2
        fi
        rust_tests=true
        ;;
    *)
        printf 'Usage / Uso: %s [--rust-tests]\n' "$0" >&2
        exit 2
        ;;
esac

cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
scratch=$(mktemp -d)
trap 'rm -rf -- "$scratch"' EXIT
export CARGO_NET_OFFLINE=true CARGO_INCREMENTAL=0 LC_ALL=C
unset CARGO_ENCODED_RUSTFLAGS
export RUSTFLAGS='-Dunsafe-code -Dwarnings'

rustc --version
cargo --version
host=$(rustc --version --verbose | awk '$1 == "host:" { print $2 }')
[[ -n "$host" ]]
sha256sum --quiet --strict -c ENGINE.sha256
printf 'Engine manifest before build / Manifiesto previo: PASS\n'

cargo_args=(--manifest-path engine/Cargo.toml --release --offline --locked
    --target "$host" --target-dir "$scratch/target")
if [[ "$rust_tests" == true ]]; then
    cargo test "${cargo_args[@]}" --no-fail-fast
else
    cargo build "${cargo_args[@]}" --bin php_rust
fi
bin="$scratch/target/$host/release/php_rust"
printf '50000' > "$scratch/function.expected"

check_case() {
    local input=$1 expected=$2
    shift 2
    if ! "$bin" --php-fatal "$@" "$input" > "$scratch/stdout" 2> "$scratch/stderr"; then
        printf 'Execution failed / Falló la ejecución: %s\n' "$input" >&2
        cat "$scratch/stderr" >&2
        return 1
    fi
    if [[ -s "$scratch/stderr" ]]; then
        printf 'Unexpected stderr / Salida de error inesperada: %s\n' "$input" >&2
        cat "$scratch/stderr" >&2
        return 1
    fi
    if ! cmp "$expected" "$scratch/stdout"; then
        printf 'Output differs / La salida difiere: %s\n' "$input" >&2
        return 1
    fi
}

for mode in contiguous segmented; do
    flags=()
    if [[ "$mode" == segmented ]]; then
        flags+=(--segmented-arrays)
    fi
    check_case benchmark/funcion.php "$scratch/function.expected" "${flags[@]}"
    check_case engine/fixtures/r29/html_template.php engine/fixtures/r29/html_template.expected "${flags[@]}"
    check_case engine/fixtures/r29/switch_template.php engine/fixtures/r29/switch_template.expected "${flags[@]}"
    printf '%s: 3/3 PASS\n' "$mode"
done

sha256sum --quiet --strict -c ENGINE.sha256
printf 'Engine manifest after build / Manifiesto posterior: PASS\n'
printf 'CLI SHA-256: '
sha256sum "$bin" | cut -d ' ' -f 1
