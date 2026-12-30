# irishot

El programa de capturas del escritorio para Hyprland, en Rust con egui. El aspecto no se cambia salvo que se pida.
[irishell](https://github.com/bubblegaspi/irishell) solo lo
llama (`irishell capture`): toda la lógica de capturas vive aquí. Cómo se usa y cómo está hecho: `README.md`.

## Antes de cada commit

```sh
cargo fmt --check
cargo clippy --all-targets
cargo test
```

Los mensajes van en inglés, en imperativo y en una línea. Si cambia una orden o algo que se ve, se pone al día el
`README.md` en el mismo commit. Código, comentarios e interfaz, en español; las órdenes, en inglés.

## Reglas

- Se abre, hace lo suyo y se cierra: nada en marcha.
- Las traducciones se dejaron fuera a propósito.
- La imagen solo sale del equipo con Lens, y solo cuando se elige. En las pruebas, con `--dry` e imágenes inventadas, nunca
  capturas de la pantalla de verdad.

## Probar

En un Hyprland aparte (`pruebas/nido.sh /tmp/ns`), con otro `HOME`, un `irishell` de mentira en el `PATH` y una imagen de
fondo a pantalla completa. Antes de mover el ratón (un ratón virtual, como `pruebas/raton` de peekles) o escribir con `wtype`, comprobar
que `$XDG_RUNTIME_DIR` es el del nido.

## Al terminar

Cuando los cambios estén hechos y comprobados, `recursos/instalar.sh`.
