# Create your first page

Build a sign-in form with a username, a masked password, and a button. Then add validation and a language picker. This page does not authenticate anyone. Use sample input, not a real password.

> This tutorial describes the proposed Tertium API. The build tool and controller wiring are not implemented yet. The screen examples use A2UI v1.0 JSON.

## 1. Create the form

Create `app/sign-in.t.json` for the screen and `app/sign-in.t.rs` for its controller. The two files define the `/sign-in` route. See [Routing](routing.md) for more examples.

In `app/sign-in.t.json`, define the form:

```json
{
  "version": "1.0",
  "createSurface": {
    "surfaceId": "sign_in",
    "catalogId": "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json",
    "components": [
      { "id": "root", "component": "Column", "children": ["title", "username", "password", "submit"] },
      { "id": "title", "component": "Text", "text": "Sign in" },
      { "id": "username", "component": "TextField", "label": "Username", "value": { "@path": "/username" } },
      { "id": "password", "component": "TextField", "label": "Password", "value": { "@path": "/password" }, "variant": "obscured" },
      {
        "id": "submit", "component": "Button", "child": "submit_label", "variant": "primary",
        "action": {
          "event": {
            "name": "submit",
            "context": {
              "username": { "@path": "/username" },
              "password": { "@path": "/password" }
            }
          }
        }
      },
      { "id": "submit_label", "component": "Text", "text": "Sign in" }
    ],
    "dataModel": { "username": "", "password": "" }
  }
}
```

Each `@path` points to a value in the page data. The text fields update those values as the user types. The button sends both current values in the `submit` action. `obscured` masks the password on screen. It does not remove the password from the action payload.

In `app/sign-in.t.rs`, declare the page and its action method:

```rust
use tertium::PageAccess;

pub(crate) struct SignIn;

#[tertium::page(access = PageAccess::Public)]
impl SignIn {
    fn submit(username: String, password: String) {
        drop((username, password));
    }
}
```

Every page declares its access policy. `PageAccess::Public` lets signed-out users open this page. Tertium matches the `submit` action to the method and passes the named values. The button has no visible effect yet.

## 2. Validate on submit

Define `FormError` outside the `impl` block. Replace `submit` inside the block with a method that returns a validation error or success:

```rust
#[derive(Clone, Copy)]
pub(crate) enum FormError {
    MissingUsername,
    MissingPassword,
}

#[tertium::page(access = PageAccess::Public)]
impl SignIn {
    fn submit(username: String, password: String) -> Result<(), FormError> {
        if username.trim().is_empty() {
            return Err(FormError::MissingUsername);
        }
        if password.is_empty() {
            return Err(FormError::MissingPassword);
        }
        Ok(())
    }
}
```

Add `"error": ""` to `dataModel`. Add `"error_message"` after `"submit"` in the root column’s `children`. Add this component to `components`:

```json
{
  "id": "error_message",
  "component": "Text",
  "text": { "@path": "/error" },
  "@accessibility": { "live": "polite" }
}
```

On each submit, the controller integration keeps the error code and updates `/error`. Show **Enter your username.** for `MissingUsername` and **Enter your password.** for `MissingPassword`. Clear `/error` on `Ok(())`. Update only the message so the user can correct the input without typing both values again. Success here means only that both fields contain input.

## 3. Add a language picker

Add `"locale": ["en-US"]` to `dataModel`. Add `"language"` after `"title"` in the root column’s `children`. Add this component:

```json
{
  "id": "language",
  "component": "ChoicePicker",
  "label": { "@path": "/labels/language" },
  "variant": "mutuallyExclusive",
  "options": [
    { "label": "English", "value": "en-US" },
    { "label": "Español", "value": "es-ES" }
  ],
  "value": { "@path": "/locale" }
}
```

`ChoicePicker` expresses a single selection here. It stores the selection as an array, even with just one entry. The Basic Catalog does not guarantee a drop-down. An upstream renderer can show the same choices as a selection list instead.

Replace the title’s `text` and the submit label’s `text` with `{ "@path": "/labels/sign_in" }`. Bind the text field labels to `/labels/username` and `/labels/password` in the same way. These changes replace the visible strings without changing the field values or action name.

Add a small translation table to `app/sign-in.t.rs`:

```rust
pub(crate) struct Labels {
    pub sign_in: &'static str,
    pub username: &'static str,
    pub password: &'static str,
    pub language: &'static str,
}

pub(crate) fn messages(locale: &str, error: Option<FormError>) -> (Labels, &'static str) {
    let (labels, missing_username, missing_password) = match locale {
        "es-ES" => (
            Labels { sign_in: "Iniciar sesión", username: "Usuario", password: "Contraseña", language: "Idioma" },
            "Escribe tu nombre de usuario.",
            "Escribe tu contraseña.",
        ),
        _ => (
            Labels { sign_in: "Sign in", username: "Username", password: "Password", language: "Language" },
            "Enter your username.",
            "Enter your password.",
        ),
    };
    let message = match error {
        Some(FormError::MissingUsername) => missing_username,
        Some(FormError::MissingPassword) => missing_password,
        None => "",
    };
    (labels, message)
}
```

In the proposed controller integration, publish `messages("en-US", None)` as `/labels` and `/error` before the page opens. On a change to `/locale`, pass the selected language and current error code to `messages`. On submit, pass the current language and new error code. In both cases, update `/labels` and `/error` without replacing `/username` or `/password`.

The expected result is that a user can submit an empty form, change the language, and read the same error in Spanish. The text they entered stays in place.

## 4. Check accessibility

For this form, the page already supplies most of what an A2UI renderer needs. The text fields and language picker have visible labels. The button has a text child. The renderer maps these labels and control roles to the platform’s accessibility APIs. You do not need to repeat a visible label in `@accessibility.label`.

The validation message already uses `"@accessibility": { "live": "polite" }`. This asks a screen reader to announce an update without interrupting its current speech. The message names the field and tells the user what to enter. It does not rely on color alone.

Check the form on each target:

1. Move through the controls with a keyboard where supported. Check that focus is visible and follows the form’s order.
2. Use a screen reader to check the names of the fields, the language picker, and the button.
3. Submit an empty form. Check that the screen reader announces the error.
4. Check that translated labels and errors stay readable at large text sizes.

See the [A2UI accessibility requirements](https://a2ui.org/specification/v1.0-a2ui/#catalog-agnostic-accessibility-requirements) for renderer behavior. For a custom control, see [Create a custom control](custom-controls.md). The control author must supply and test its semantics.

## 5. Load and refresh a list

The sign-in page shows how to submit a form. The next example adds an approval queue that loads records asynchronously. It uses one Rust model for the initial page data and for build-time binding checks.

### Define the page model

In `app/approvals.t.rs`, define the fields that the screen can bind to. The approval service is app code. In this example, `approval_api::list` takes an owned filter string and returns `Result<Vec<ApprovalRow>, _>`.

```rust
use crate::approval_api;
use serde::{Deserialize, Serialize};
use tertium::{ActionContext, PageAccess};

#[derive(Default, Serialize, tertium::PageModel)]
pub(crate) struct ApprovalsModel {
    pub filter: String,
    pub rows: Vec<ApprovalRow>,
    pub status: String,
}

#[derive(Deserialize, Serialize, tertium::PageModel)]
pub(crate) struct ApprovalRow {
    pub id: String,
    pub title: String,
}

pub(crate) struct Approvals;

#[tertium::page(access = PageAccess::Authenticated, model = ApprovalsModel)]
impl Approvals {
    async fn load(ctx: &mut ActionContext<ApprovalsModel>) {
        Self::refresh(ctx, String::new()).await;
    }

    async fn refresh(ctx: &mut ActionContext<ApprovalsModel>, filter: String) {
        ctx.update(|data| {
            data.rows.clear();
            data.status = "Loading requests…".into();
        });

        let result = approval_api::list(filter).await;

        ctx.update(move |data| match result {
            Ok(rows) if rows.is_empty() => {
                data.status = "No matching requests.".into();
            }
            Ok(rows) => {
                data.rows = rows;
                data.status.clear();
            }
            Err(_) => {
                data.status = "Could not load requests. Select Refresh to try again.".into();
            }
        });
    }
}
```

In this proposed API, `PageModel` exposes the field schema to Tertium. The generated adapter seeds the renderer from `ApprovalsModel::default()` before mounting the surface. It calls `load` once per page instance. There is no second copy of the initial data in JSON.

### Bind the model and repeat rows

Create `app/approvals.t.json`:

```json
{
  "version": "1.0",
  "createSurface": {
    "surfaceId": "approvals",
    "catalogId": "https://a2ui.org/specification/v1_0/catalogs/basic/catalog.json",
    "components": [
      { "id": "root", "component": "Column", "children": ["filter", "refresh", "status", "requests"] },
      { "id": "filter", "component": "TextField", "label": "Filter requests", "value": { "@path": "/filter" } },
      {
        "id": "refresh",
        "component": "Button",
        "child": "refresh_label",
        "action": { "event": { "name": "refresh", "context": { "filter": { "@path": "/filter" } } } }
      },
      { "id": "refresh_label", "component": "Text", "text": "Refresh" },
      { "id": "status", "component": "Text", "text": { "@path": "/status" }, "@accessibility": { "live": "polite" } },
      { "id": "requests", "component": "List", "children": { "path": "/rows", "componentId": "request_title" } },
      { "id": "request_title", "component": "Text", "text": { "@path": "title" } }
    ]
  }
}
```

A `ChildList` template uses `componentId` to name the subtree to repeat. Its `path` points to the list in the page data. The binding `title` has no leading slash, so it reads the current row. For example, the first item reads `/rows/0/title`. The build checks that `/rows` is a list and that each row has a text field called `title`.

The generated action adapter matches `refresh` to the Rust method and passes the current `filter` from the button payload. It supplies `ActionContext` separately. A typo in a binding or a mismatch in the action payload fails the build.

### Keep input while a request runs

`ctx.update` applies a batch of changes to the current page data. Tertium publishes the loading update without waiting for the request to finish. On completion, the controller changes only `/rows` and `/status`. It does not replace the page data or write to `/filter`.

The request uses the filter captured at the start. A user can edit the filter while the request runs. The new text stays in the field and applies to the next refresh. This example allows one fetch at a time. The page adapter must suppress extra Refresh submissions until the active fetch finishes.

| Request state | What the page shows |
| --- | --- |
| Loading | **Loading requests…** and no rows. |
| Success with rows | The list of results and no status message. |
| Success without rows | **No matching requests.** |
| Failure | A message that tells the user to select Refresh and try again. |

### Leave the page during a request

The host ties each request to the page instance that started it. If the user leaves before a result arrives, the host requests cancellation where possible. It drops any late page update, even if the user already reopened `/approvals`. The new page instance starts its own load.

Dropping a page update does not undo an operation that already reached a server. For an action that changes server data, the app must reconcile the outcome separately.

Test the page with a slow response. Type into the filter while it loads and check that the result does not replace the text. Test an empty response and a failed request. Then leave and reopen the page before a response arrives. Check that the old result does not appear in the new page instance.

See [Sign in and protect a page](auth.md) to set up the sign-in flow for this protected route.
