# ACO Editor (`aco-edit`)

A small UTF-8 text editor for quick edits. GtkSourceView provides syntax highlighting, line numbers, search and
replace, and go to line. The status bar shows syntax, encoding and the current line and visual column.

| Shortcut | Action |
| --- | --- |
| Ctrl+F / Ctrl+H | Find / find and replace |
| Ctrl+L | Go to a line |
| Alt+Z | Toggle line wrapping |
| Ctrl+S / Ctrl+Shift+S | Save / save as |

The editor preserves a UTF-8 byte order mark when present. Saving uses GIO file replacement and checks for
external changes to the opened version. Closing with unsaved changes opens a confirmation dialog.

Native app in Rust with GTK 4 and libadwaita: it follows the ACO theme (profile, light/dark, accent) through
aco-gtk4 without code of its own, starts on demand and keeps nothing in the background. Shared parts (app start and
dialogs) come from [aco-common](https://github.com/Akademie-Olympia/aco-common).


```bash
aco-edit [FILE…]                 # open files, or start empty
cargo build --release          # needs gtk4 and libadwaita (the normal Arch packages)
```

Package: `aco-arch-dotfiles-edit` (`packaging/arch/PKGBUILD`, built from source with cargo following the Arch Rust
package guidelines). [MIT licence](LICENSE).
