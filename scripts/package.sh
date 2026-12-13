#!/usr/bin/env bash
# Genera el paquete de distribución que consume scripts/install.sh.
#
# Resultado:
#   dist/hypermouse-<target>.tar.gz
#   dist/hypermouse-<target>.tar.gz.sha256
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
version="$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -n 1)"
target="$(rustc -vV | sed -n 's/^host: //p')"
name="hypermouse-${target}"
dist="$root/dist"

[ -n "$version" ] || {
    echo "No se pudo leer la versión de Cargo.toml" >&2
    exit 1
}
[ -n "$target" ] || {
    echo "No se pudo detectar el target de Rust" >&2
    exit 1
}

echo "Compilando HyperMouse $version para $target…"
cargo build --release --manifest-path "$root/Cargo.toml"

rm -rf "$dist/$name" "$dist/$name.tar.gz" "$dist/$name.tar.gz.sha256"
mkdir -p "$dist/$name"

install -m 755 "$root/target/release/hypermouse" "$dist/$name/hypermouse"
install -m 644 "$root/packaging/hypermouse.desktop" "$dist/$name/hypermouse.desktop"
install -m 644 "$root/README.md" "$dist/$name/README.md"
install -m 644 "$root/LICENSE" "$dist/$name/LICENSE"

tar -czf "$dist/$name.tar.gz" -C "$dist" "$name"
(
    cd "$dist"
    sha256sum "$name.tar.gz" > "$name.tar.gz.sha256"
)

# Instalador listo para `curl | sh`. En CI se sustituye el repositorio de
# ejemplo por el repositorio real que publica la release.
sed "s|linux-optimizations/hypermouse|${GITHUB_REPOSITORY:-linux-optimizations/hypermouse}|g" \
    "$root/scripts/install.sh" > "$dist/install.sh"
chmod 755 "$dist/install.sh"

echo
echo "Paquete listo:"
ls -lh "$dist/$name.tar.gz" "$dist/$name.tar.gz.sha256" "$dist/install.sh"
