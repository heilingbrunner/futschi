# Futschi

A photo browser in Rust for the Fujifilm X100V; see `README.md`. Each module says in its first lines what it is for.

## Before you finish

These have to pass, as in `.github/workflows/checks.yml`:

```sh
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
```

## Rules

- Never change or delete anything on the camera.
- Every text that the user sees is in English and German, side by side: `Text::new` and `Lang::pick` in `src/lang.rs`.
- When what the user sees changes, update `help.en.md`, `help.de.md` and `README.md` too. A test checks that all three
  list the same cameras, and that both help files have the same number of sections.
- The three `rune` lines in `Cargo.toml` always share the same revision.

## Tests

- `src/ui_tests.rs` tests the whole app without a window or a camera, with `FakeCamera`. New behaviour in the window is
  tested there.
- The `real_camera` tests are ignored because they need a camera. If a change touches `src/camera/gp.rs` or
  `src/camera/gphoto.rs`, say in the pull request what still has to be tried with a real one.

## Commits

A plain subject in the imperative, such as "Add a setting for the font size", without prefixes such as `feat:`. Then, if
it isn't obvious, why.
