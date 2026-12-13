#!/usr/bin/env bash
# Mide el tamaño del binario de HyperMouse y, opcionalmente, su RSS en ejecución.
#
# Uso:
#   ./scripts/measure.sh [ruta-al-binario]
#   HYPERMOUSE_MEASURE_GUI=1 ./scripts/measure.sh
#
# La medición de RSS abre la interfaz durante unos segundos y la cierra.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
bin="${1:-$root/target/release/hypermouse}"

if [[ ! -x "$bin" ]]; then
    echo "No se encontró el binario: $bin" >&2
    echo "Compílalo antes con: cargo build --release" >&2
    exit 1
fi

bytes="$(stat -c%s "$bin")"
human="$(du -h "$bin" | cut -f1)"

echo "Binario: $bin"
echo "Tamaño:  $bytes bytes ($human)"
echo

if command -v size >/dev/null 2>&1; then
    echo "Secciones ELF:"
    size "$bin"
    echo
fi

if command -v ldd >/dev/null 2>&1; then
    count="$(ldd "$bin" 2>/dev/null | wc -l)"
    echo "Bibliotecas dinámicas enlazadas: $count"
    echo
fi

if [[ "${HYPERMOUSE_MEASURE_GUI:-0}" != "1" ]]; then
    echo "Para medir el RSS con la interfaz abierta:"
    echo "  HYPERMOUSE_MEASURE_GUI=1 $0 $bin"
    exit 0
fi

if [[ -z "${DISPLAY:-}" && -z "${WAYLAND_DISPLAY:-}" ]]; then
    echo "No hay DISPLAY ni WAYLAND_DISPLAY: no se puede abrir la interfaz." >&2
    exit 1
fi

echo "Abriendo la interfaz para medir memoria…"
"$bin" >/dev/null 2>&1 &
pid=$!
trap 'kill "$pid" 2>/dev/null || true' EXIT

sleep 3

if [[ ! -r "/proc/$pid/status" ]]; then
    echo "La aplicación terminó antes de poder medirla." >&2
    exit 1
fi

echo "Memoria del proceso $pid:"
awk '/^(VmPeak|VmSize|VmRSS|VmHWM|RssAnon|RssFile):/ { printf "  %-8s %s\n", $1, $2" "$3 }' \
    "/proc/$pid/status"

echo
echo "Nota: VmRSS incluye búferes del driver gráfico y no es una cifra"
echo "comparable entre backends. Mide siempre de la misma forma."
