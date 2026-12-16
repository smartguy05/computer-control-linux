# ui-panel: Gotchas

> GTK4 panel: crates/ui/src/panel/*, style.css, messages.rs.

- CssProvider::load_from_string needs a newer GTK. Use load_from_data (feature v4_10).
- Use plain GTK named colours, not libadwaita ones (see bugs/gtk-css-adwaita-colors).
- Focus-stealing prevention can stop the panel from raising on toggle.
