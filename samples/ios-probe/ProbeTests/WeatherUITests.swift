// Exercises the generated Weather app in the Simulator against the local
// fixture server, never touching live NWS. The harness (run-generated-tests.sh)
// builds and installs the app and serves samples/weather/fixtures on a fixed port.
//
// The tests share one app container, so their order matters and XCTest runs
// them alphabetically: the write-error test must run first, while storage is
// still empty.
import XCTest

final class WeatherUITests: XCTestCase {
    /// The fixture server port. The harness and this suite share it; the test
    /// runner does not inherit the harness environment, so it is fixed.
    private let fixturePort = 4398

    /// The fixture server base URL.
    private var fixtureBase: String {
        "http://127.0.0.1:\(fixturePort)"
    }

    /// Launch the installed Weather app with the simulator seams the harness needs.
    @MainActor
    private func weather(path: String?, writeError: String? = nil) -> XCUIApplication {
        let app = XCUIApplication(bundleIdentifier: "org.tertium.weather")
        var arguments: [String] = []
        if let path {
            arguments += ["--tertium-simulator-path", path]
        }
        if let writeError {
            arguments += ["--tertium-simulator-write-error", writeError]
        }
        app.launchArguments = arguments
        // The source-base override is the simulator test seam; it is inert on
        // devices, which always use the live API.
        app.launchEnvironment = ["TERTIUM_NWS_BASE": fixtureBase]
        return app
    }

    @MainActor
    private func capture(_ name: String, app: XCUIApplication) {
        // Store screenshots even when the run passes so they remain evidence.
        let attachment = XCTAttachment(screenshot: app.screenshot())
        attachment.name = name
        attachment.lifetime = .keepAlways
        add(attachment)
    }

    // Runs first, while storage is still empty, so initialization fails.
    @MainActor
    func test01WriteErrorInjectionShowsRetry() {
        // A storage write failure during initialization leaves Home in the
        // failed state with Retry.
        let app = weather(path: "/", writeError: "quota")
        app.launch()
        let failed = app.staticTexts[
            "Saved locations could not be read. Select Retry to try again."]
        XCTAssertTrue(failed.waitForExistence(timeout: 20))
        XCTAssertTrue(app.buttons["Retry"].exists)
        capture("01-write-error", app: app)
        XCTAssertFalse(app.staticTexts["host-error"].exists)
        app.terminate()

        // Without the seam the same storage seeds the five cities.
        let recovered = weather(path: "/")
        recovered.launch()
        for city in [
            "Seattle · 47.6062, -122.3321",
            "Los Angeles · 34.0522, -118.2437",
            "Chicago · 41.8781, -87.6298",
            "New York · 40.7128, -74.006",
            "Miami · 25.7617, -80.1918",
        ] {
            XCTAssertTrue(recovered.buttons[city].waitForExistence(timeout: 20), city)
        }
        capture("02-recovered", app: recovered)
        recovered.terminate()
    }

    @MainActor
    func test02FirstLaunchDeepLinkLoadsWeatherOffline() {
        // A deep link initializes and loads the location from the fixture
        // server without any live request.
        let app = weather(path: "/locations/476062_-1223321")
        app.launch()
        let header = app.staticTexts["Seattle · 47.6062, -122.3321"]
        XCTAssertTrue(header.waitForExistence(timeout: 20))
        XCTAssertTrue(app.staticTexts["Current conditions"].waitForExistence(timeout: 15))
        XCTAssertTrue(app.staticTexts["68 °F · Mostly cloudy"].waitForExistence(timeout: 15))
        // The observation time keeps its zone visible; the minute varies.
        let observed = app.staticTexts.matching(
            NSPredicate(format: "label CONTAINS 'Station KSEA · Observed'"))
        XCTAssertTrue(observed.firstMatch.exists)
        // The forecast can finish after the observation. Wait for all 15 cards.
        let temperatures = app.staticTexts.matching(NSPredicate(format: "label CONTAINS '°F'"))
        XCTAssertTrue(temperatures.element(boundBy: 14).waitForExistence(timeout: 15))
        XCTAssertEqual(temperatures.count, 15)
        capture("03-deep-link-weather", app: app)
        XCTAssertFalse(app.staticTexts["host-error"].exists)

        // The drawer provides Home on direct entry, and the saved list is
        // intact even though the link opened a location.
        app.buttons["Open navigation"].tap()
        app.buttons["Home"].tap()
        for city in [
            "Seattle · 47.6062, -122.3321",
            "Los Angeles · 34.0522, -118.2437",
            "Chicago · 41.8781, -87.6298",
            "New York · 40.7128, -74.006",
            "Miami · 25.7617, -80.1918",
        ] {
            XCTAssertTrue(app.buttons[city].waitForExistence(timeout: 5), city)
        }
        capture("04-home-seeded", app: app)
        app.terminate()
    }

    @MainActor
    func test03SheetAndDarkModePersist() {
        // The add sheet saves a coordinate-only location, and the dark choice
        // survives a restart through the session theme.
        let app = weather(path: "/")
        app.launch()
        XCTAssertTrue(app.buttons["Add"].waitForExistence(timeout: 20))
        app.buttons["Add"].tap()
        XCTAssertTrue(app.staticTexts["Add location"].waitForExistence(timeout: 10))
        let latitude = app.textFields.matching(
            NSPredicate(format: "label == %@", "Latitude")).firstMatch
        XCTAssertTrue(latitude.waitForExistence(timeout: 5))
        latitude.tap()
        latitude.typeText("39.7392")
        let longitude = app.textFields.matching(
            NSPredicate(format: "label == %@", "Longitude")).firstMatch
        longitude.tap()
        longitude.typeText("-104.9903")
        app.buttons["Save"].tap()
        // Without a label the record shows coordinates only.
        XCTAssertTrue(app.buttons["39.7392, -104.9903"].waitForExistence(timeout: 10))
        capture("05-added-location", app: app)

        // Dark mode applies through the session and stores after the change.
        app.buttons["Open navigation"].tap()
        app.buttons["Settings"].tap()
        let dark = app.buttons["Dark mode: off"]
        XCTAssertTrue(dark.waitForExistence(timeout: 10))
        dark.tap()
        XCTAssertTrue(app.buttons["Dark mode: on"].waitForExistence(timeout: 10))
        capture("06-dark", app: app)
        app.terminate()

        // The restart restores dark mode on the Settings page.
        let restarted = weather(path: "/settings")
        restarted.launch()
        XCTAssertTrue(restarted.buttons["Dark mode: on"].waitForExistence(timeout: 20))
        capture("07-dark-restored", app: restarted)
        restarted.terminate()
    }
}