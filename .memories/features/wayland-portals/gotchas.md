# wayland-portals: Gotchas

> XDG portal plumbing: crates/desktop/src/portal/*, ashpd 0.14.

- zvariant OwnedValue/Value are deprecated aliases. Use ashpd::zbus::OwnedVariant/Variant.
- ashpd 0.14 needs rust-version 1.90 or newer. An older toolchain silently resolves 0.12.
- Portals cannot be exercised in a container. Only doctor on a real session proves them.
