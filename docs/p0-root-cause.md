# P0 — Cierre al cambiar de tema

## Reproducción

1. `micforge.exe` con `config.toml` en `theme = 0`.
2. Abrir el selector **Tema**, elegir **Cyberpunk** y después **Gamer**.
3. El proceso termina y deja `micforge-crash.log`:

```text
panicked at ...\out\app.rs:3772:238:
called `Option::unwrap()` on a `None` value
```

El código generado por Slint en esa línea es:

```rust
set_focus_item(
    &ItemRc::new(VRcMapped::origin(
        &_self.parent.upgrade().unwrap()   // popup
            .as_pin_ref().parent.upgrade().unwrap() // deck destruido
            ...
    )),
    ...
)
```

## Causa raíz

**(a) Confirmada.** Los selectores de tema, variante y acento vivían dentro del
deck condicional (`StudioDeck`, `CyberDeck`, `AeroDeck`). Al elegir un tema, el
callback cambiaba `theme-index`; Slint destruía el deck que contenía al propio
selector y al `PopupWindow` abierto. El código de foco del popup seguía
ejecutándose y hacía `Weak::upgrade().unwrap()` sobre un padre ya liberado.

## Correcciones

- Los selectores viven en una cabecera común de `app.slint`, fuera de los
  `if root.theme-index == …`, y se enlazan a `current-index: root.theme-index`.
- `theme-changed`, `variant-changed` y `accent-changed` solo encolan un
  `PendingTheme`. `apply_pending` aplica el cambio con
  `Timer::single_shot(Duration::ZERO, …)` (y en el siguiente frame del timer de
  33 ms). Nunca se destruye un deck dentro del callback que lo originó.
- Se eliminó `Theme.reveal-control` y la cadena
  `focus_top/height/revision → changed → ScrollView.viewport-y`, que podía
  mover el viewport desde un evento de foco.
- Los callbacks usan `try_borrow_mut`; si el estado está ocupado, se
  reprograman con `Timer::single_shot`. `on_close_requested` ya no mantiene
  `borrow_mut` mientras llama a `save`.
- `@radial-gradient` de `slider.slint` (no soportado por el renderer software)
  se sustituyó por `@linear-gradient`. No quedan `@conic-gradient` ni
  `drop-shadow`.
- Se eliminaron `Button`, `CheckBox`, `LineEdit` y `Palette.color-scheme` de
  `std-widgets`; ahora hay `StudioButton`, `StudioCheck`, `StudioInput` y
  `StudioPill` con estados normal/hover/pressed/focus/disabled por tema.
  `ScrollView` se conserva porque no es un botón, checkbox ni campo de texto.

## Evidencia previa a la corrección

El log completo está en `docs/p0-theme-crash-before-fix.log`; fue capturado con
el binario release anterior a estos cambios.

## Verificación en el ejecutable real

`tools/smoke-theme.ps1 -Exe <ruta>\micforge.exe` abre la app, selecciona el tema
con teclado (abrir popup, flecha, Enter) tres veces seguidas —0→1→2→0— y
comprueba tras cada cambio que el proceso sigue vivo y que no aparece
`micforge-crash.log`. Ejecutado sobre
`target\x86_64-pc-windows-gnu\release\micforge.exe`: **P0 OK**, sin cierres ni
registro de panic. Al terminar no quedó ningún proceso `micforge` abierto.

## Regresión

`src/ui/mod.rs` incluye:

- `every_callback_survives_reentrant_slint_setters`: recorre tema 0/1/2,
  variante, acento, ganancia, gate, bandas, dinámica, presets, mute,
  bandeja/atajo/autostart/close-to-tray y configuración. Antes de la corrección
  falla en la primera aserción porque el tema se aplicaba de forma síncrona
  dentro del callback y destruía el deck.
- `fifty_theme_changes_are_coalesced_and_do_not_destroy_the_selector`: 50
  cambios seguidos; el tema se aplica una sola vez, con el último valor, y la
  UI sigue viva.
- `tests/fonts.rs`: el espacio de Forge Aura mide ≥ 0,22 em y los nombres
  internos/pesos de las fuentes siguen intactos.
- `frequency_labels_are_identical_in_every_theme`: los cinco rótulos se generan
  con `frequency_label` y son idénticos en los tres temas.
- `renders_compact_hud_at_target_sizes`: dibuja los tres temas a 960×690 y
  1366×768; las capturas están en `docs/screens/`.

## Verificación del objetivo GNU

El entorno solo tiene instalado `x86_64-pc-windows-gnu`; `cargo check
--target x86_64-pc-windows-msvc` falla porque el `std` de MSVC no está
instalado (`rustup target add x86_64-pc-windows-msvc`). La compilación y las
pruebas se han validado con el objetivo GNU.
