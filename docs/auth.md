---
title: "Sign in and protect a page"
nav_order: 50
---

# Sign in and protect a page

Start with the form from [Create your first page](pages.md). In this tutorial, a successful sign-in sets the current user. A protected `/profile` page shows that user's name.

> Tertium does not provide an identity provider. Your app supplies the credential verifier, and the current user lives in your app state. 

## 1. Set the current user after sign-in

Replace the starter's `pub type App = ();` in `src/lib.rs` with a struct that holds the signed-in account. Keep `catalogs()` and the `include!` line unchanged:

```rust
//! Shared application root. Run `ttm check` to generate the page modules.

pub mod auth;

/// The signed-in account, shared by every page in this session.
pub struct App {
    pub user: Option<Account>,
}

/// A verified account returned by the credential check.
pub struct Account {
    pub username: String,
}

impl Default for App {
    /// Start signed out.
    fn default() -> Self {
        Self { user: None }
    }
}
```

Create `src/auth.rs` with the credential check. The verifier below is a toy; a real app checks credentials through a trusted backend or identity provider:

```rust
//! The tutorial's toy credential check. Replace it with your real verifier.
use crate::Account;

/// Check the credentials through your trusted backend or identity provider.
pub async fn sign_in(username: &str, password: &str) -> Result<Account, ()> {
    if username == "alex" && password == "s3cret" {
        Ok(Account {
            username: username.to_owned(),
        })
    } else {
        Err(())
    }
}
```

Keep the `submit` button and its payload in `app/sign-in.t.json`. Add `InvalidCredentials` to `FormError` in `app/sign-in.t.rs`, add `sign_in = true` to the page attribute, and replace the `submit` method:

```rust
use crate::{auth, routes};
```

```rust
/// Why the last submit failed. The renderer never sees this code.
#[derive(Clone, Copy)]
enum FormError {
    MissingUsername,
    MissingPassword,
    InvalidCredentials,
}
```

```rust
#[tertium::page(access = PageAccess::Public, model = Model, local = Local, sign_in = true)]
impl SignIn {
    /// Validate locally, verify the credentials, then resume the pending route.
    async fn submit(ctx: Ctx, username: String, password: String) {
        let error = if username.trim().is_empty() {
            Some(FormError::MissingUsername)
        } else if password.is_empty() {
            Some(FormError::MissingPassword)
        } else {
            match auth::sign_in(username.trim(), &password).await {
                Ok(account) => {
                    ctx.app_mut(|app| app.user = Some(account));
                    None
                }
                Err(_) => Some(FormError::InvalidCredentials),
            }
        };
        ctx.local_mut(|local| local.error = error);
        let language = ctx.read(|model| model.language());
        let message = messages(language, error).1;
        let signed_in = error.is_none();
        ctx.update(|model| {
            model.error = message.into();
            if signed_in {
                model.password.clear();
            }
        });
        if signed_in {
            ctx.resume_after_sign_in(routes::Profile);
        }
    }
}
```

In `messages`, add an `invalid_credentials` string to both language arms and a match arm for the new variant. Use **Could not sign in.** in English and **No se pudo iniciar sesión.** in Spanish. The existing `/error` binding shows the message. Do not put session tokens in the page data or log the password.

The `sign_in` marker identifies the public page for signed-out users. The build rejects multiple sign-in pages, a sign-in page that requires authentication, and a sign-in page with path parameters.

Tertium supplies the action context and enforces the page policy. Your app owns identity and sessions. The current user comes from the verified account, not from the text field. Storing the account in `crate::App` updates client state only. It does not establish a server session. See [Run an optional HTTP server](http-server.md) for how protected endpoints get their user context.

`resume_after_sign_in` tries the route that sent the user to sign-in. If there is no pending route, it opens `/profile`. Tertium checks the destination's access policy before it opens the page.

## 2. Add the protected profile page

Create `app/(app)/profile.t.json`:

```json
{
  "version": "1.0",
  "createSurface": {
    "surfaceId": "profile",
    "catalogId": "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json",
    "components": [
      { "id": "root", "component": "Text", "text": { "@path": "/username" } }
    ]
  }
}
```

Create `app/(app)/profile.t.rs` beside it:

```rust
use tertium::{ActionContext, PageAccess};

type Ctx = ActionContext<Model, crate::App>;

#[derive(Clone, Default, PartialEq, tertium::PageModel, tertium::serde::Serialize)]
#[serde(crate = "tertium::serde")]
struct Model {
    username: String,
}

struct Profile;

#[tertium::page(access = PageAccess::Authenticated, model = Model)]
impl Profile {
    /// Only a signed-in session opens this page.
    fn access(app: &crate::App) -> tertium::AccessDecision {
        if app.user.is_some() {
            tertium::AccessDecision::Allow
        } else {
            tertium::AccessDecision::SignInRequired
        }
    }

    /// Show the verified account's username.
    async fn load(ctx: Ctx) {
        let username = ctx.app(|app| app.user.as_ref().map(|user| user.username.clone()));
        if let Some(username) = username {
            ctx.update(|model| model.username = username);
        }
    }
}
```

`PageAccess::Authenticated` is a Rust enum variant, not a string. The page macro generates a declaration that Rust checks against `PageAccess`. An unknown variant or a value of the wrong type fails the build. A page without an explicit policy also fails the build, and an authenticated page also requires the `access` policy method shown above. The method returns `AccessDecision::Allow`, `AccessDecision::SignInRequired`, or `AccessDecision::Forbidden`.

The `(app)` group does not protect the page. Tertium runs the policy before the page opens, including a fresh check when a resumed destination is retried. A page's policy is declared once and no action can change it. Your backend still enforces access to protected data and actions.

## 3. Trace the flow

| Start here | Expected result |
| --- | --- |
| Open `/profile` while signed out. | Tertium opens `/sign-in` and keeps `/profile` as the pending destination. |
| Submit with a missing field. | The form shows the validation error. The app does not call the verifier. |
| Submit credentials that the verifier rejects. | The form shows the sign-in error. The app does not store a current user. |
| Sign in successfully as `alex`. | Tertium checks `/profile` again. The page shows `alex` from the verified account. |