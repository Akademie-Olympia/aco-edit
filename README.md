# ACO Editor (`aco-edit`)

A small text editor for quick edits: GtkSourceView brings syntax colours for hundreds of languages, line numbers, search and replace and go to line; the colour scheme follows light/dark, and closing with unsaved changes asks first.

Native app in Rust with GTK 4 and libadwaita: it follows the ACO theme (profile, light/dark, accent) through
aco-gtk4 without code of its own, starts on demand and keeps nothing in the background. Shared parts (app start,
dialogs, the GStreamer player) come from [aco-common](https://github.com/Akademie-Olympia/aco-common).


```bash
aco-edit [FILE…]                 # open files, or start empty
cargo build --release          # needs gtk4 and libadwaita (the normal Arch packages)
```

Package: `aco-arch-dotfiles-edit` (`packaging/arch/PKGBUILD`, built from source with cargo following the Arch Rust
package guidelines). [MIT licence](LICENSE).
