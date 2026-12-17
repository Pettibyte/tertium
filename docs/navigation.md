---
title: "Navigation"
nav_order: 40
---

# Navigation

Use the drawer for top-level pages and typed navigation for links between pages. The same route can also open from an HTTPS link. See [Routing](routing.md) for how file names define routes.

## Add links to the drawer

Add a `drawer` list to `tertium.json`. Each entry links to an existing page with no required path parameters. The list order is the menu order.

```json
{
  "drawer": [
    { "route": "/", "label": "Home" },
    { "route": "/accounts", "label": "Accounts" }
  ]
}
```

Create the `/accounts` page before you add its entry. Tertium checks that each entry matches a page. A detail page such as `/accounts/[accountId]` stays out of the drawer because it needs an account ID. It can still open from an action or a deep link.

The drawer is one flat list of links. It does not have sections, separators, or inline controls such as a light or dark mode toggle. Drawer entries do not grant access to a page. The controller policy applies to drawer links as it does to other navigation.

### Localize the drawer

During initialization or a language change, set the content language and supply the matching drawer text. For example, for a drawer with a Home entry:

```rust
// Labels change in place. The manifest still determines order and destinations.
ctx.set_language_tag("es");
ctx.set_drawer_labels(tertium::DrawerLabels {
    open: "Abrir menú".into(),
    close: "Cerrar menú".into(),
    navigation: "Navegación".into(),
    back: "Atrás".into(),
    entries: [("/".into(), "Inicio".into())].into(),
});
```

Each call replaces the previous translations. Missing routes use their manifest labels. The shell ignores labels for routes outside the drawer. Custom controls inherit the host locale. Supply translated text through their bindings.

## Navigate from a page action

Use a generated route value instead of building a URL in Rust. For example, a row action can open an account detail page:

```rust
use crate::routes;
use tertium::ActionContext;

// Inside the accounts page controller's impl block:
fn open_account(ctx: Ctx, account_id: String) {
    if let Ok(id) = routes::AccountsDetailAccountId::try_from(account_id) {
        ctx.navigate(routes::AccountsDetail { account_id: id });
    }
}
```

In this example, the generated `AccountsDetail` destination represents `/accounts/[accountId]`. The A2UI action is named `open_account` and passes the selected ID. The `account_id` field is a typed wrapper that accepts only a legal URL segment; the `try_from` above rejects anything else. The destination requires `account_id`, so a missing argument fails the Rust build. The account controller still checks whether the requested account exists and is available to the user.

Ordinary navigation adds a page to the host’s navigation history. Back returns to the previous page. A redirect can replace the current destination instead. Tertium uses the host’s navigation stack or browser history rather than asking app code to maintain another stack.

## Open a page from an HTTPS link

Add the public origin to `tertium.json`. Include the existing app configuration alongside this field:

```json
{
  "links": { "origin": "https://my-app.example.com" }
}
```

The URL `https://my-app.example.com/accounts/acct-42` matches the same route as the row action. Tertium decodes the path and passes `acct-42` to the account controller. If no route matches, the app shows a not-found state. If the route matches but the account does not exist, the account controller handles that case.

### Deploy the link configuration

1. Configure the Web host to serve the app on direct visits to its routes. See [Build and deploy](build-and-deploy.md).
2. Build the iOS app with its real bundle ID and signing configuration. `ttm build ios` generates the signing entitlements and the `apple-app-site-association` file for that build.
3. Build the macOS app the same way. `ttm build macos` writes the entitlements and the association file under `dist/macos/.well-known/`.
4. When the Android target ships, build it with its real application ID and publish `assetlinks.json` at `/.well-known/assetlinks.json` for Android App Links, using the fingerprint of the certificate that signs the installed app.
5. Publish `apple-app-site-association` at `/.well-known/apple-app-site-association` for iOS and macOS Universal Links. Use the signed app’s associated domain and application identifier.

The HTTPS link opens the installed app if the platform verifies the association and allows the handoff. Otherwise, it can open the same page in the browser. The manifest alone does not activate mobile links.

### Check cold starts and sign-in

1. Open the link with the app closed. Check that it opens the intended account after startup.
2. Open the link while the app is already open. Check that it navigates to the intended account.
3. Open a protected link while signed out. Sign in and check that Tertium rechecks access before opening the account.
4. Open the link without the mobile app installed. Check that the browser opens the account route.

If the access policy returns `Forbidden`, Tertium does not open the page. A link identifies a destination, not a permission. See [Sign in and protect a page](auth.md) for the controller policy.
