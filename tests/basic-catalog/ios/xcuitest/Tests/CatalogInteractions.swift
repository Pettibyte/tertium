// Drive the installed, generated Tertium catalog application. No renderer test doubles.
import XCTest

@MainActor final class CatalogInteractions: XCTestCase {
    private func launch(_ path: String = "/catalog") -> XCUIApplication {
        // Let the real host resolve the requested page, including startup checks.
        let app = XCUIApplication(bundleIdentifier: "org.tertium.catalog-check")
        app.launchArguments = ["--tertium-simulator-path", path]
        app.launch()
        XCTAssertFalse(app.staticTexts["host-error"].exists)
        return app
    }

    private func capture(_ name: String, _ app: XCUIApplication) {
        // Keep visual and accessibility evidence even on successful runs.
        let image = XCTAttachment(screenshot: app.screenshot())
        image.name = name
        image.lifetime = .keepAlways
        add(image)
        print("CATALOG \(name)\n\(app.debugDescription)")
    }

    private func button(_ label: String, _ app: XCUIApplication) -> XCUIElement {
        // A parent often supplies the SwiftUI identifier, so query the visible label.
        app.buttons.matching(NSPredicate(format: "label == %@", label)).firstMatch
    }

    func testInputs() {
        // A controller echo proves that edits crossed the bridge, not just the UI.
        let app = launch()
        let large = button("Large", app)
        XCTAssertTrue(large.waitForExistence(timeout: 10))
        capture("inputs", app)
        XCTAssertTrue(app.staticTexts["Fixed second"].exists)
        large.tap()
        app.descendants(matching: .any).matching(NSPredicate(format: "label == 'Active'")).firstMatch.tap()
        app.sliders.firstMatch.adjust(toNormalizedSliderPosition: 0.75)
        button("Read values", app).tap()
        capture("edited", app)
        let result = app.staticTexts.matching(NSPredicate(format: "label BEGINSWITH 'b true '")).firstMatch
        XCTAssertTrue(result.waitForExistence(timeout: 5))
        XCTAssertFalse(result.label.hasPrefix("b true 40 "))
        button("Show modal", app).tap()
        XCTAssertTrue(app.staticTexts["Modal body"].waitForExistence(timeout: 5))
        button("Close", app).tap()
        XCTAssertTrue(app.staticTexts["Modal body"].waitForNonExistence(timeout: 5))
    }

    func testDate() {
        // Pick a different day and verify its wire value in the Rust echo.
        let app = launch()
        button("Date Picker", app).tap()
        capture("calendar", app)
        let day = app.descendants(matching: .any).matching(NSPredicate(format: "label CONTAINS 'January 17'")).firstMatch
        XCTAssertTrue(day.waitForExistence(timeout: 3))
        day.tap()
        if day.exists { app.coordinate(withNormalizedOffset: CGVector(dx: 0.9, dy: 0.2)).tap() }
        capture("date", app)
        button("Read values", app).tap()
        XCTAssertTrue(app.staticTexts.matching(NSPredicate(format: "label CONTAINS '2025-01-17'")).firstMatch.waitForExistence(timeout: 5))
    }

    func testFunctions() {
        // Locale must change an existing expression without replacing the edited field.
        let app = launch()
        button("Checks", app).tap()
        capture("functions", app)
        XCTAssertTrue(app.staticTexts["1,234.50"].waitForExistence(timeout: 5))
        XCTAssertTrue(app.staticTexts["$3.00"].exists)
        XCTAssertTrue(app.staticTexts["2025-01-15"].exists)
        XCTAssertTrue(app.staticTexts["items"].exists)
        XCTAssertTrue(app.staticTexts["Name: ABC"].exists)
        let code = app.textFields.firstMatch
        code.tap()
        code.typeText("D")
        button("German", app).tap()
        capture("german", app)
        XCTAssertTrue(app.staticTexts["1.234,50"].waitForExistence(timeout: 5))
        XCTAssertEqual(code.value as? String, "ABCD")
    }

    func testValidation() {
        // Exercise each validation rule independently of Rust dispatch.
        let app = launch()
        button("Checks", app).tap()
        let code = app.textFields.firstMatch
        let delete = XCUIKeyboardKey.delete.rawValue
        code.tap()
        let email = app.textFields.element(boundBy: 1)
        code.typeText("1")
        email.tap()
        capture("invalid", app)
        XCTAssertTrue(app.staticTexts["Use uppercase"].waitForExistence(timeout: 3))
        code.tap()
        code.typeText(String(repeating: delete, count: 3))
        email.tap()
        capture("short", app)
        XCTAssertTrue(app.staticTexts["Use two to four characters"].waitForExistence(timeout: 3))
        code.tap()
        code.typeText(delete)
        email.tap()
        XCTAssertTrue(app.staticTexts["Required"].waitForExistence(timeout: 3))
        code.tap()
        code.typeText("AB")
        XCTAssertFalse(app.staticTexts["Logic failed"].exists)
        email.tap()
        email.typeText("!")
        code.tap()
        capture("email", app)
        XCTAssertTrue(app.staticTexts["Invalid email"].waitForExistence(timeout: 3))
        button("Inputs", app).tap()
        app.sliders.firstMatch.adjust(toNormalizedSliderPosition: 0)
        button("Checks", app).tap()
        capture("numeric", app)
        XCTAssertTrue(app.staticTexts["Raise level"].waitForExistence(timeout: 3))
    }

    func testExternalLink() {
        // The renderer must hand the user-activated HTTPS link to iOS.
        let app = launch()
        button("Checks", app).tap()
        button("Visit site", app).tap()
        let safari = XCUIApplication(bundleIdentifier: "com.apple.mobilesafari")
        XCTAssertTrue(safari.wait(for: .runningForeground, timeout: 8))
        app.activate()
    }

    func testMedia() {
        // The loopback fixture server handles AVPlayer's byte-range requests.
        let app = launch()
        button("Media", app).tap()
        let audio = button("Play", app)
        XCTAssertTrue(audio.waitForExistence(timeout: 8))
        audio.tap()
        XCTAssertTrue(button("Pause", app).waitForExistence(timeout: 5))
        capture("media", app)
        button("Pause", app).tap()
        app.otherElements["Video"].firstMatch.tap()
        let elapsed = app.staticTexts.matching(NSPredicate(format: "label MATCHES '0:0[1-5] elapsed'"))
        XCTAssertTrue(elapsed.firstMatch.waitForExistence(timeout: 5))
        capture("video", app)
    }

    func testAudioProgress() throws {
        // A VM with no audio device cannot advance the simulator's audio clock.
        let app = launch()
        button("Media", app).tap()
        button("Play", app).tap()
        let elapsed = app.staticTexts.matching(NSPredicate(format: "label MATCHES '0:0[1-5]'"))
        XCTAssertTrue(elapsed.firstMatch.waitForExistence(timeout: 5))
    }

    func testRepeatedChildren() {
        // A row action removes only its own record.
        let app = launch("/")
        XCTAssertTrue(app.staticTexts["First row"].waitForExistence(timeout: 8))
        button("Remove", app).tap()
        XCTAssertTrue(app.staticTexts["Removed r1"].waitForExistence(timeout: 5))
        XCTAssertTrue(app.staticTexts["Second row"].exists)
    }
}
