#!/usr/bin/env bash
set -euo pipefail

repo_dir=$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)
cd "$repo_dir"

fail() {
    echo "repository gate: $*" >&2
    exit 1
}

legacy_pattern='p''iro|plasma[-_ ]?stats'
if git grep -IniE "$legacy_pattern" || git ls-files | grep -Ei "$legacy_pattern"; then
    fail "legacy product identity remains in tracked content or paths"
fi

required=(
    Cargo.toml Cargo.lock src/main.rs src/lib.rs
    tests/golden/panel_h.html tests/golden/panel_v.html
    tests/golden/tooltip.html
    tests/fixtures/oracle/oracle_render_full.toml
    plasma-top install.sh uninstall.sh packaging/plasma-top-launcher
    service/plasma-top.service service/plasma-top-user.service
    packaging/aur/PKGBUILD packaging/aur/plasma-top.install
)
for path in "${required[@]}"; do
    [[ -f "$path" ]] || fail "missing required product/evidence file: $path"
done

mapfile -t python_files < <(
    find . -type f -name '*.py' \
        -not -path './.git/*' -not -path './.venv/*' \
        -not -path './target/*' -not -path './.agents/*' -not -path './.tmp/*' \
        -printf '%P\n' | sort
)
expected_python='tools/qt_shot.py'
[[ "${python_files[*]}" == "${expected_python//$'\n'/ }" ]] || {
    printf 'repository gate: unexpected Python files:\n%s\n' "${python_files[*]:-(none)}" >&2
    exit 1
}

production_surfaces=(plasma-top install.sh uninstall.sh packaging service plasmoid .github)
if rg -n '(python[0-9]*|src/[^ ]*\.py|python_oracle|parity_runner)' \
    "${production_surfaces[@]}"; then
    fail "Python runtime path remains on a production surface"
fi

mapfile -t handwritten_code < <(
    git ls-files --cached --others --exclude-standard -- \
        '*.rs' '*.qml' '*.js' '*.py' '*.sh'
)
handwritten_code+=(plasma-top packaging/plasma-top-launcher packaging/aur/PKGBUILD packaging/aur/plasma-top.install)
oversized_code=()
for path in "${handwritten_code[@]}"; do
    [[ -f "$path" ]] || continue
    case "$path" in
    tests/fixtures/* | tests/golden/* | */generated/* | *.generated.*) continue ;;
    esac
    line_count=$(awk 'END { print NR }' "$path")
    if ((line_count > 1000)); then
        oversized_code+=("$path ($line_count lines)")
    fi
done
if ((${#oversized_code[@]})); then
    printf 'repository gate: handwritten code exceeds 1,000 lines:\n' >&2
    printf '  %s\n' "${oversized_code[@]}" >&2
    exit 1
fi

mapfile -t production_rust < <(
    find src -type f -name '*.rs' \
        -not -name 'tests.rs' -not -path '*/tests/*' \
        -print | sort
)
if rg -n -U '#\[cfg\([^]]*\btest\b[^]]*\)\][[:space:]]*(?:#\[[^]]*\][[:space:]]*)*(?:pub(?:\([^)]*\))?[[:space:]]+)?mod[[:space:]]+[[:alnum:]_]+[[:space:]]*\{' "${production_rust[@]}" ||
    rg -n '^[[:space:]]*#\[(?:[[:alnum:]_]+::)?test(?:\([^]]*\))?\]' "${production_rust[@]}" ||
    rg -n '^[[:space:]]*mod tests[[:space:]]*\{' "${production_rust[@]}"; then
    fail "inline Rust test module remains in production code"
fi

grep -Fqx 'ExecStart=/usr/bin/plasma-top daemon' service/plasma-top.service ||
    fail "system service launcher drift"
grep -Fqx 'ExecStart=%h/.local/bin/plasma-top daemon' service/plasma-top-user.service ||
    fail "user service launcher drift"
grep -Fq 'exec /usr/lib/plasma-top/plasma-top "$@"' packaging/plasma-top-launcher ||
    fail "package launcher drift"
grep -Fqx 'rust-version = "1.100.1"' Cargo.toml ||
    fail "Cargo Rust version policy drift"
grep -Fqx 'channel = "1.100.1"' rust-toolchain.toml ||
    fail "repository Rust toolchain policy drift"
grep -Fqx '      - name: Install Rust toolchain (1.100.1)' .github/workflows/baseline.yml ||
    fail "CI Rust toolchain name drift"
grep -Fqx '        uses: dtolnay/rust-toolchain@1.100.1' .github/workflows/baseline.yml ||
    fail "CI Rust toolchain action drift"
grep -Fq "makedepends=('cargo>=1.100.1' 'git')" packaging/aur/PKGBUILD ||
    fail "AUR Rust build dependencies drift"
rg -Fq 'canonical_width_covers_every_tooltip_item' \
    src/render/formatter.rs src/render/formatter ||
    fail "canonical-width closure test missing"
rg -Fq 'html.contains("<table")' src/render/mono.rs src/render/mono ||
    fail "table-free render assertion missing"

echo "repository gate: ok"
