# HyperMouse

Gestor ligero de **sensibilidad, aceleración, polling rate y opciones de touchpad** para Linux, escrito en Rust con [egui](https://github.com/emilk/egui). Está pensado para equipos modestos y para usuarios de gaming que quieren ajustar el puntero sin instalar el panel completo de un escritorio.

Interfaz en español, dos pestañas separadas (**Ratón** y **Touchpad**), detección automática del backend y perfiles guardados por dispositivo. En KDE Plasma y GNOME Wayland, donde el compositor no expone estos ajustes, HyperMouse sigue permitiendo cambiar el **polling rate** mediante libratbag.

| Ratón | Touchpad |
| --- | --- |
| ![Pestaña Ratón](docs/captura-raton.png) | ![Pestaña Touchpad](docs/captura-touchpad.png) |

**Modo solo polling** (KDE/GNOME Wayland):

![Modo solo polling](docs/captura-solo-polling.png)

```
Backends:  X11 (xinput/libinput)  ·  Hyprland (hyprctl)
Polling:   libratbag (ratbagctl/ratbagd), opcional e independiente del escritorio
Config:    ~/.config/hypermouse/config.toml
```

## Características

- **Sensibilidad** de `-1,00` (más lento) a `+1,00` (más rápido), con deslizador y entrada numérica.
- **Perfil de aceleración**: adaptativa o plana (recomendada para gaming).
- **Polling rate** de 125 Hz a 8000 Hz cuando el ratón lo soporta mediante libratbag.
- **Touchpad**: desplazamiento natural, desactivar mientras se escribe, toque para hacer clic, toque y arrastre, bloqueo de arrastre y método de desplazamiento (deshabilitado, dos dedos, borde o botón).
- **Ratón y touchpad separados**: cada pestaña muestra solo los dispositivos de su tipo. Los nodos «Mouse» de compatibilidad que duplican un touchpad se ocultan.
- **Polling independiente del escritorio**: en KDE/GNOME Wayland se puede cambiar la frecuencia con libratbag aunque el resto de ajustes queden en manos del compositor.
- **Persistencia** en TOML con escritura atómica. Los ajustes se aplican en caliente y se guardan por nombre de dispositivo.
- **CLI** para listar dispositivos y restaurar perfiles al iniciar sesión (`--apply`).
- **Instalación sencilla** con un paquete `.tar.gz`, un script `install.sh` para `curl | sh` y un lanzador `.desktop`.
- **Sin daemon propio**: solo se ejecutan comandos externos al detectar o aplicar. La interfaz no usa Qt, GTK, WebKit ni wgpu.

## Consumo medido

Medición real del binario `release` en este equipo (Celeron N4020, X11 sobre Xwayland de un KWin virtual, sin compositor adicional):

| Métrica | Valor |
| --- | --- |
| Binario stripped (LTO, `opt-level = "z"`) | **5,3 MB** (5 544 792 bytes) |
| `VmRSS` con la ventana abierta | **~58,7 MB** |
| `RssAnon` (memoria propia del proceso) | **~17,7 MB** |
| Procesos en segundo plano | Ninguno |

El `VmRSS` incluye bibliotecas gráficas compartidas y búferes del driver OpenGL; `RssAnon` es la memoria realmente privada de HyperMouse. Las cifras pueden variar según el driver y el compositor. La aplicación no deja ningún daemon ni servicio en ejecución al cerrarse.

## Sesiones compatibles

| Sesión | Backend | Estado |
| --- | --- | --- |
| Openbox, XFCE, LXQt, i3, bspwm… sobre X11 | `xinput` + libinput | Compatible |
| Hyprland | `hyprctl` | Compatible |
| KDE Plasma Wayland, GNOME Wayland | Solo polling con libratbag | Parcial |
| Wayland con otros compositores | Solo polling con libratbag | Parcial |

En sesiones no compatibles la aplicación sigue abriéndose y lista los dispositivos detectados. Si libratbag reconoce el ratón, el botón **Aplicar** permanece activo y cambia únicamente el **polling rate**; sensibilidad, aceleración y opciones de touchpad se desactivan porque el compositor no las expone por línea de comandos. Si no hay ningún dispositivo compatible con libratbag, **Aplicar** queda desactivado y se muestra un aviso.

## Requisitos

### En ejecución

- **X11**: `xinput`.
  - Arch: `sudo pacman -S xorg-xinput`
  - Debian/Ubuntu: `sudo apt install xinput`
  - Fedora: `sudo dnf install xorg-x11-server-utils`
- **Hyprland**: `hyprctl`, incluido con Hyprland.
- **Polling rate (opcional)**: libratbag y el daemon `ratbagd`.
  - Arch: `sudo pacman -S libratbag` y `sudo systemctl enable --now ratbagd`
  - Debian/Ubuntu: `sudo apt install libratbag-tools ratbagd` (el nombre del paquete del daemon puede variar)
  - Fedora: `sudo dnf install libratbag-ratbagd` y `sudo systemctl enable --now ratbagd`
  - Comprueba con `ratbagctl list` que tu ratón aparece.
- **Permisos**: HyperMouse no necesita `sudo`; `ratbagctl` se comunica con `ratbagd` por D-Bus.

### Para compilar

- Rust **1.95 o superior** (edición 2024).
- Bibliotecas de desarrollo de X11, Wayland, xkbcommon y OpenGL/EGL. Por ejemplo:
  - Arch: `sudo pacman -S base-devel libx11 libxkbcommon wayland mesa`
  - Debian/Ubuntu: `sudo apt install build-essential libx11-dev libxkbcommon-dev libwayland-dev libgl1-mesa-dev libegl1-mesa-dev`

## Instalación rápida (release)

La release incluye un instalador que descarga el binario, verifica su SHA-256 si está disponible e instala el lanzador `.desktop`. No necesita `sudo`:

```bash
curl -fsSL https://github.com/linux-optimizations/hypermouse/releases/latest/download/install.sh | sh
```

El instalador de la release lleva el repositorio incorporado, así que no hay que pasar más datos.

Para instalar en `/usr/local` (pide `sudo`):

```bash
curl -fsSL https://github.com/linux-optimizations/hypermouse/releases/latest/download/install.sh | sh -s -- --system
```

Opciones útiles del instalador:

```bash
# Una versión concreta
curl -fsSL .../install.sh | sh -s -- --version=v0.1.0

# Otro repositorio de GitHub
curl -fsSL .../install.sh | sh -s -- --repo=usuario/hypermouse

# Prefijo personalizado
curl -fsSL .../install.sh | sh -s -- --prefix="$HOME/.local"

# Servidor propio o paquete local sin conexión
curl -fsSL .../install.sh | sh -s -- --base-url=https://mi.servidor/hypermouse
./scripts/install.sh --tarball=dist/hypermouse-x86_64-unknown-linux-gnu.tar.gz

# Desinstalar
./scripts/install.sh --uninstall
```

El instalador detecta `x86_64` y `aarch64`. La release de GitHub publicada actualmente incluye `x86_64`; para ARM puedes ejecutar `./scripts/package.sh` en esa máquina y usar `--tarball`. Si no encuentra `curl`, usa `wget`. La configuración de `~/.config/hypermouse` no se borra al desinstalar.

## Compilar e instalar desde el código

```bash
cd hypermouse
cargo build --release

sudo install -Dm755 target/release/hypermouse /usr/local/bin/hypermouse
sudo install -Dm644 packaging/hypermouse.desktop /usr/share/applications/hypermouse.desktop
```

Para generar el paquete y el instalador que se publican en una release:

```bash
./scripts/package.sh
# dist/hypermouse-<target>.tar.gz
# dist/hypermouse-<target>.tar.gz.sha256
# dist/install.sh
```

`package.sh` sustituye `linux-optimizations/hypermouse` por `GITHUB_REPOSITORY` cuando se ejecuta en GitHub Actions. El flujo `.github/workflows/release.yml` compila, empaqueta y adjunta esos archivos al publicar una etiqueta `v*`.

Para publicar la release en `linux-optimizations/hypermouse`, crea primero el repositorio en GitHub y sube el código:

```bash
git init
git add .
git commit -m "HyperMouse 0.1.0"
git branch -M main
git remote add origin git@github.com:linux-optimizations/hypermouse.git
git push -u origin main
git tag v0.1.0
git push origin v0.1.0
```

La etiqueta `v0.1.0` activa el flujo de release y deja disponibles `install.sh`, el `.tar.gz` y su `.sha256` en la página de releases. El one-liner de `curl` de arriba ya apunta a esa ubicación.

El binario también funciona sin instalar:

```bash
./target/release/hypermouse
```

El lanzador `.desktop` usa el icono estándar `input-mouse` del tema de iconos del sistema; no se necesita ningún asset adicional.

## Uso

```bash
hypermouse              # abre la interfaz
hypermouse --apply      # aplica los perfiles guardados (ideal para autostart)
hypermouse --list       # lista dispositivos y perfiles detectados
hypermouse --version
hypermouse --help
```

En la ventana:

1. Elige **Ratón** o **Touchpad** en las pestañas superiores.
2. Selecciona el dispositivo en el desplegable si hay varios.
3. Ajusta los valores y pulsa **Aplicar** (`Ctrl+Enter`).
4. **Restablecer** devuelve los valores recomendados para ese tipo de dispositivo.
5. **Actualizar** (`Ctrl+R`) vuelve a detectar la sesión y los dispositivos.

Los cambios se aplican inmediatamente a la sesión actual y se guardan en `~/.config/hypermouse/config.toml`.

En KDE/GNOME Wayland la ventana muestra el modo **solo polling**: la sensibilidad y el touchpad aparecen como no editables, pero la frecuencia del ratón se puede cambiar y guardar. El resto del perfil se conserva si ya existía.

## Persistencia al iniciar sesión

Los ajustes de puntero de X11 suelen perderse al desconectar el ratón, reiniciar el servidor X o cerrar sesión. Hyprland también parte de su propia configuración al arrancar. Para restaurar los perfiles:

**Openbox** (`~/.config/openbox/autostart`):

```sh
hypermouse --apply &
```

**XFCE / LXQt**: añade `hypermouse --apply` a las aplicaciones de inicio, o crea `~/.config/autostart/hypermouse.desktop`:

```ini
[Desktop Entry]
Type=Application
Name=HyperMouse (restaurar perfiles)
Exec=hypermouse --apply
Terminal=false
NoDisplay=true
```

**Hyprland** (`~/.config/hypr/hyprland.conf`):

```ini
exec-once = hypermouse --apply
```

Si el ratón tarda en aparecer, añade un pequeño retardo:

```ini
exec-once = sh -c 'sleep 2; hypermouse --apply'
```

En KDE Plasma o GNOME Wayland, `hypermouse --apply` también funciona: detecta la sesión no compatible y restaura únicamente el polling rate de los ratones que libratbag reconoce. Añade el comando a las aplicaciones de inicio del escritorio si quieres conservar la frecuencia entre sesiones.

### Formato de configuración

```toml
version = 1

[settings."Logitech G305"]
sensitivity = -0.35
accel_profile = "Flat"
polling_rate = 1000
natural_scroll = false
disable_while_typing = false
tap_to_click = false
tap_and_drag = false
drag_lock = false
scroll_method = "Disabled"
scroll_button = 2

[settings."ELAN1203:00 04F3:3140 Touchpad"]
sensitivity = 0.0
accel_profile = "Adaptive"
natural_scroll = true
disable_while_typing = true
tap_to_click = true
tap_and_drag = true
drag_lock = false
scroll_method = "TwoFinger"
scroll_button = 2
```

`polling_rate` es opcional: si se omite o se deja en «No cambiar», HyperMouse no toca la frecuencia del ratón. Los campos ausentes usan valores por defecto, así que el archivo puede crecer entre versiones sin romperse. Los touchpads no muestran control de polling, por lo que ese campo no se escribe para ellos.

## Cómo funciona

- **Detección**: lee `/proc/bus/input/devices` para clasificar ratones y touchpads por nombre y capacidades (ABS/REL, propiedades multitáctiles) y para enriquecer los datos con vendor/producto y `eventN`.
- **Sesión no compatible**: detecta Wayland/KDE/GNOME sin backend de puntero, desactiva los ajustes que dependen del compositor y deja activo solo el polling de libratbag.
- **X11**: enumera punteros con `xinput list --short`, lee y escribe propiedades `libinput ...` con `xinput list-props` / `set-prop`. Si el dispositivo no expone libinput, intenta la propiedad clásica `Device Accel Constant Deceleration`.
- **Hyprland**: lee `hyprctl devices -j` y aplica `hyprctl keyword "device[NOMBRE]:opción" valor`.
- **Polling**: `ratbagctl <id> rate get-all|get|set`. El ID de ratbagctl es temporal; el perfil se guarda con el nombre visible del dispositivo y se vuelve a emparejar en cada arranque. No depende del compositor.
- **Configuración**: TOML con `serde`; se escribe primero en un archivo temporal y luego se renombra para no corromper el perfil anterior.

## Límites conocidos

- Solo se aplican las opciones que el dispositivo y el driver exponen. Un ratón no tiene opciones de tapping; un touchpad puede no exponer el botón de desplazamiento.
- El polling depende de libratbag. Si tu ratón no aparece en `ratbagctl list`, HyperMouse mostrará «No disponible» y el resto de ajustes seguirán funcionando.
- No se configuran DPI, RGB, botones reprogramables ni macros: eso queda fuera del objetivo de la aplicación.
- En Wayland, KDE y GNOME no exponen sensibilidad, aceleración ni opciones de touchpad por línea de comandos; HyperMouse solo cambia el polling rate mediante libratbag. Para el resto, usa la configuración del escritorio.
- El instalador por `curl` descarga el paquete de una release de GitHub o de la URL que indiques. Revisa el script antes de ejecutarlo y, si publicas tu propia release, mantén el archivo `.sha256` junto al paquete para que se verifique la descarga.
- Varios dispositivos con el mismo nombre se distinguen con su ID de xinput, pero el perfil se guarda por nombre; si intercambias dos ratones idénticos, compartirán perfil.
- La escala de sensibilidad es la de libinput (`-1..1`). No equivale al valor `-2,00` del panel de LXQt, que usa otra escala.

## Desarrollo

```bash
cargo check
cargo test
cargo build --release
./scripts/package.sh      # paquete .tar.gz + .sha256 + install.sh
./scripts/measure.sh
```

Las pruebas cubren el parseo de `/proc`, la clasificación de dispositivos, el emparejamiento con libratbag, las propiedades de xinput, el JSON de Hyprland, el roundtrip de la configuración y el modo solo polling de sesiones no compatibles. No requieren sesión gráfica.

Para medir el tamaño del binario y su RSS real:

```bash
HYPERMOUSE_MEASURE_GUI=1 ./scripts/measure.sh
```

La segunda opción abre la interfaz durante unos segundos; ciérrala o deja que el script la termine.

## Licencia

MIT. Consulta [LICENSE](LICENSE).
