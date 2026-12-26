# Wisdom - Game specification

Wisdom is, in simple terms, the compiler that takes Piecewise game design to a real working static HTML/CSS/JS SPA. The game is built in the Piecewise GUI, but Wisdom is what makes the game become a reality.

## Wisdom YAML schema

TBD

## Testing

To use premade testing scenarios:
1. `scripts/scenario <scenario>` (Run `scripts/scenario --help` to see the available scenarios)
2. `cargo run`
3. Right click `wisdom/dist/index.html` and select `Open with Live Server`

## Things to improve

* Improve `Piece` trait functions. There's a lot of overlap, maybe a derive macro?
* Support CSS classes and general styling.
* Figure out what piece events would be used for, and implement it.
* Add `vars`: Values that are helpers for the current piece but not accessible by children.
* Protect states and vars with mutex locks.
* Improve the efficiency of `Generator` updating (currently just reloads everything always).
* Add state `onMutate` data that runs a callback on every mutation.
* Support default values for unprovided non-required inputs to custom piece types, otherwise `undefined`.
* Support differentiating init vs. mutate values for states and custom type inputs (if subsequent values depend on previous value)
