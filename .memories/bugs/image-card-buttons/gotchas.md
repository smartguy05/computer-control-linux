# image-card-buttons: Gotchas

> Picture card and pill caption: extension/cclinux-overlay@cclinux.dev/{image_card,pointer,pill}.js.

- Any actor that drags with `global.stage.grab` must use `Drag` from `pointer.js`; a hand-written press/release
  pair breaks every St.Button inside it and can leave the shell's pointer grabbed.
