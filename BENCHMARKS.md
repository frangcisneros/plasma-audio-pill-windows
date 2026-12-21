# Benchmarks

## Entorno

- Windows 11 build 26100, x64.
- Original: **FluentFlyouts 2.18.1** (`FluentFlyout.exe`, .NET 10 / WPF, publish self-contained de 48.14 MB), proceso `FluentFlyout`.
- Nativo: **FluentFlyoutNative 0.1.0** (`FluentFlyoutNative.exe`, Rust, Direct2D software, WIC, GSMTC, WASAPI), 1.443 MB.
- Misma configuración importada de `%APPDATA%\FluentFlyout\settings.xml`: widget de barra de tareas activo, visualizador activo, flyout de volumen y mezclador activos.

## Resultados medidos

Medición final con el binario instalado en `%LOCALAPPDATA%\Programs\FluentFlyoutNative\FluentFlyoutNative.exe`, Spotify reproduciendo y visualizador del widget activo (`scripts/bench.ps1 -ProcessName FluentFlyoutNative -Seconds 6`):

```text
Process      : FluentFlyoutNative
Id           : 5568
WorkingSetMB : 34.66
PrivateMB    : 7.91
Threads      : 19
Handles      : 340
CpuPctAvg    : 0.087
ExeMB        : 1.443
```

| Métrica | FluentFlyouts (.NET/WPF) | FluentFlyoutNative (Rust) | Mejora |
| --- | ---: | ---: | ---: |
| Memoria privada (commit) | 141.8 MB | **7.91 MB** | **17.9x menos** |
| Working set | 234 MB | **34.66 MB** | **6.75x menos** |
| Hilos | 30 | **19** | 37 % menos |
| Handles | 1105 | **340** | 69 % menos |
| CPU promedio | 0.04 % (en reposo) | **0.087 %** (reproduciendo + visualizador a 15 fps) | mismo orden |
| Tamaño de distribución | 48.14 MB | **1.443 MB** | **33.4x menos** |

Notas:

- La memoria privada es la métrica justa de consumo propio. El working set incluye páginas de DLLs de sistema compartidas (`windows.storage.dll`, `d2d1.dll`, `D3D10Warp.dll`, etc.) que Windows cuenta en cada proceso que las mapea.
- El original se midió en reposo con la app recién lanzada: `WorkingSetMB 234`, `PrivateMB 141.8`, `Threads 30`, `Handles 1105`, `CpuPctLast5s 0.04`. Su publish ocupaba 48.14 MB.
- Tras abrir Ajustes, flyouts y el mezclador y cerrarlos, el nativo retuvo ~11.7-13.3 MB privados por memoria retenida del heap (el allocator de Windows no devuelve todo de inmediato); sigue siendo ~11-12x menos que el original.
- Sin reproducción el timer del widget baja a 500 ms y el CPU cae a ~0 %.
- **"10 000 000 veces más óptimo" no es físicamente posible**: 141.8 MB / 10 000 000 = 14 bytes, menos de lo que ocupa un proceso vacío de Windows. La reducción real conseguida es de ~18x en memoria privada, ~6.8x en working set, ~33x en tamaño y ~3.2x menos handles, quedando cerca del piso de un proceso Win32 que integra GSMTC, WASAPI, Direct2D y bandeja.

## De dónde salió la reducción

1. **Sin runtime .NET/WPF**: se eliminan CLR, WPF, XAML, MVVM y las DLLs administradas (~48 MB de publish).
2. **Rendering nativo por software**: `D2D1_RENDER_TARGET_TYPE_SOFTWARE` evita cargar el driver NVIDIA (`nvwgf2umx.dll`, `nvgpucomp64.dll`); solo eso bajó la memoria privada de ~55 MB a ~8 MB.
3. **Superficies bajo demanda**: cada ventana crea su render target solo al mostrarse y lo libera al ocultarse. Mantener las 6 superficies vivas costaba ~25.8 MB privados; liberarlas dejó ~8-13 MB.
4. **Cero polling en reposo**: no hay timers periódicos para multimedia; GSMTC notifica por eventos en un hilo propio. El único timer es el del widget (500 ms) y pasa a 66 ms solo con visualizador + reproducción.
5. **Pinceles y formatos de texto inmutables cacheados**: el visualizador bajó de 0.60 % a ~0.07-0.09 % de CPU promedio al eliminar la creación de pinceles por primitiva en cada frame.

## Verificación

```text
$ cargo test --release
running 4 tests
test i18n::tests::dictionary_parses_and_unescapes ... ok
test settings::tests::defaults_roundtrip_through_json ... ok
test settings::tests::legacy_xml_is_imported ... ok
test i18n::tests::english_and_spanish_are_embedded ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

Capturas de cada flyout y de Ajustes en `docs/screenshots/`. Pruebas manuales realizadas con Spotify reproduciendo: flyout multimedia con seekbar (clic en 80 % movió la pista de 1:25 a 3:05), volumen y mezclador expandido, Next Up al cambiar de pista desde el widget, teclas de bloqueo, widget con controles y visualizador, búsqueda de ajustes, tema oscuro y cambio de idioma a español. En el binario instalado se comprobó que `Ctrl+Alt+V` muestra los flyouts de multimedia (328x112) y volumen (240x50) junto al widget (181x40).
