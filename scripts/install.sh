#!/bin/sh
# Instalador de HyperMouse para Linux.
#
# Uso normal (instala en ~/.local, sin sudo):
#   curl -fsSL https://github.com/linux-optimizations/hypermouse/releases/latest/download/install.sh | sh
#
# Instalación en /usr/local (pide sudo):
#   curl -fsSL .../install.sh | sh -s -- --system
#
# Desde un clon del repositorio:
#   ./scripts/install.sh --tarball=dist/hypermouse-x86_64-unknown-linux-gnu.tar.gz
#
# Opciones: --system, --prefix=RUTA, --repo=USUARIO/REPO, --version=vX.Y.Z,
# --base-url=URL, --tarball=RUTA, --uninstall, --help.
#
# Variables equivalentes:
#   HYPERMOUSE_REPO=usuario/repositorio   Repositorio de GitHub (por defecto linux-optimizations/hypermouse)
#   HYPERMOUSE_VERSION=v0.1.0             Versión concreta; por defecto, la última release
#   HYPERMOUSE_BASE_URL=https://...       Servidor propio con hypermouse-<target>.tar.gz
#   HYPERMOUSE_TARBALL=/ruta/al.tar.gz    Paquete local (útil sin conexión)
#   HYPERMOUSE_PREFIX=$HOME/.local        Prefijo de instalación
#
# El paquete debe llamarse hypermouse-<target>.tar.gz y contener el binario,
# hypermouse.desktop, README.md y LICENSE. scripts/package.sh lo genera.
set -eu

REPO="${HYPERMOUSE_REPO:-linux-optimizations/hypermouse}"
VERSION="${HYPERMOUSE_VERSION:-latest}"
PREFIX="${HYPERMOUSE_PREFIX:-$HOME/.local}"
BASE_URL="${HYPERMOUSE_BASE_URL:-}"
TARBALL="${HYPERMOUSE_TARBALL:-}"
UNINSTALL=0

usage() {
    cat <<EOF
Instalador de HyperMouse

  --system            Instala en /usr/local (requiere sudo)
  --prefix=RUTA       Instala bajo RUTA (por defecto: \$HOME/.local)
  --repo=USUARIO/REPO Repositorio de GitHub del que descargar la release
  --version=vX.Y.Z    Versión concreta (por defecto: la última release)
  --base-url=URL      Servidor propio con hypermouse-<target>.tar.gz
  --tarball=RUTA      Paquete local (útil sin conexión)
  --uninstall         Desinstala el binario y el lanzador
  -h, --help          Muestra esta ayuda

Variables equivalentes: HYPERMOUSE_REPO, HYPERMOUSE_VERSION,
HYPERMOUSE_BASE_URL, HYPERMOUSE_TARBALL, HYPERMOUSE_PREFIX.
EOF
}

fail() {
    echo "hypermouse-install: $*" >&2
    exit 1
}

for arg in "$@"; do
    case "$arg" in
        --system) PREFIX="/usr/local" ;;
        --prefix=*) PREFIX="${arg#*=}" ;;
        --repo=*) REPO="${arg#*=}" ;;
        --version=*) VERSION="${arg#*=}" ;;
        --base-url=*) BASE_URL="${arg#*=}" ;;
        --tarball=*) TARBALL="${arg#*=}" ;;
        --uninstall) UNINSTALL=1 ;;
        -h|--help) usage; exit 0 ;;
        *) fail "opción desconocida: $arg (usa --help)" ;;
    esac
done

PREFIX="${PREFIX%/}"
[ -n "$PREFIX" ] || fail "el prefijo de instalación está vacío"
BIN_PATH="$PREFIX/bin/hypermouse"
DESKTOP_PATH="$PREFIX/share/applications/hypermouse.desktop"

SUDO=""
if [ "$(id -u)" -ne 0 ]; then
    case "$PREFIX" in
        /usr/*|/opt/*)
            command -v sudo >/dev/null 2>&1 || fail "se necesita sudo para instalar en $PREFIX"
            SUDO="sudo"
            ;;
    esac
fi

if [ "$UNINSTALL" = 1 ]; then
    $SUDO rm -f "$BIN_PATH" "$DESKTOP_PATH"
    echo "HyperMouse desinstalado de $PREFIX"
    echo "La configuración de ~/.config/hypermouse no se ha tocado."
    exit 0
fi

[ "$(uname -s)" = "Linux" ] || fail "HyperMouse solo está disponible para Linux"
case "$(uname -m)" in
    x86_64|amd64) TARGET="x86_64-unknown-linux-gnu" ;;
    aarch64|arm64) TARGET="aarch64-unknown-linux-gnu" ;;
    *) fail "arquitectura no soportada: $(uname -m)" ;;
esac

ASSET="hypermouse-${TARGET}.tar.gz"
TMPDIR_BASE="${TMPDIR:-/tmp}"
TMP="$(mktemp -d "$TMPDIR_BASE/hypermouse-install.XXXXXX")"
cleanup() { rm -rf "$TMP"; }
trap cleanup EXIT HUP INT TERM

fetch() {
    url="$1"
    dest="$2"
    if command -v curl >/dev/null 2>&1; then
        curl -fL --retry 3 --connect-timeout 15 -o "$dest" "$url"
    elif command -v wget >/dev/null 2>&1; then
        wget -q -O "$dest" "$url"
    else
        fail "instala curl o wget para descargar HyperMouse"
    fi
}

SUM_FILE=""
if [ -n "$TARBALL" ]; then
    [ -f "$TARBALL" ] || fail "no existe el paquete local: $TARBALL"
    cp "$TARBALL" "$TMP/$ASSET"
    if [ -f "$TARBALL.sha256" ]; then
        SUM_FILE="$TARBALL.sha256"
    fi
else
    if [ -n "$BASE_URL" ]; then
        URL="${BASE_URL%/}/$ASSET"
    elif [ "$VERSION" = "latest" ]; then
        URL="https://github.com/$REPO/releases/latest/download/$ASSET"
    else
        case "$VERSION" in
            v*) TAG="$VERSION" ;;
            *) TAG="v$VERSION" ;;
        esac
        URL="https://github.com/$REPO/releases/download/$TAG/$ASSET"
    fi

    echo "Descargando $URL"
    fetch "$URL" "$TMP/$ASSET"
    if fetch "$URL.sha256" "$TMP/$ASSET.sha256" 2>/dev/null; then
        SUM_FILE="$TMP/$ASSET.sha256"
    else
        echo "aviso: no se encontró $ASSET.sha256; se omite la verificación" >&2
    fi
fi

if [ -n "$SUM_FILE" ]; then
    expected="$(awk '{print $1; exit}' "$SUM_FILE")"
    if command -v sha256sum >/dev/null 2>&1; then
        actual="$(sha256sum "$TMP/$ASSET" | awk '{print $1}')"
    elif command -v shasum >/dev/null 2>&1; then
        actual="$(shasum -a 256 "$TMP/$ASSET" | awk '{print $1}')"
    else
        actual=""
        echo "aviso: no hay sha256sum ni shasum; se omite la verificación" >&2
    fi
    if [ -n "$actual" ] && [ "$expected" != "$actual" ]; then
        fail "la suma SHA-256 no coincide; descarga abortada"
    fi
fi

mkdir "$TMP/out"
tar -xzf "$TMP/$ASSET" -C "$TMP/out"

TOP="$(find "$TMP/out" -mindepth 1 -maxdepth 1 -type d -name 'hypermouse-*' | head -n 1)"
[ -n "$TOP" ] || TOP="$TMP/out"
BIN="$TOP/hypermouse"
[ -x "$BIN" ] || BIN="$(find "$TOP" -type f -name hypermouse -perm -111 | head -n 1)"
[ -n "$BIN" ] && [ -x "$BIN" ] || fail "el paquete no contiene el binario hypermouse"

$SUDO install -d "$PREFIX/bin" "$PREFIX/share/applications"
$SUDO install -m 755 "$BIN" "$BIN_PATH"
if [ -f "$TOP/hypermouse.desktop" ]; then
    $SUDO install -m 644 "$TOP/hypermouse.desktop" "$DESKTOP_PATH"
fi

echo "HyperMouse instalado en $BIN_PATH"
if [ -x "$BIN_PATH" ]; then
    "$BIN_PATH" --version || true
fi

case ":$PATH:" in
    *":$PREFIX/bin:"*) ;;
    *) echo "Añade $PREFIX/bin a tu PATH para ejecutar 'hypermouse' sin ruta completa." ;;
esac

if ! command -v ratbagctl >/dev/null 2>&1; then
    echo "Para el polling rate instala libratbag y activa ratbagd (consulta el README)."
fi
