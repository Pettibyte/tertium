// Exercises the shared approval app installed by the CLI, not a test-only host.
#if TERTIUM_APPROVAL_TEST
import XCTest

final class ApprovalUITests: XCTestCase {
    @MainActor
    func testListRequestsAndStorage() {
        // Start explicitly on the list to make the run independent of saved startup routes.
        let app = approval(path: "/approvals")
        let filter = app.textFields.firstMatch
        XCTAssertTrue(filter.waitForExistence(timeout: 15))
        button("Forget saved filter", app: app).tap()
        expect("Saved filter removed.", app: app)
        replace(filter, with: "slow")
        button("Refresh", app: app).tap()
        replace(filter, with: "travel")
        XCTAssertTrue(button("Approve office supplies", app: app).waitForExistence(timeout: 12))
        XCTAssertEqual(filter.value as? String, "travel")
        capture("01-list-draft", app: app)

        button("Refresh", app: app).tap()
        XCTAssertTrue(button("Approve travel request", app: app).waitForExistence(timeout: 8))
        button("Save filter", app: app).tap()
        expect("Filter saved.", app: app)
        app.terminate()
        app.launch()
        expect("Approvals loaded.", app: app)
        XCTAssertEqual(filter.value as? String, "travel")
        capture("02-list-restored-filter", app: app)

        button("Forget saved filter", app: app).tap()
        expect("Saved filter removed.", app: app)
        app.terminate()
        app.launch()
        expect("Approvals loaded.", app: app)
        XCTAssertTrue(button("Approve laptop purchase", app: app).exists)
        XCTAssertNotEqual(filter.value as? String, "travel")

        replace(filter, with: "unknown")
        button("Refresh", app: app).tap()
        expect("No approvals found.", app: app)
        replace(filter, with: "retry")
        button("Refresh", app: app).tap()
        expect("Could not load approvals. Select Refresh to retry.", app: app)
        capture("03-list-retry", app: app)
        button("Refresh", app: app).tap()
        XCTAssertTrue(button("Approve travel request", app: app).waitForExistence(timeout: 8))
        XCTAssertFalse(app.staticTexts["host-error"].exists)
    }

    @MainActor
    func testProtectedRouteAndBack() {
        // Open from a real renderer row action and return to the list after sign-in.
        let app = approval(path: "/")
        expect("Approvals demo", app: app)
        button("Menu", app: app).tap()
        button("Approvals", app: app).tap()
        expect("Approvals loaded.", app: app)
        button("Approve laptop purchase", app: app).tap()
        expect("Sign in", app: app)
        let code = app.textFields.firstMatch
        replace(code, with: "bad")
        button("Continue", app: app).tap()
        XCTAssertTrue(code.exists)
        XCTAssertFalse(app.staticTexts["Request ID: laptop-42"].exists)
        replace(code, with: "demo")
        button("Continue", app: app).tap()
        expect("Request ID: laptop-42", app: app)
        capture("04-protected-detail", app: app)
        button("Back", app: app).tap()
        expect("Approval list", app: app)
        XCTAssertFalse(app.staticTexts["Sign in"].exists)
    }

    @MainActor
    func testSavedStartupAndExplicitPathPrecedence() {
        // An explicit path must bypass the app's saved startup preference.
        let app = approval(path: "/approvals")
        expect("Approvals loaded.", app: app)
        button("Use list as start page", app: app).tap()
        expect("Approval list saved as the start page.", app: app)
        app.terminate()
        app.launchArguments = []
        app.launch()
        expect("Approval list", app: app)
        app.terminate()
        app.launchArguments = ["--tertium-simulator-path", "/"]
        app.launch()
        expect("Approvals demo", app: app)
        app.terminate()
        app.launchArguments = ["--tertium-simulator-path", "/missing"]
        app.launch()
        expect("Page not found", app: app)
        XCTAssertFalse(app.staticTexts["Approval list"].exists)
        capture("07-explicit-path-not-found", app: app)
    }

    @MainActor
    func testSimulatorStartupPathDenial() {
        // Inject the path at the host boundary; this does not test Universal Links association.
        let app = approval(path: "/approvals/missing")
        expect("Sign in", app: app)
        replace(app.textFields.firstMatch, with: "demo")
        button("Continue", app: app).tap()
        expect("Access denied", app: app)
        XCTAssertFalse(app.staticTexts["Request ID: missing"].exists)
        capture("05-access-denied", app: app)
    }

    @MainActor
    func testGapStopsBeforeWriting() {
        // A bad sequence must stop the host before the storage adapter starts.
        let app = approval(path: "/approvals", options: ["--tertium-simulator-gap", "save_filter"])
        let filter = app.textFields.firstMatch
        expect("Approvals loaded.", app: app)
        button("Forget saved filter", app: app).tap()
        expect("Saved filter removed.", app: app)
        replace(filter, with: "slow")
        button("Save filter", app: app).tap()
        XCTAssertTrue(app.staticTexts["host-error"].waitForExistence(timeout: 5))
        XCTAssertFalse(button("Refresh", app: app).exists)
        capture("06-stopped-before-write", app: app)
        button("Restart", app: app).tap()
        expect("Approvals loaded.", app: app)
        XCTAssertNotEqual(filter.value as? String, "slow")
    }

    @MainActor
    func testForegroundKeepsDraft() {
        // A foreground transition must not replace the active page or its renderer model.
        let app = approval(path: "/approvals")
        expect("Approvals loaded.", app: app)
        let filter = app.textFields.firstMatch
        button("Forget saved filter", app: app).tap()
        expect("Saved filter removed.", app: app)
        replace(filter, with: "slow")
        XCUIDevice.shared.press(.home)
        app.activate()
        expect("Back in approvals. Select Refresh to check for changes.", app: app)
        XCTAssertEqual(filter.value as? String, "slow")
        app.terminate()
        app.launch()
        expect("Approvals loaded.", app: app)
        XCTAssertTrue(button("Approve laptop purchase", app: app).exists)
        XCTAssertNotEqual(filter.value as? String, "slow")
    }

    @MainActor
    func testTypedStorageFailures() {
        // Request failures cross the bridge as request results, not session errors.
        for (code, message) in [
            ("quota", "Storage is full. Filter not saved."),
            ("unavailable", "Storage is unavailable. Filter not saved."),
        ] {
            let app = approval(path: "/approvals", options: ["--tertium-simulator-write-error", code])
            expect("Approvals loaded.", app: app)
            let filter = app.textFields.firstMatch
            replace(filter, with: "draft")
            button("Save filter", app: app).tap()
            expect(message, app: app)
            XCTAssertEqual(filter.value as? String, "draft")
            XCTAssertFalse(app.staticTexts["host-error"].exists)
            app.terminate()
        }
    }

    @MainActor
    private func approval(path: String, options: [String] = []) -> XCUIApplication {
        // The installed app is the generated product, not the UI test target's app.
        let app = XCUIApplication(bundleIdentifier: "org.tertium.approval-check")
        app.launchArguments = ["--tertium-simulator-path", path] + options
        app.launch()
        return app
    }

    @MainActor
    private func button(_ label: String, app: XCUIApplication) -> XCUIElement {
        // Match the accessible label, not an inherited A2UI root identifier.
        app.buttons.matching(NSPredicate(format: "label == %@", label)).firstMatch
    }

    @MainActor
    private func replace(_ field: XCUIElement, with text: String) {
        // Type through the field's real binding so Rust sees the draft only on submit.
        XCTAssertTrue(field.waitForExistence(timeout: 8))
        field.tap()
        if let draft = field.value as? String, draft != field.placeholderValue, !draft.isEmpty {
            field.typeText(String(repeating: XCUIKeyboardKey.delete.rawValue, count: draft.count))
        }
        field.typeText(text)
        XCTAssertEqual(field.value as? String, text)
    }

    @MainActor
    private func expect(_ label: String, app: XCUIApplication) {
        // Wait for committed state, not an arbitrary sleep between actions.
        XCTAssertTrue(app.staticTexts[label].waitForExistence(timeout: 10), label)
    }

    @MainActor
    private func capture(_ name: String, app: XCUIApplication) {
        // Keep screenshot evidence with the same XCTest run as the assertions.
        let attachment = XCTAttachment(screenshot: app.screenshot())
        attachment.name = name
        attachment.lifetime = .keepAlways
        add(attachment)
    }
}
#endif
