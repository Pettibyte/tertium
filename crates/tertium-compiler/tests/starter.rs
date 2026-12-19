//! CLI smoke tests use a generated app outside the Tertium checkout.
use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
};

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn success(output: Output) {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

fn cli(cwd: &std::path::Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ttm"))
        .args(args)
        .current_dir(cwd)
        .output()
        .unwrap()
}

#[test]
fn starter_checks_and_rejects_a_bad_binding() {
    let parent_name = if cfg!(windows) { "test" } else { "\"test\"" };
    let parent = Scratch(
        std::env::temp_dir().join(format!("tertium-compiler-{parent_name}-{}", std::process::id())),
    );
    fs::create_dir(&parent.0).unwrap();
    success(cli(&parent.0, &["new", "example"]));
    assert!(!cli(&parent.0, &["new", "example"]).status.success());
    let app = parent.0.join("example");
    for (path, expected) in [
        (
            ".gitignore",
            include_str!("../templates/starter/.gitignore"),
        ),
        (
            "src/lib.rs",
            include_str!("../templates/starter/src/lib.rs"),
        ),
        (
            "app/index.t.rs",
            include_str!("../templates/starter/app/index.t.rs"),
        ),
        (
            "app/index.t.json",
            include_str!("../templates/starter/app/index.t.json"),
        ),
    ] {
        assert_eq!(
            fs::read_to_string(app.join(path)).unwrap(),
            expected,
            "{path}"
        );
    }
    success(cli(&app, &["check"]));
    assert!(app.join(".tertium/routes.json").is_file());
    // A host upgrade may leave a stale registry on disk. The helper must not load it.
    let registry = app.join(".tertium/registry.rs");
    fs::write(&registry, "compile_error!(\"obsolete host\");").unwrap();
    success(cli(&app, &["check"]));
    let refreshed = fs::read_to_string(registry).unwrap();
    assert!(refreshed.contains("__tertium_open_compiled_session"));
    assert!(!refreshed.contains("obsolete host"));
    exercise_destinations(&app);
    let path = app.join("app/index.t.json");
    let screen = fs::read_to_string(&path).unwrap();
    fs::write(path, screen.replace("/reference", "/missing")).unwrap();
    let output = cli(&app, &["check"]);
    assert!(!output.status.success());
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(
        error.contains("index.t.json") && error.contains("/missing"),
        "{error}"
    );
}

#[test]
fn ios_starter_contract_check_needs_no_xcode() {
    // Check the selected iOS subset outside the checkout without a platform build.
    let parent = Scratch(std::env::temp_dir().join(format!("ttm-ios-{}", std::process::id())));
    fs::create_dir(&parent.0).unwrap();
    success(cli(&parent.0, &["new", "example"]));
    let app = parent.0.join("example");
    fs::write(
        app.join("tertium.json"),
        r#"{"name":"Example","targets":["ios"],"ios":{"bundleId":"org.tertium.example"}}"#,
    )
    .unwrap();
    success(cli(&app, &["check"]));
    assert!(!app.join(".tertium/hosts/ios").exists());
    // A same-version bridge from another checkout must fail before Xcode is required.
    let other = parent.0.join("foreign");
    fs::create_dir_all(other.join("src")).unwrap();
    fs::write(other.join("src/lib.rs"), "").unwrap();
    fs::write(
        other.join("Cargo.toml"),
        format!(
            "[package]\nname='tertium-bridge'\nversion='{}'\nedition='2024'\n",
            env!("CARGO_PKG_VERSION")
        ),
    )
    .unwrap();
    let manifest = app.join("Cargo.toml");
    let source = fs::read_to_string(&manifest).unwrap();
    // Drop the Windows bridge so the graph holds exactly one tertium-bridge: the
    // foreign one below. Otherwise the real bridge that tertium-windows-bridge
    // pulls in would collide with it in the lockfile, and cargo would report the
    // collision instead of the mixed-build diagnostic under test.
    let source: String = source
        .lines()
        .filter(|line| !line.starts_with("tertium-windows-bridge ="))
        .map(|line| format!("{line}\n"))
        .collect();
    let old = source
        .lines()
        .find(|line| line.starts_with("tertium-bridge ="))
        .unwrap();
    fs::write(
        manifest,
        source.replace(old, "tertium-bridge = { path = '../foreign' }"),
    )
    .unwrap();
    let failure = cli(&app, &["check"]);
    let error = String::from_utf8_lossy(&failure.stderr);
    assert!(
        !failure.status.success() && error.contains("Mixed Tertium build: tertium-bridge"),
        "{error}"
    );
}

#[test]
fn windows_starter_registry_exports_the_open_symbol() {
    // The Windows target must export the same matched-build C ABI the host
    // loads, without generating a host project at check time.
    let parent = Scratch(std::env::temp_dir().join(format!("ttm-windows-{}", std::process::id())));
    fs::create_dir(&parent.0).unwrap();
    success(cli(&parent.0, &["new", "example"]));
    let app = parent.0.join("example");
    fs::write(
        app.join("tertium.json"),
        r#"{"name":"Example","targets":["windows"]}"#,
    )
    .unwrap();
    success(cli(&app, &["check"]));
    assert!(!app.join(".tertium/hosts/windows").exists());
    let registry = fs::read_to_string(app.join(".tertium/registry.rs")).unwrap();
    assert!(registry.contains("tertium_windows_open"), "{registry}");
    assert!(registry.contains("open_with"), "{registry}");
    assert!(!registry.contains("tertium_ios_open"), "{registry}");
}

fn exercise_destinations(app: &std::path::Path) {
    let make_route = |stem: &str| {
        for extension in ["rs", "json"] {
            let target = app.join(format!("app/{stem}.t.{extension}"));
            fs::create_dir_all(target.parent().unwrap()).unwrap();
            fs::copy(app.join(format!("app/index.t.{extension}")), target).unwrap();
        }
    };
    make_route("(main)/orders/[orderId]/index");
    make_route("orders/new");
    let lib = app.join("src/lib.rs");
    let original = fs::read_to_string(&lib).unwrap();
    let usage = r#"
#[doc(hidden)]
pub fn destination() -> tertium::Route {
    use routes::{OrdersDetail, OrdersDetailOrderId};
    let order_id = OrdersDetailOrderId::try_from("ą/b%2F").unwrap();
    OrdersDetail { order_id }.into()
}
#[test]
fn matches_paths() {
    let path = destination().path().unwrap();
    assert_eq!(path, "/orders/%C4%85%2Fb%252F");
    let route = routes::TABLE.match_path(&format!("{path}?ignored=yes#also-ignored")).unwrap();
    assert_eq!(route, destination());
    assert_eq!(routes::OrdersDetail::try_from(&route).unwrap().order_id.as_str(), "ą/b%2F");
    assert_eq!(routes::TABLE.match_path("/orders/new").unwrap().pattern(), "/orders/new");
    for path in ["/unknown", "/orders", "/orders/", "/orders/%", "/orders/%xx", "/orders/%FF"] {
        assert!(routes::TABLE.match_path(path).is_none(), "{path}");
    }
}
"#;
    fs::write(&lib, format!("{original}{usage}")).unwrap();
    success(cli(app, &["check"]));
    success(
        Command::new("cargo")
            .args(["test", "--quiet", "--lib"])
            .current_dir(app)
            .output()
            .unwrap(),
    );
    // An earlier route in discovery order must not change this caller's API.
    make_route("another");
    success(cli(app, &["check"]));
    for (replacement, expected) in [
        ("OrdersDetail {}", "missing field"),
        (
            "OrdersDetail { order_id: String::new() }",
            "expected `OrdersDetailOrderId`",
        ),
    ] {
        fs::write(
            &lib,
            format!(
                "{original}{}",
                usage.replace("OrdersDetail { order_id }", replacement)
            ),
        )
        .unwrap();
        let failed = cli(app, &["check"]);
        let diagnostic = String::from_utf8_lossy(&failed.stderr);
        assert!(
            !failed.status.success() && diagnostic.contains(expected),
            "{diagnostic}"
        );
    }
    fs::write(lib, original).unwrap();
}
