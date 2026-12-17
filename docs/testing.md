---
title: "Testing a Tertium page"
nav_order: 150
---

# Testing a Tertium page

For page-specific Rust tests, consider keeping the tests next to the screen and controller. This layout makes the tests easy to find when you change a page. It is a suggestion, not a Tertium naming rule.

```text
app/
├── index.t.json
├── index.t.rs
└── index.test.rs
```

## Test the counter

Start with the [Hello World Example](https://github.com/Pettibyte/tertium/blob/main/README.md#hello-world-example). Add this declaration at the end of `app/index.t.rs`, outside the controller's `impl` block:

```rust
#[cfg(test)]
#[path = "index.test.rs"]
mod tests;
```

`#[path]` tells Rust which file contains the `tests` module. Neither Cargo nor `ttm` automatically discovers adjacent `.test.rs` files. The module is a child of the page, so it can access private items through `super`.

Create `app/index.test.rs`:

```rust
//! Check the counter model without starting a renderer.
use super::Model;

#[test]
fn two_presses_count_from_zero_to_two() {
    // Use the same model operation as the button action.
    let mut model = Model::default();
    assert_eq!(model.count, 0);
    model.add_one();
    assert_eq!(model.count, 1);
    model.add_one();
    assert_eq!(model.count, 2);
}
```

From the app directory, run:

```sh
ttm check
cargo test --lib
```

`ttm check` generates the page modules that `src/lib.rs` includes. Run it on a fresh checkout and after adding, moving, or removing pages. For changes to an existing Rust test, rerun `cargo test --lib`.

`#[cfg(test)]` excludes the test module from normal debug and release builds. `cargo test --release` still includes the tests because it builds a test executable with release optimizations.

## Choose what to test

- **Page logic:** Use an adjacent test module for model changes, validation, and other private page behavior. The counter test checks the arithmetic, not the button binding.
- **Public application behavior:** Use Cargo's `tests/` directory for integration tests that call the app's public API. Cargo compiles each top-level test file as a separate crate. It cannot access the page's private `Model`.
- **Rendered behavior:** Run the app in a browser or simulator to check that a button press reaches the correct action and updates the visible label.

For a larger example, see the Weather sample's [Home controller](https://github.com/Pettibyte/tertium/blob/main/samples/weather/app/index.t.rs) and [Home tests](https://github.com/Pettibyte/tertium/blob/main/samples/weather/app/index.tests.rs). The sample uses `.tests.rs` instead of `.test.rs`. Both names work because the `#[path]` declaration specifies the file.
