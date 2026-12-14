// Drives native controls in the Simulator and keeps visual evidence in the result bundle.
import XCTest

final class ValidationFormUITests: XCTestCase {
    @MainActor
    func testRendererUsesExactValidationFixtures() {
        // The visible update proves that the probe received the matching A2UI action.
        #if TERTIUM_GENERATED_TEST
        // Reject any extra mount or change outside /status during these actions.
        let app = XCUIApplication(bundleIdentifier: "org.tertium.generated-check")
        app.launchArguments = ["--tertium-status-only"]
        #else
        let app = XCUIApplication()
        #endif
        app.launch()
        let field = app.textFields.firstMatch
        XCTAssertTrue(field.waitForExistence(timeout: 20))
        // SwiftUI can inherit the root's identifier. Select by the visible accessibility label.
        let submit = app.buttons.matching(NSPredicate(format: "label == %@", "Check code")).firstMatch
        XCTAssertTrue(submit.exists)
        capture("01-shared-form", app: app)

        field.tap()
        field.typeText("AB")
        submit.tap()
        XCTAssertTrue(app.staticTexts["Enter at least three characters."].waitForExistence(timeout: 10))
        XCTAssertEqual(field.value as? String, "AB")
        XCTAssertFalse(app.staticTexts["probe-error"].exists)
        capture("02-validation-patch", app: app)

        #if TERTIUM_GENERATED_TEST
        // Type without another tap. The error patch must leave the field and caret active.
        field.typeText("C")
        XCTAssertEqual(field.value as? String, "ABC")
        submit.tap()
        XCTAssertTrue(app.staticTexts["Code accepted."].waitForExistence(timeout: 10))
        XCTAssertEqual(field.value as? String, "ABC")
        XCTAssertFalse(app.staticTexts["probe-error"].exists)
        XCTAssertFalse(app.staticTexts["host-error"].exists)
        capture("03-accepted", app: app)
        field.typeText("D")
        XCTAssertEqual(field.value as? String, "ABCD")
        #endif
    }

    #if TERTIUM_GENERATED_TEST
    @MainActor
    func testValidationKeepsSelectedDraft() {
        // A typing replacement proves the patch did not collapse a non-empty selection.
        let app = XCUIApplication(bundleIdentifier: "org.tertium.generated-check")
        app.launch()
        let field = app.textFields.firstMatch
        XCTAssertTrue(field.waitForExistence(timeout: 20))
        field.tap()
        field.typeText("AB")
        field.coordinate(withNormalizedOffset: CGVector(dx: 0.07, dy: 0.7)).doubleTap()
        let submit = app.buttons.matching(NSPredicate(format: "label == %@", "Check code")).firstMatch
        let status = app.staticTexts["Enter at least three characters."]
        submit.tap()
        // The first tap can dismiss the system edit menu instead of running the action.
        if !status.waitForExistence(timeout: 2) { submit.tap() }
        XCTAssertTrue(status.waitForExistence(timeout: 8))
        field.typeText("C")
        XCTAssertEqual(field.value as? String, "C")
        capture("04-replaced-selected-draft", app: app)
    }

    @MainActor
    func testInitializedDrawerAndControlledSheet() {
        // The generated app initializes the localized shell before the first page.
        let app = XCUIApplication(bundleIdentifier: "org.tertium.generated-check")
        app.launch()
        let menu = app.buttons["Abrir menú"]
        XCTAssertTrue(menu.waitForExistence(timeout: 20))
        menu.tap()
        XCTAssertTrue(app.buttons["Inicio"].waitForExistence(timeout: 5))
        app.buttons["Cerrar menú"].tap()

        // SwiftUI dismissals notify Rust. A programmatic close must not do so.
        let show = app.buttons.matching(NSPredicate(format: "label == %@", "Show sheet")).firstMatch
        XCTAssertTrue(show.waitForExistence(timeout: 5))
        if !show.isHittable { app.swipeUp() }
        show.tap()
        let cancel = app.buttons["Cancel"]
        XCTAssertTrue(cancel.waitForExistence(timeout: 5))
        capture("sheet-open", app: app)
        cancel.tap()
        XCTAssertTrue(app.staticTexts["Dismissed"].waitForExistence(timeout: 5))
        show.tap()
        let lock = app.buttons.matching(NSPredicate(format: "label == %@", "Lock")).firstMatch
        XCTAssertTrue(lock.waitForExistence(timeout: 5))
        lock.tap()
        XCTAssertTrue(cancel.wait(for: \.isEnabled, toEqual: false, timeout: 5))
        app.buttons.matching(NSPredicate(format: "label == %@", "Save sheet")).firstMatch.tap()
        XCTAssertTrue(cancel.waitForNonExistence(timeout: 5))
        XCTAssertTrue(app.staticTexts["Sheet saved"].waitForExistence(timeout: 5))
        XCTAssertFalse(app.staticTexts["host-error"].exists)
    }

    @MainActor
    func testExternalRatingPackage() {
        // A numeric binding must cross both the generated Swift factory and typed Rust adapter.
        let app = XCUIApplication(bundleIdentifier: "org.tertium.generated-check")
        app.launch()
        let rate = app.buttons.matching(NSPredicate(format: "label == %@", "Rate")).firstMatch
        XCTAssertTrue(rate.waitForExistence(timeout: 15))
        rate.tap()
        XCTAssertTrue(app.staticTexts["Rated 4"].waitForExistence(timeout: 5))
    }

    @MainActor
    func testGeneratedConditionalSectionAndList() {
        // This app was produced by ttm from the extended starter in an external directory.
        let app = XCUIApplication(bundleIdentifier: "org.tertium.generated-check")
        app.launch()
        let row = app.staticTexts["Bound list row"]
        XCTAssertTrue(row.waitForExistence(timeout: 15))
        let tax = app.textFields.matching(NSPredicate(format: "label == %@", "Tax ID")).firstMatch
        let personal = app.buttons.matching(NSPredicate(format: "label == %@", "Personal")).firstMatch
        let business = app.buttons.matching(NSPredicate(format: "label == %@", "Business")).firstMatch
        let save = app.buttons.matching(NSPredicate(format: "label == %@", "Save mode")).firstMatch
        XCTAssertFalse(tax.exists)
        business.tap()
        XCTAssertTrue(tax.waitForExistence(timeout: 5))
        save.tap()
        XCTAssertTrue(app.staticTexts["Enter a tax ID."].waitForExistence(timeout: 5))
        tax.tap()
        tax.typeText("draft")
        let shownGap = save.frame.minY - personal.frame.maxY
        capture("04-tax-draft", app: app)
        personal.tap()
        XCTAssertTrue(tax.waitForNonExistence(timeout: 5))
        XCTAssertTrue(app.keyboards.firstMatch.waitForNonExistence(timeout: 5))
        XCTAssertLessThan(save.frame.minY - personal.frame.maxY, shownGap)
        save.tap()
        XCTAssertTrue(app.staticTexts["Personal saved."].waitForExistence(timeout: 5))
        capture("05-hidden-tax", app: app)
        business.tap()
        XCTAssertTrue(tax.waitForExistence(timeout: 5))
        XCTAssertEqual(tax.value as? String, "draft")
        save.tap()
        XCTAssertTrue(app.staticTexts["Business saved."].waitForExistence(timeout: 5))
        XCTAssertTrue(row.exists)
        XCTAssertFalse(app.staticTexts["host-error"].exists)
        capture("06-tax-restored", app: app)
    }
    #endif

    @MainActor
    private func capture(_ name: String, app: XCUIApplication) {
        // Store screenshots even when the run passes so they remain available for review.
        let attachment = XCTAttachment(screenshot: app.screenshot())
        attachment.name = name
        attachment.lifetime = .keepAlways
        add(attachment)
    }
}
