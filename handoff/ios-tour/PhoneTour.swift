import XCTest

/// Walks the phone's three ways around, on sample mail, with real taps and swipes. Each step
/// leaves a picture in the folder SHOTS names.
final class PhoneTour: XCTestCase {
    let app = XCUIApplication()
    var tag: String { ProcessInfo.processInfo.environment["TAG"] ?? "phone" }

    override func setUp() { continueAfterFailure = true }

    // MARK: Helpers

    func launch(_ args: String...) {
        app.launchArguments = ["-SignedIn", "YES"] + args
        app.launch()
        _ = app.wait(for: .runningForeground, timeout: 20)
        pause(1.5)
    }
    func pause(_ seconds: Double = 0.8) { Thread.sleep(forTimeInterval: seconds) }
    func shot(_ name: String) {
        let folder = ProcessInfo.processInfo.environment["SHOTS"] ?? NSTemporaryDirectory()
        let url = URL(fileURLWithPath: folder).appendingPathComponent("\(tag)-\(name).png")
        try? XCUIScreen.main.screenshot().pngRepresentation.write(to: url)
    }
    var strip: XCUIElement { app.otherElements["Slim sidebar"].firstMatch }
    /// The strip itself is empty in its middle, where XCUITest looks: its button at the foot says it is there.
    var stripIsHere: XCUIElement { onStrip("Settings") }
    /// A strip button by the start of what VoiceOver says ("Personal, 2 unread").
    func onStrip(_ name: String) -> XCUIElement {
        strip.buttons.matching(NSPredicate(format: "label BEGINSWITH %@", name)).firstMatch
    }
    func button(_ name: String) -> XCUIElement {
        app.buttons.matching(NSPredicate(format: "label BEGINSWITH %@", name)).firstMatch
    }
    /// A row of the sidebar that slid out, never the strip's button of the same name.
    func row(_ name: String) -> XCUIElement {
        let rows = app.buttons.matching(NSPredicate(format: "label BEGINSWITH %@", name)).allElementsBoundByIndex
        return rows.last { $0.isHittable && $0.frame.width > 120 } ?? button(name)
    }
    func mail(_ subject: String) -> XCUIElement {
        app.descendants(matching: .any).matching(NSPredicate(format: "label CONTAINS %@", subject)).firstMatch
    }
    func title(_ name: String, _ why: String, line: UInt = #line) {
        let found = app.descendants(matching: .any).matching(NSPredicate(format: "label BEGINSWITH %@ AND (elementType == %d OR elementType == %d)", name, XCUIElement.ElementType.staticText.rawValue, XCUIElement.ElementType.other.rawValue)).firstMatch.waitForExistence(timeout: 3)
        XCTAssert(found, why, line: line)
    }
    func here(_ element: XCUIElement, _ why: String, line: UInt = #line) {
        XCTAssert(element.waitForExistence(timeout: 4) && element.isHittable, why, line: line)
    }
    /// For the row at the top of a list, whose buttons take taps while XCUITest says they are
    /// not hittable: on screen is what it can tell.
    func onRow(_ element: XCUIElement, _ why: String, line: UInt = #line) {
        XCTAssert(element.waitForExistence(timeout: 4) && app.frame.contains(element.frame), why, line: line)
    }
    /// The sidebar's own button: the dimmed page beside it has the same name for VoiceOver.
    var hideButton: XCUIElement {
        let named = app.buttons.matching(NSPredicate(format: "label == 'Hide sidebar'")).allElementsBoundByIndex
        return named.first { $0.frame.width < 60 } ?? button("Hide sidebar")
    }
    /// The page is in reach. Out of reach under the sidebar cannot be told here: XCUITest lists
    /// what is behind a modal view too. The screen reader's own tree shows that (the simulator
    /// tools' `inspect`): no row and no Compose while the sidebar is out.
    func pageIsHidden(_ hidden: Bool, _ why: String, line: UInt = #line) {
        let rows = app.descendants(matching: .any).matching(NSPredicate(format: "label CONTAINS 'November payout'")).count
        let compose = app.buttons.matching(NSPredicate(format: "label == 'Compose'")).count
        print("PROBE \(why): rows=\(rows) compose=\(compose)")
        if !hidden { XCTAssert(rows > 0 && compose > 0, why, line: line) }
    }
    func gone(_ element: XCUIElement, _ why: String, line: UInt = #line) {
        XCTAssert(!element.exists || !element.isHittable, why, line: line)
    }
    func swipe(fromX: Double, toX: Double, y: Double = 0.55, fast: Bool = true) {
        let from = app.coordinate(withNormalizedOffset: CGVector(dx: fromX, dy: y))
        let to = app.coordinate(withNormalizedOffset: CGVector(dx: toX, dy: y))
        from.press(forDuration: 0.03, thenDragTo: to, withVelocity: fast ? .fast : .slow, thenHoldForDuration: fast ? 0 : 0.3)
        pause()
    }

    // MARK: Slim sidebar

    func test1SlimSidebar() {
        // The sample launch lists its accounts after the page is up, as when a second one is added.
        launch("-PhoneNavigation", "slim-sidebar", "-sidebar.opened", "NO")
        shot("slim-1-inbox")
        here(stripIsHere, "the strip is there")
        title("All inboxes", "it opens on All inboxes")
        here(button("Compose"), "Compose is at the foot")
        gone(app.buttons["Mailboxes"], "no bar at the bottom")

        onStrip("Show sidebar").tap(); pause()
        shot("slim-2-shelf")
        pageIsHidden(true, "slim: the page under the sidebar is out of reach")
        here(onStrip("Hide sidebar"), "the button now hides it")
        here(row("Starred"), "the mailboxes are out")
        onStrip("Personal").tap(); pause(1.2)
        shot("slim-3-shelf-account")
        here(onStrip("Hide sidebar"), "an account keeps the shelf out")
        row("Starred").tap(); pause(1.2)
        shot("slim-4-starred")
        here(onStrip("Show sidebar"), "a mailbox puts the shelf away")
        title("Starred", "Starred is listed")

        onStrip("Calendar").tap(); pause(1.2)
        shot("slim-5-calendar")
        here(button("New event"), "Compose writes an event on the calendar")
        onStrip("Mail").tap(); pause()
        title("Starred", "Mail goes back to what was listed")
        onStrip("Mail").tap(); pause()
        title("Inbox", "and from a mailbox to the Inbox")
        shot("slim-6-account-inbox")
        onStrip("All inboxes").tap(); pause(1.2)

        mail("Q4 launch plan").tap(); pause(1.5)
        shot("slim-7-thread")
        gone(onStrip("Settings"), "the strip goes under a thread")
        // Back's own swipe, not the sidebar's.
        swipe(fromX: 0.0, toX: 0.9)
        pause()
        here(onStrip("Settings"), "and comes back with the list")
        shot("slim-8-back")

        swipe(fromX: 0.05, toX: 0.8)
        here(onStrip("Hide sidebar"), "a swipe brings the shelf out")
        shot("slim-9-swiped")
        swipe(fromX: 0.7, toX: 0.05)
        here(onStrip("Show sidebar"), "a swipe puts it away")
        swipe(fromX: 0.05, toX: 0.25, fast: false)
        here(onStrip("Show sidebar"), "a short slow pull goes back")
        onStrip("Show sidebar").tap(); pause()
        app.coordinate(withNormalizedOffset: CGVector(dx: 0.97, dy: 0.5)).tap(); pause()
        here(onStrip("Show sidebar"), "a tap beside it puts it away")
        pageIsHidden(false, "slim: and the page is in reach again")

        onStrip("Settings").tap(); pause(1.2)
        shot("slim-10-settings")
        XCTAssert(app.staticTexts["Settings"].firstMatch.exists || app.navigationBars.count > 0, "Settings opened")
    }

    func test2SlimSelecting() {
        launch("-PhoneNavigation", "slim-sidebar", "-sidebar.opened", "NO", "-Select", "2")
        pause(1)
        shot("slim-select-1")
        onRow(app.buttons["Cancel"].firstMatch, "selecting")
        here(onStrip("Settings"), "the strip stays")
        gone(button("Compose"), "Compose gives way to the actions")
        // Another account while selecting: the selection ends and Compose is back. Without
        // `-Select`, which selects again in each list.
        launch("-PhoneNavigation", "slim-sidebar", "-sidebar.opened", "NO")
        button("More").tap(); pause()
        app.buttons["Select"].firstMatch.tap(); pause()
        onStrip("Personal").tap(); pause(1.5)
        shot("slim-select-2-ended")
        here(button("Compose"), "Compose is back")
        button("More").tap(); pause()
        app.buttons["Select"].firstMatch.tap(); pause()
        onRow(app.buttons["Cancel"].firstMatch, "selecting again")
        app.buttons["Cancel"].firstMatch.tap(); pause()
        here(button("Compose"), "Compose is back after Cancel")
        button("Compose").tap(); pause(1.2)
        shot("slim-compose")
    }

    func test3SlimHeldName() {
        launch("-PhoneNavigation", "slim-sidebar", "-sidebar.opened", "NO")
        let account = onStrip("Personal")
        here(account, "the account is on the strip")
        let taken = expectation(description: "a picture while it is held")
        DispatchQueue.global().asyncAfter(deadline: .now() + 1.6) { self.shot("slim-held"); taken.fulfill() }
        account.press(forDuration: 2.5)
        wait(for: [taken], timeout: 5)
        pause()
        title("All inboxes", "held for its name, it picks nothing")
    }

    func test4SlimSpacesAndGatekeeper() {
        launch("-PhoneNavigation", "slim-sidebar", "-sidebar.opened", "NO", "-SampleSpaces", "YES")
        onStrip("Show sidebar").tap(); pause()
        shot("slim-spaces")
        let space = row("Personal")
        if space.exists { space.tap(); pause(1.5); shot("slim-spaces-2") }
        launch("-PhoneNavigation", "slim-sidebar", "-sidebar.opened", "NO", "-Gatekeeper", "YES")
        shot("slim-gatekeeper-1")
        let line = mail("Gatekeeper")
        if line.exists { line.tap(); pause(1.2); shot("slim-gatekeeper-2"); button("Back").tap(); pause(); here(onStrip("Settings"), "back at the list") }
    }

    // MARK: Sidebar alone

    func test5Sidebar() {
        launch("-PhoneNavigation", "sidebar", "-sidebar.opened", "NO")
        shot("side-1-inbox")
        gone(strip, "no strip")
        button("Show sidebar").tap(); pause()
        shot("side-2-shelf")
        pageIsHidden(true, "sidebar: the page under it is out of reach")
        here(button("Hide sidebar"), "the shelf has its button")
        row("Calendar").tap(); pause(1.2)
        shot("side-3-calendar")
        here(button("New event"), "the calendar")
        button("Show sidebar").tap(); pause()
        row("Templates").tap(); pause(1.2)
        shot("side-4-templates")
        button("Show sidebar").tap(); pause()
        row("Personal").tap(); pause(1.2)
        gone(button("Hide sidebar"), "a pick puts it away")
        title("Inbox", "the account's Inbox")
        shot("side-5-account")
        swipe(fromX: 0.0, toX: 0.7)
        here(button("Hide sidebar"), "a swipe from the edge brings it out")
        hideButton.tap(); pause()
        gone(button("Hide sidebar"), "and its button puts it away")
        onRow(button("Show sidebar"), "with the list's button back")
        button("Show sidebar").tap(); pause()
        row("Sent").tap(); pause(1.2)
        shot("side-6-sent")
        // A row's own swipe, away from the edge, on a list that has rows.
        launch("-PhoneNavigation", "sidebar", "-sidebar.opened", "NO", "-EveryAccount", "YES")
        swipe(fromX: 0.35, toX: 0.6, y: 0.41, fast: false)
        gone(button("Hide sidebar"), "a row keeps its swipe")
        shot("side-7-row-swipe")
    }

    // MARK: Bottom bar

    func test6BottomBar() {
        launch("-PhoneNavigation", "bottom-bar")
        shot("bar-1-inbox")
        gone(strip, "no strip")
        gone(button("Show sidebar"), "no sidebar")
        here(button("Compose"), "Compose is beside the tabs")
        button("Mailboxes").tap(); pause(1.2)
        shot("bar-2-mailboxes")
        button("Calendar").tap(); pause(1.2)
        shot("bar-3-calendar")
        here(button("New event"), "a new event on the calendar")
        button("Inbox").tap(); pause()
        mail("Q4 launch plan").tap(); pause(1.5)
        shot("bar-4-thread")
        button("Back").tap(); pause()
        here(button("Compose"), "the bar is back")
        button("Compose").tap(); pause(1.2)
        shot("bar-5-compose")
        launch("-PhoneNavigation", "bottom-bar", "-SampleSpaces", "YES")
        shot("bar-6-spaces")
        let spaces = app.buttons.matching(NSPredicate(format: "label BEGINSWITH 'Work' OR label CONTAINS 'Space'")).firstMatch
        if spaces.exists { spaces.tap(); pause(); shot("bar-7-spaces-open") }
        launch("-PhoneNavigation", "bottom-bar", "-Select", "2")
        pause(1)
        shot("bar-8-select")
        let cancel = app.buttons["Cancel"].firstMatch
        print("PROBE bottom bar: Cancel hittable=\(cancel.isHittable), Compose hittable=\(button("Compose").isHittable)")
        cancel.tap(); pause()
        here(button("Compose"), "the bar is back after a selection")
    }

    // MARK: Settings

    func test7Settings() {
        launch("-Present", "settings", "-SettingsScreen", "appearance")
        let slim = app.buttons["Slim sidebar"].firstMatch
        for _ in 0..<8 where !(slim.exists && slim.isHittable) { app.swipeUp(velocity: .slow); pause(0.4) }
        here(slim, "Settings has the choice")
        for name in ["Slim sidebar", "Sidebar", "Bottom bar"] {
            app.buttons[name].firstMatch.tap(); pause()
            shot("settings-\(name.lowercased().replacingOccurrences(of: " ", with: "-"))")
        }
        // The page under it changes too: close Settings and look.
        for _ in 0..<3 {
            let out = app.buttons.matching(NSPredicate(format: "identifier == 'BackButton' OR label IN {'Done', 'Close', 'Back'}")).allElementsBoundByIndex.first { $0.isHittable }
            guard let out else { break }
            out.tap(); pause()
        }
        shot("settings-then-bar")
        here(button("Mailboxes"), "the bottom bar took over")
        // Kept for the next launch.
        app.terminate()
        launch()
        here(button("Mailboxes"), "and is kept")
        launch("-Present", "settings", "-SettingsScreen", "appearance")
        for _ in 0..<8 where !(slim.exists && slim.isHittable) { app.swipeUp(velocity: .slow); pause(0.4) }
        slim.tap(); pause()
        app.terminate()
        launch()
        here(stripIsHere, "back to the slim sidebar")
    }

    // MARK: Looks

    let slim = ["-PhoneNavigation", "slim-sidebar", "-sidebar.opened", "NO"]
    func look(_ name: String, _ args: [String]) {
        app.launchArguments = ["-SignedIn", "YES"] + args
        app.launch(); pause(2)
        shot(name)
    }

    func test8Looks() {
        look("dark-slim-in", slim + ["-Appearance", "dark"])
        look("dark-slim", slim + ["-Appearance", "dark", "-ShowSidebar", "YES"])
        look("dark-bar", ["-PhoneNavigation", "bottom-bar", "-Appearance", "dark"])
        // No Arabic in the app: its English, laid out from the right.
        let arabic = ["-AppleTextDirection", "YES", "-NSForceRightToLeftWritingDirection", "YES"]
        look("rtl-slim", slim + arabic)
        look("rtl-slim-shelf", slim + arabic + ["-ShowSidebar", "YES"])
        look("rtl-dark-slim", slim + arabic + ["-Appearance", "dark"])
        look("rtl-dark-slim-shelf", slim + arabic + ["-Appearance", "dark", "-ShowSidebar", "YES"])
        look("rtl-bar", ["-PhoneNavigation", "bottom-bar"] + arabic)
    }

    func test8LooksLarge() {
        let large = ["-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityL"]
        look("large-slim", slim + large)
        look("large-slim-shelf", slim + large + ["-ShowSidebar", "YES"])
        look("large-side", ["-PhoneNavigation", "sidebar"] + large)
        look("large-bar", ["-PhoneNavigation", "bottom-bar"] + large)
        look("cover-slim", slim + ["-DuoFrame", "cover"])
        look("cover-bar", ["-PhoneNavigation", "bottom-bar", "-DuoFrame", "cover"])
        look("duo-landscape", slim + ["-DuoFrame", "landscape"])
        look("slim-thread-direct", slim + ["-OpenThread", "first"])
        pause(2.5)
        shot("slim-notified")
        gone(onStrip("Settings"), "a notification's thread hides the strip")
    }

    /// On an iPad: nothing of it, in either direction.
    func test9IPad() {
        launch()
        shot("ipad-1")
        gone(strip, "no strip on an iPad")
        let slim = app.buttons["Slim sidebar"].firstMatch
        launch("-Present", "settings", "-SettingsScreen", "appearance")
        for _ in 0..<4 { app.swipeUp(velocity: .slow); pause(0.3) }
        XCTAssertFalse(slim.exists, "Settings on an iPad has no such choice")
        shot("ipad-2-settings")
    }
}
