# gtk-css-adwaita-colors: Notes

> Transcript bubbles had no background in the GTK4 panel (crates/ui/src/style.css).

- Root cause: the CSS used libadwaita colour names (@accent_bg_color…), which plain GTK4 without libadwaita does not define, so those rules were dropped.
