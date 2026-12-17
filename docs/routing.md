# Routing

A screen’s file path is its route. Put the screen in a `.t.json` file and its Rust controller beside it in a `.t.rs` file. Tertium uses the same route on Web, Android, and iOS. You do not register the screen in three platform projects.

> This guide describes the proposed Tertium v1 convention. The router and build tooling are not implemented yet.

## Lay out your app

```text
my-app/
├── Cargo.toml
├── src/
│   └── lib.rs
└── app/
    ├── sign-in.t.json
    ├── sign-in.t.rs
    └── (app)/
        ├── index.t.json
        ├── index.t.rs
        └── accounts/
            ├── index.t.json
            ├── index.t.rs
            ├── [accountId].t.json
            └── [accountId].t.rs
```

| Screen file | URL | Meaning |
| --- | --- | --- |
| `app/(app)/index.t.json` | `/` | `index` matches the directory itself. |
| `app/(app)/accounts/index.t.json` | `/accounts` | Ordinary directories add URL segments. |
| `app/(app)/accounts/[accountId].t.json` | `/accounts/acct-42` | `[accountId]` captures one required path segment. |
| `app/sign-in.t.json` | `/sign-in` | An ordinary screen name adds a URL segment. |

The outer `app/` is the route root. Tertium leaves it and all parenthesized group names out of the URL. An extra ordinary `app/` directory inside `(app)` would add `/app` to the URL.

Groups organize files without changing public links. A group name does not add a drawer entry or protect a route. Declare drawer destinations separately. Declare access on each page controller. Tertium rejects two files that define the same route pattern, even if they are in different groups. A literal route such as `/accounts/new` takes precedence over `/accounts/[accountId]`.

## Add an account detail screen

1. Add `app/(app)/accounts/[accountId].t.json` to define the screen.
2. Add `[accountId].t.rs` beside it to load the account and handle screen actions.
3. From the account list, navigate to the generated account detail route with the selected account ID.

The JSON defines the controls and bindings. In Rust, `load` receives the route parameters and supplies the data for the screen. Named methods such as `submit` handle A2UI actions.

Every screen needs a `.t.rs` file with a page attribute. The build rejects a page without an explicit access policy. A static public page needs no methods:

```rust
use tertium::PageAccess;

pub(crate) struct Home;

#[tertium::page(access = PageAccess::Public)]
impl Home {}
```

Pass the account ID, not the whole account record. Tertium generates a typed Rust destination with a required `account_id` field from `[accountId]`. The router matches and decodes incoming URLs. The controller still decides whether the ID is valid for the app and whether the record exists.

## Open the same route from a link

If you publish the app at `my-app.example.com`, `https://my-app.example.com/accounts/acct-42` can open that account on Web or in the installed app. Mobile links require Android App Links or iOS Universal Links setup. The browser is the fallback.

A controller marked `#[tertium::page(access = PageAccess::Authenticated)]` requires sign-in. Tertium holds the destination for a signed-out user. After app-owned sign-in, Tertium checks the destination policy again. See [Sign in and protect a page](auth.md). The backend still enforces access to the account and its actions.

## How the Rust pairing works

The `t` stands for Tertium. A `.t.json` file contains A2UI JSON. A `.t.rs` file contains ordinary Rust. Your app has one Cargo package with a library root at `src/lib.rs`. A controller is a module in that library, not a separate crate. Rust’s [`#[path]` attribute](https://doc.rust-lang.org/reference/items/modules.html#the-path-attribute) lets a module load a file whose name does not match its module identifier.

Tertium generates the module declarations. For example, the equivalent declaration in `src/lib.rs` is:

```rust
#[path = "../app/(app)/accounts/[accountId].t.rs"]
mod account_detail;
```

You do not write this declaration for each screen. The generated module has a normal Rust identifier. The filename can keep its brackets and its `.t.rs` suffix. See [Create your first page](pages.md) for a complete screen example.

## Sources

- [Expo Router notation](https://docs.expo.dev/router/basics/notation/): File-based routes, groups, parameters, and `index`.
- [Jetpack Navigation: Type safety](https://developer.android.com/guide/navigation/design/type-safety?hl=en): Destinations with typed arguments.
- [SwiftUI: Understanding the navigation stack](https://developer.apple.com/documentation/swiftui/understanding-the-navigation-stack): Route values that map to destination views.
- [The Rust Reference: Modules](https://doc.rust-lang.org/reference/items/modules.html#the-path-attribute): Module declarations with explicit source paths.
