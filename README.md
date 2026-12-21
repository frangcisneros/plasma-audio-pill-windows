# plasma-audio-pill-windows (FluentFlyout Native)

Reescritura nativa de [FluentFlyout](https://github.com/unchihugo/FluentFlyout) (GPL-3.0-or-later) en **Rust + Win32 + Direct2D/DirectWrite/WIC + GSMTC + WASAPI**, sin .NET, sin WPF y sin Electron. Misma estética Fluent 2, mismos flyouts y ajustes, con una fracción de los recursos.

> **Versión hermana para Linux / KDE Plasma 6 (Wayland):** [plasma-audio-pill](https://github.com/frangcisneros/plasma-audio-pill)

- Binario: **1 exe de ~1.44 MB** (el publish de .NET original ocupaba **48 MB**).
- Memoria privada: **~8.1–9.6 MB** en reproducción (original: **141.8 MB**, ~15–17× menos).
- Working set: **~32.6–34.6 MB** (original: **234 MB**, ~7× menos).
- CPU: **~0.35 % promedio** reproduciendo con FFT real a ~60 FPS; **~0 %** en reposo.
- Hilos: **20** (original 30). Handles: **339** (original 1105).

Ver metodología y mediciones completas en [BENCHMARKS.md](BENCHMARKS.md).

## Funcionalidades

| Área | Estado |
| --- | --- |
| Flyout de multimedia | Portada, título, artista, play/pausa, anterior/siguiente, repetir (off/todo/una), aleatorio, barra de progreso arrastrable, badge y nombre del reproductor, color dominante de portada, estilos de fondo (glow/desenfoque), acrílico, diseño compacto, centrar texto, duración, siempre visible con botón cerrar, posiciones (6), monitor, animaciones y aceleración. |
| Flyout de volumen y mezclador | Volumen maestro, silenciar, rueda del mouse, atajo `Ctrl+Alt+V`, expansión a mezclador por aplicación con volumen, mute y resaltado de apps activas (WASAPI). |
| Teclas de bloqueo | Bloq Mayús, Bloq Num, Bloq Despl e Insert; duración, negrita, indicador animado, acrílico, posición, monitor preferido. |
| Flyout Siguiente | Aparece al cambiar de pista mientras el flyout principal está oculto; duración configurable y acrílico. |
| Widget de barra de tareas | Portada, título/artista, controles opcionales, posiciones izquierda/centro/derecha, autohide, ancho fijo, ocultar sin multimedia, overlay de pausa, modos de progreso (línea inferior/anillo), rueda para volumen y desenfoque de fondo. |
| Visualizador | Barras reactivas al nivel real del endpoint de salida (WASAPI `IAudioMeterInformation`), cantidad, posición, líneas base, simetría y sensibilidad. |
| Ajustes | 9 secciones (Inicio, Multimedia, Volumen, Widget, Visualizador, Siguiente, Teclas, Sistema, Acerca de), búsqueda con resultados, scroll, toggles, opciones, enteros +/-; 28 idiomas (diccionarios XAML originales embebidos), tema sistema/claro/oscuro, opacidad acrílica, inicio automático, bandeja, importación automática de `settings.xml` existente. |
| Bandeja | Icono, menú contextual (Ajustes, Repositorio, Logs, Reportar fallo, Salir), clic izquierdo configurable, instancia única. |

### Novedades añadidas en esta versión
- **Visualizador FFT real (WASAPI loopback)** en hilo dedicado (`src/visualizer.rs`), 24 bandas logarítmicas a ~60 FPS con ataque rápido / caída suave y grosor de barras configurable (`1–5 px`).
- **Modo transparente sin borde ni fondo** (*Transparent Background*), tinte por color dominante de portada respetando *Use Album Art as Accent Color*, portada `32×32` `HighQualityCubic` y badge opcional del reproductor.
- **Volume Mixer con íconos reales** (resolución `IAudioSessionControl::GetIconPath` + `SHGetFileInfoW`, descartando el ícono genérico de ventana vacía) y nombre de la app al pasar el mouse.
- **Spotlight nativo integrado** (`src/spotlight.rs`, Direct2D/DirectWrite) que abre al tocar `Win` sola (preservando `Win+E`, `Win+R`, `Win+D`, etc.), búsqueda fuzzy de apps del Menú Inicio y calculadora inline.
- **Num Lock siempre activo** (registro `InitialKeyboardIndicators = 2`, activación al inicio y bloqueo físico de la tecla).

### No portado (límites conocidos)

- El widget de barra de tareas es una ventana superpuesta topmost alineada sobre la barra (con `DWMWA_COLOR_NONE` y marco glass extendido), no un hijo inyectado dentro de `Shell_TrayWnd`.
- No incluye: ventana de onboarding, ventana de changelog, comprobación de actualizaciones en GitHub, compra Premium de Microsoft Store, ni telemetría (esta versión no hace ninguna petición de red).
- El editor de listas de filtrado de apps no tiene UI; el modo y la lista se leen/escriben en `settings-native.json` (los toggles de filtrado sí están en Ajustes).
- El texto largo del widget no hace marquesina animada; se recorta con elipsis.

## Capturas

| Ajustes (claro) | Ajustes (oscuro) |
| --- | --- |
| ![Ajustes](docs/screenshots/settings_home.png) | ![Ajustes oscuro](docs/screenshots/settings_dark.png) |

| Flyout multimedia + volumen | Mezclador |
| --- | --- |
| ![Media y volumen](docs/screenshots/media_volume.png) | ![Mezclador](docs/screenshots/volume_mixer.png) |

| Seekbar | Next Up |
| --- | --- |
| ![Seekbar](docs/screenshots/media_seekbar.png) | ![Next Up](docs/screenshots/nextup.png) |

| Teclas de bloqueo | Widget + visualizador |
| --- | --- |
| ![Lock keys](docs/screenshots/lock_keys.png) | ![Widget](docs/screenshots/taskbar.png) |

## Compilar y ejecutar

Requisitos: Rust estable con toolchain GNU o MSVC para Windows x64. En esta máquina se compiló con `rustc 1.100.1` (`x86_64-pc-windows-gnu`).

```powershell
cd FluentFlyoutNative
cargo test --release
cargo build --release
.\target\release\FluentFlyoutNative.exe
```

Instalar en `%LOCALAPPDATA%\Programs\FluentFlyoutNative`, registrar inicio automático y retirar el inicio automático antiguo (lo guarda en `legacy-run-value.txt`):

```powershell
.\scripts\install.ps1
```

Desinstalar:

```powershell
.\scripts\uninstall.ps1            # conserva ajustes
.\scripts\uninstall.ps1 -RemoveSettings
```

Medir el proceso:

```powershell
.\scripts\bench.ps1 -ProcessName FluentFlyoutNative -Seconds 6
```

## Uso

- `Ctrl+Alt+V`: muestra el flyout de multimedia (y el de volumen si está activo).
- Teclas multimedia/volumen: muestran los flyouts (la tecla sigue funcionando normalmente).
- `Bloq Mayús`, `Bloq Num`, `Bloq Despl`, `Insert`: flyout de teclas de bloqueo.
- Clic en el icono de bandeja: Ajustes (por defecto) o flyout de multimedia.
- Clic en el widget de la barra: abre/cierra el flyout de multimedia; botones de control si están activados; rueda: volumen.
- Segundo lanzamiento del .exe: abre Ajustes aunque el icono de bandeja esté oculto.

Los ajustes se guardan en `%APPDATA%\FluentFlyout\settings-native.json`. En el primer arranque, si no existe, se importan los valores de `%APPDATA%\FluentFlyout\settings.xml` de la instalación original.

## Estructura

- `src/main.rs`: entrada.
- `src/app.rs`: bucle Win32, hook de teclado, timers, estado y eventos.
- `src/paint.rs`: layout y dibujo de flyouts, widget y visualizador.
- `src/settings_ui.rs`: modelo de ajustes y UI de Ajustes.
- `src/gfx.rs`: Direct2D/DirectWrite/WIC, pinceles y texto.
- `src/icons.rs`: iconos vectoriales.
- `src/media.rs`: hilo GSMTC (metadatos, portada, controles, timeline).
- `src/audio.rs`: WASAPI (volumen maestro, mezclador, nivel de salida).
- `src/win.rs`: utilidades Win32, bandeja, monitores, acrílico DWM, registro.
- `src/i18n.rs` + `locales/`: 28 diccionarios de idioma originales.
- `build.rs`: incrusta los diccionarios en el binario.

## Licencia y créditos

GPL-3.0-or-later. Diseño original, iconografía e idiomas: contribuidores de FluentFlyouts (Hugo Li y colaboradores). Esta reescritura nativa conserva la licencia y no está afiliada a Microsoft ni al proyecto original.
