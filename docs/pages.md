---
title: "Create your first page"
nav_order: 20
---

# Create your first page

Build a sign-in form with a username, a masked password, and a button. Then add validation and a language picker. This page does not authenticate anyone. Use sample input, not a real password.

> The screens use A2UI v1.0 JSON. The [Weather sample](https://github.com/Pettibyte/tertium/blob/main/samples/weather/README.md) is a working reference on Web, iOS, and macOS.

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
    ]
  }
}
```

Each `@path` points to a field in the Rust model: the page data has one source, defined in Rust. Tertium seeds the renderer from `Model::default()`, so the first view starts with empty drafts. The text fields update those values as the user types. The button sends both current values in the `submit` action. `obscured` masks the password on screen. It does not remove the password from the action payload.

In `app/sign-in.t.rs`, declare the page and its action method:

```rust
//! Sign-in form: a public page with two drafts and a submit button.
use tertium::{ActionContext, PageAccess};

type Ctx = ActionContext<Model, crate::App>;

/// The visible model. Drafts start empty; the renderer seeds from this default.
#[derive(Clone, Default, PartialEq, tertium::PageModel, tertium::serde::Serialize)]
#[serde(crate = "tertium::serde")]
struct Model {
    username: String,
    password: String,
}

struct SignIn;

#[tertium::page(access = PageAccess::Public, model = Model)]
impl SignIn {
    /// Read both drafts from the button payload. Nothing is visible yet.
    fn submit(_ctx: Ctx, username: String, password: String) {
        drop((username, password));
    }
}
```

Every page declares its access policy and names its visible model. `PageAccess::Public` lets signed-out users open this page. The `PageModel` derive turns the struct into the page contract: field names become data paths, and the default seeds the first view. The `Ctx` alias names the action context; `crate::App` is the shared application type from `src/lib.rs`, empty in the starter. Tertium matches the `submit` action to the method and passes the named values from the button payload. The button has no visible effect yet.

## 2. Validate on submit

Add an `error` field to `Model`. Its empty default seeds the first view with no message:

```rust
#[derive(Clone, Default, PartialEq, tertium::PageModel, tertium::serde::Serialize)]
#[serde(crate = "tertium::serde")]
struct Model {
    username: String,
    password: String,
    error: String,
}
```

Add `"error_message"` after `"password"` in the root column’s `children`. Add this component to `components`:

```json
{
  "id": "error_message",
  "component": "Text",
  "text": { "@path": "/error" },
  "@accessibility": { "live": "polite" }
}
```

An action returns nothing to the renderer; it edits the page model instead. Replace `submit` inside the `impl` block with a method that validates both drafts and publishes the result:

```rust
#[tertium::page(access = PageAccess::Public, model = Model)]
impl SignIn {
    /// Validate both drafts and publish the message in the page model.
    fn submit(ctx: Ctx, username: String, password: String) {
        let error = if username.trim().is_empty() {
            "Enter your username."
        } else if password.is_empty() {
            "Enter your password."
        } else {
            ""
        };
        ctx.update(|model| model.error = error.into());
    }
}
```

Show **Enter your username.** for an empty username and **Enter your password.** for an empty password. A successful submit writes an empty message, and an empty string shows nothing. `ctx.update` publishes only the changed fields, so the user can correct the input without typing both values again. Success here means only that both fields contain input.

## 3. Add a language picker

Basic controls fire no change action, so a picker selection reaches Rust only when a button sends it. The language picker therefore needs an explicit Apply button.

Add a `locale` field seeded with the English picker code, and a `labels` field for every visible string. Add `"language"` and `"apply"` after `"title"` in the root column’s `children`. Add these components:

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
},
{
  "id": "apply",
  "component": "Button",
  "child": "apply_label",
  "action": { "event": { "name": "apply_language", "context": { "locale": { "@path": "/locale" } } } }
},
{ "id": "apply_label", "component": "Text", "text": { "@path": "/labels/apply" } }
```

`ChoicePicker` expresses a single selection here. It stores the selection as an array, even with just one entry. The Basic Catalog does not guarantee a drop-down. An upstream renderer can show the same choices as a selection list instead.

Replace the title’s `text` and the submit label’s `text` with `{ "@path": "/labels/sign_in" }`. Bind the text field labels to `/labels/username` and `/labels/password` in the same way. These changes replace the visible strings without changing the field values or action names.

Add the translation table and the private error code to `app/sign-in.t.rs`:

```rust
//! Sign-in form with validation and two languages.
use tertium::{ActionContext, PageAccess};

type Ctx = ActionContext<Model, crate::App, Local>;

/// The languages this form speaks. The picker sends storage codes.
#[derive(Clone, Copy)]
enum Language {
    English,
    Spanish,
}

impl Language {
    /// The picker code for this language.
    fn code(self) -> &'static str {
        match self {
            Language::English => "en-US",
            Language::Spanish => "es-ES",
        }
    }

    /// Parse a picker code. An unknown code keeps the current language.
    fn from_code(code: &str) -> Option<Language> {
        match code {
            "en-US" => Some(Language::English),
            "es-ES" => Some(Language::Spanish),
            _ => None,
        }
    }
}

/// Why the last submit failed. The renderer never sees this code.
#[derive(Clone, Copy)]
enum FormError {
    MissingUsername,
    MissingPassword,
}

/// Private page state. Tertium never publishes it to the renderer.
#[derive(Default)]
struct Local {
    error: Option<FormError>,
}

/// Every visible string in the active language.
#[derive(Clone, PartialEq, tertium::PageModel, tertium::serde::Serialize)]
#[serde(crate = "tertium::serde")]
struct Labels {
    sign_in: String,
    language: String,
    apply: String,
    username: String,
    password: String,
}

#[derive(Clone, PartialEq, tertium::PageModel, tertium::serde::Serialize)]
#[serde(crate = "tertium::serde")]
struct Model {
    username: String,
    password: String,
    error: String,
    locale: Vec<String>,
    labels: Labels,
}

impl Default for Model {
    /// Seed the first view in English before any action runs.
    fn default() -> Self {
        let (labels, _) = messages(Language::English, None);
        Self {
            username: String::new(),
            password: String::new(),
            error: String::new(),
            locale: vec![Language::English.code().to_owned()],
            labels,
        }
    }
}

impl Model {
    /// The active language, defaulting to English.
    fn language(&self) -> Language {
        Language::from_code(self.locale.first().map_or("", String::as_str))
            .unwrap_or(Language::English)
    }
}

/// One entry per language, listing every visible string.
fn messages(language: Language, error: Option<FormError>) -> (Labels, &'static str) {
    let (labels, missing_username, missing_password) = match language {
        Language::Spanish => (
            Labels {
                sign_in: "Iniciar sesión".into(),
                language: "Idioma".into(),
                apply: "Aplicar".into(),
                username: "Usuario".into(),
                password: "Contraseña".into(),
            },
            "Escribe tu nombre de usuario.",
            "Escribe tu contraseña.",
        ),
        Language::English => (
            Labels {
                sign_in: "Sign in".into(),
                language: "Language".into(),
                apply: "Apply".into(),
                username: "Username".into(),
                password: "Password".into(),
            },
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

struct SignIn;

#[tertium::page(access = PageAccess::Public, model = Model, local = Local)]
impl SignIn {
    /// Validate both drafts and publish the localized message.
    fn submit(ctx: Ctx, username: String, password: String) {
        let error = if username.trim().is_empty() {
            Some(FormError::MissingUsername)
        } else if password.is_empty() {
            Some(FormError::MissingPassword)
        } else {
            None
        };
        ctx.local_mut(|local| local.error = error);
        let language = ctx.read(|model| model.language());
        let message = messages(language, error).1;
        ctx.update(|model| model.error = message.into());
    }

    /// Apply the picker's choice and re-render every string.
    fn apply_language(ctx: Ctx, locale: Vec<String>) {
        let language = Language::from_code(locale.first().map_or("", String::as_str))
            .unwrap_or(Language::English);
        let error = ctx.local(|local| local.error);
        let (labels, message) = messages(language, error);
        ctx.update(|model| {
            model.locale = locale;
            model.labels = labels;
            model.error = message.into();
        });
    }
}
```

`local = Local` names private page state that never reaches the renderer, and the `Ctx` alias names it alongside the model. The model default seeds `/labels` with the English strings before the page opens. Submit stores the failure code in `Local` and publishes the localized message. Apply parses the picker’s selection, keeps the current language for an unknown code, and re-renders `/labels` and the current message. Neither path replaces `/username` or `/password`. This is the label-table shape the Weather sample uses, minus its storage and persistence.

The expected result is that a user can submit an empty form, pick Español, select Apply, and read the same error in Spanish. The text they entered stays in place.

## 4. Check accessibility

For this form, the page already supplies most of what an A2UI renderer needs. The text fields and language picker have visible labels. Both buttons have a text child. The renderer maps these labels and control roles to the platform’s accessibility APIs. You do not need to repeat a visible label in `@accessibility.label`.

The validation message already uses `"@accessibility": { "live": "polite" }`. This asks a screen reader to announce an update without interrupting its current speech. The message names the field and tells the user what to enter. It does not rely on color alone.

Check the form on each target:

1. Move through the controls with a keyboard where supported. Check that focus is visible and follows the form’s order.
2. Use a screen reader to check the names of the fields, the language picker, and the buttons.
3. Submit an empty form. Check that the screen reader announces the error.
4. Check that translated labels and errors stay readable at large text sizes.

See the [A2UI accessibility requirements](https://a2ui.org/specification/v1.0-a2ui/#catalog-agnostic-accessibility-requirements) for renderer behavior. For a custom control, see [Create a custom control](custom-controls.md). The control author must supply and test its semantics.

## 5. Load and refresh a list

The sign-in page shows how to submit a form. The next example adds an approval queue that loads records asynchronously. It uses one Rust model for the initial page data and for build-time binding checks.

### Define the page model

In `app/approvals.t.rs`, define the fields that the screen can bind to. The approval service is app code. In this example, `approval_api::list` takes an owned filter string and returns `Result<Vec<ApprovalRow>, _>`.

```rust
use crate::approval_api;
use tertium::{ActionContext, PageAccess};

type Ctx = ActionContext<ApprovalsModel, crate::App>;

#[derive(Clone, Default, PartialEq, tertium::PageModel, tertium::serde::Serialize)]
#[serde(crate = "tertium::serde")]
pub(crate) struct ApprovalsModel {
    pub filter: String,
    pub rows: Vec<ApprovalRow>,
    pub status: String,
}

#[derive(Clone, PartialEq, tertium::PageModel, tertium::serde::Serialize)]
#[serde(crate = "tertium::serde")]
pub(crate) struct ApprovalRow {
    pub id: String,
    pub title: String,
}

struct Approvals;

#[tertium::page(access = PageAccess::Authenticated, model = ApprovalsModel)]
impl Approvals {
    /// The starter app keeps no session state. A real policy goes here;
    /// see Sign in and protect a page for the sign-in flow.
    fn access(_app: &crate::App) -> tertium::AccessDecision {
        tertium::AccessDecision::Allow
    }

    /// Open the queue with an empty filter and load the first page of rows.
    async fn load(ctx: Ctx) {
        Self::refresh(ctx, String::new()).await;
    }

    /// Replace the rows with the service result for one filter.
    async fn refresh(ctx: Ctx, filter: String) {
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

`PageModel` exposes the field schema to Tertium: field names become data paths, and `Vec<ApprovalRow>` describes the row type. The generated adapter seeds the renderer from `ApprovalsModel::default()` before mounting the surface. It calls `load` once per page instance. There is no second copy of the initial data in JSON.

An `Authenticated` page needs an `access` policy hook, and `ttm check` also requires a public sign-in page in the project. The hook above allows every visit so the example stays self-contained; a real app checks its session.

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

See [Sign in and protect a page](auth.md) to set up the sign-in flow and a real access policy for this protected route.