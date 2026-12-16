# gtk-css-adwaita-colors: Gotchas

> Transcript bubbles had no background in the GTK4 panel (crates/ui/src/style.css).

- Use @theme_selected_bg_color, @error_color, @warning_color, @success_color and currentColor with alpha.
