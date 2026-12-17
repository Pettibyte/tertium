# Sign in and protect a page

Start with the form from [Create your first page](pages.md). In this tutorial, a successful sign-in sets the current user. A protected `/profile` page shows that user’s name.

> The Tertium API and page attribute in this tutorial are proposed. The app supplies the credential verifier and manages its session. Tertium does not provide an identity provider.

## 1. Set the current user after sign-in

Keep the `submit` button and its payload in `app/sign-in.t.json`. Add `InvalidCredentials` to `FormError` in `app/sign-in.t.rs`. Add `sign_in` to the page attribute and replace the `submit` method:

```rust
use tertium::{ActionContext, CurrentUser, PageAccess};
use crate::{auth, routes::Route};

pub(crate) struct SignIn;

#[tertium::page(access = PageAccess::Public, sign_in)]
impl SignIn {
    async fn submit(
        ctx: &mut ActionContext,
        username: String,
        password: String,
    ) -> Result<(), FormError> {
        let username = username.trim();
        if username.is_empty() {
            return Err(FormError::MissingUsername);
        }
        if password.is_empty() {
            return Err(FormError::MissingPassword);
        }

        let account = auth::sign_in(username, &password)
            .await
            .map_err(|_| FormError::InvalidCredentials)?;

        ctx.set_current_user(CurrentUser {
            username: account.username,
        });
        ctx.set("/password", "");
        ctx.resume_after_sign_in(Route::Profile);
        Ok(())
    }
}
```

The `sign_in` marker identifies the public page for signed-out users. The build rejects multiple sign-in pages or a sign-in page that requires authentication.

Tertium supplies `ActionContext` and enforces the page policy. Your app owns identity and sessions. Its `auth::sign_in` integration checks credentials through a trusted backend or identity provider and returns the verified account. The current user comes from that account, not from the text field.

`set_current_user` updates client state only. It does not establish a server session. See [Run an optional HTTP server](http-server.md) for how protected endpoints get their user context.

In `messages`, add a match arm for `Some(FormError::InvalidCredentials)`. Use **Could not sign in.** in English and **No se pudo iniciar sesión.** in Spanish. The existing `/error` binding shows the message. Do not put session tokens in the page data or log the password.

`resume_after_sign_in` tries the route that sent the user to sign-in. If there is no pending route, it opens `/profile`. Tertium checks the destination’s access policy before it opens the page.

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
    ],
    "dataModel": { "username": "" }
  }
}
```

Create `app/(app)/profile.t.rs` beside it:

```rust
use tertium::{PageAccess, PageContext};

pub(crate) struct Profile;

#[tertium::page(access = PageAccess::Authenticated)]
impl Profile {
    fn load(ctx: &mut PageContext) {
        if let Some(user) = ctx.current_user() {
            let username = user.username.clone();
            ctx.set("/username", username);
        }
    }
}
```

`PageAccess::Authenticated` is a Rust enum variant, not a string. The page macro generates a declaration that Rust checks against `PageAccess`. An unknown variant or a value of the wrong type fails the build. A page without an explicit policy also fails the build.

The `(app)` group does not protect the page. Tertium enforces the controller policy before `load` and before each action. If the page needs more than a signed-in user, it can also use a Rust policy function that returns `Access::Forbidden` to deny access. No action can override the page policy to become public. Your backend still enforces access to protected data and actions.

## 3. Trace the flow

| Start here | Expected result |
| --- | --- |
| Open `/profile` while signed out. | Tertium opens `/sign-in` and keeps `/profile` as the pending destination. |
| Submit with a missing field. | The form shows the validation error. The app does not call the verifier. |
| Submit credentials that the verifier rejects. | The form shows the sign-in error. Tertium does not set a current user. |
| Sign in successfully as `alex`. | Tertium checks `/profile` again. The page shows `alex` from the verified account. |
