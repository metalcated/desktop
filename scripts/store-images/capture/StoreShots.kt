package dev.metalcated.mirador.shots

import android.graphics.Bitmap
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.runtime.collectAsState
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import dev.metalcated.mirador.app.MiradorApp
import dev.metalcated.mirador.design.MiradorTheme
import dev.metalcated.mirador.design.ThemeColors
import dev.metalcated.mirador.model.*
import dev.metalcated.mirador.engine.*
import kotlinx.coroutines.runBlocking
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [36], qualifiers = "w400dp-h800dp-xxhdpi", application = android.app.Application::class)
class StoreShots {
    @get:Rule val rule = createComposeRule()

    private fun shot(name: String) {
        rule.waitForIdle()
        val image = rule.onAllNodes(isRoot()).let { it[it.fetchSemanticsNodes().size - 1] }.captureToImage().asAndroidBitmap()
        java.io.File("/tmp/shots").mkdirs()
        java.io.File("/tmp/shots/$name.png").outputStream().use { image.compress(Bitmap.CompressFormat.PNG, 100, it) }
    }

    private fun app(dark: Boolean = false, theme: ThemeColors = ThemeColors.Mirador, focused: Boolean = true): AppModel {
        val engine = SampleEngine()
        val model = AppModel(open = { EngineHost(engine, OAuthConfig.bundled, functions = SampleEngine.functions) }, scope = kotlinx.coroutines.CoroutineScope(kotlinx.coroutines.Dispatchers.Default))
        runBlocking { model.start() }
        rule.setContent { MiradorTheme(dark = dark, theme = theme) { MiradorApp(model) } }
        ready(model)
        if (focused) { runBlocking { model.setFocusedInbox(true) }; ready(model) }
        return model
    }

    private fun ready(model: AppModel) {
        runCatching { rule.waitUntil(10_000) { model.state.value.inboxListing?.isListed == true } }
        rule.waitForIdle()
    }

    private fun tree() = println(rule.onAllNodes(isRoot()).let { it[it.fetchSemanticsNodes().size - 1] }.printToString(40).lines().filter { "ContentDescription" in it || "Text =" in it }.joinToString("\n"))

    private fun thread(model: AppModel) {
        rule.onAllNodes(hasText("Q4 launch plan", substring = true))[0].performClick()
        Thread.sleep(400); rule.waitForIdle()
    }

    private fun calendar(model: AppModel, view: CalendarView) {
        model.showDay(java.time.LocalDate.now(), view)
        val icon = rule.onAllNodes(hasContentDescription("Calendar", substring = true))
        if (icon.fetchSemanticsNodes().isEmpty()) { tree() } else icon[0].performClick()
        Thread.sleep(600); rule.waitForIdle()
    }

    @Test fun inbox() { app(); shot("phone-inbox"); tree() }
    @Test fun inboxDark() { app(dark = true); shot("phone-inbox-dark") }
    @Test fun threadView() { val m = app(); thread(m); shot("phone-thread") }
    @Test fun threadDark() { val m = app(dark = true); thread(m); shot("phone-thread-dark") }
    @Test fun menu() { app(); rule.onAllNodes(hasText("Q4 launch plan", substring = true))[0].performTouchInput { longClick() }; shot("phone-menu") }
    @Test fun sidebar() { val m = app(); m.openPhoneSidebar(); shot("phone-sidebar") }
    private fun settings(page: String, dark: Boolean = false) {
        val engine = SampleEngine()
        val model = AppModel(open = { EngineHost(engine, OAuthConfig.bundled, functions = SampleEngine.functions) }, scope = kotlinx.coroutines.CoroutineScope(kotlinx.coroutines.Dispatchers.Default))
        runBlocking { model.start() }
        dev.metalcated.mirador.features.settings.SettingsPage.pending = dev.metalcated.mirador.features.settings.SettingsPage.atLaunch(page, SampleData.work.id, SampleData.personal.id)
        model.openSettings()
        rule.setContent { MiradorTheme(dark = dark) {
            val state = model.state.collectAsState().value
            androidx.compose.foundation.layout.Box(androidx.compose.ui.Modifier.fillMaxSize().background(MiradorTheme.colors.surfaceRaised)) {
                dev.metalcated.mirador.features.settings.SettingsNav(model, state, androidx.navigation.compose.rememberNavController()) {}
            }
        } }
        ready(model); Thread.sleep(500); rule.waitForIdle()
    }
    @Test fun appearance() { settings("appearance"); shot("phone-appearance") }
    @Test fun appearanceDark() { settings("appearance", dark = true); shot("phone-appearance-dark") }
    @Test fun privacy() { settings("privacy"); shot("phone-privacy") }
    @Test fun images() { settings("images-from"); shot("phone-images") }
    @Test fun filter() = filterForm("phone-filter")
    @Test fun filterDark() = filterForm("phone-filter-dark", dark = true)
    private fun filterForm(name: String, dark: Boolean = false) {
        val engine = SampleEngine()
        val model = AppModel(open = { EngineHost(engine, OAuthConfig.bundled, functions = SampleEngine.functions) }, scope = kotlinx.coroutines.CoroutineScope(kotlinx.coroutines.Dispatchers.Default))
        runBlocking { model.start() }
        runCatching { rule.waitUntil(8_000) { model.state.value.inboxListing?.isListed == true } }
        val row = model.state.value.inboxListing!!.threads.first { "launch" in it.subject }
        model.newFilterLike(ThreadKey(row.accountId!!, row.id))
        rule.waitUntil(8_000) { model.state.value.filterForm != null }
        rule.setContent { MiradorTheme(dark = dark) {
            val state = model.state.collectAsState().value
            androidx.compose.foundation.layout.Box(androidx.compose.ui.Modifier.fillMaxSize().background(MiradorTheme.colors.surfaceRaised)) {
                state.filterForm?.let { dev.metalcated.mirador.features.filters.FilterFormScreen(model, state, it, dev.metalcated.mirador.design.SheetLeading.Close) {} }
            }
        } }
        runCatching { rule.waitUntil(6_000) { rule.onAllNodes(hasText("match", substring = true)).fetchSemanticsNodes().size > 2 } }; rule.waitForIdle(); Thread.sleep(300); shot(name)
    }
    @Test fun sidebar2() = sidebarOpen("phone-sidebar")
    @Test fun sidebarDark() = sidebarOpen("phone-sidebar-dark", dark = true)
    private fun sidebarOpen(name: String, dark: Boolean = false) {
        app(dark = dark); val open = rule.onAllNodes(hasContentDescription("sidebar", substring = true, ignoreCase = true)); println("SIDE " + open.fetchSemanticsNodes().size); open[0].performClick(); Thread.sleep(700); shot(name)
    }
    @Test fun month() { val m = app(); calendar(m, CalendarView.Month); shot("phone-month") }
    @Test fun monthDark() { val m = app(dark = true); calendar(m, CalendarView.Month); shot("phone-month-dark") }
    @Test fun agenda() { val m = app(); calendar(m, CalendarView.Agenda); shot("phone-agenda") }
    @Test fun week() { val m = app(); calendar(m, CalendarView.Week); shot("phone-week") }
    @Test fun day() { val m = app(); calendar(m, CalendarView.Day); shot("phone-day") }
    @Test fun compose() { val m = app(); m.startCompose(); Thread.sleep(500); shot("phone-compose") }

    private fun tablet(prefix: String, dark: Boolean = false) {
        val end = if (dark) "-dark" else ""
        val m = app(dark = dark); thread(m); shot("$prefix-inbox$end")
        m.showDay(java.time.LocalDate.now(), CalendarView.Week)
        rule.onAllNodesWithText("Calendar")[0].performClick(); Thread.sleep(700); rule.waitForIdle(); shot("$prefix-week$end")
        m.showDay(java.time.LocalDate.now(), CalendarView.Month); Thread.sleep(400); rule.waitForIdle(); shot("$prefix-month$end")
    }
    private fun tabletDark(prefix: String) = tablet(prefix, dark = true)
    @Test @Config(qualifiers = "w1280dp-h720dp-land-xhdpi") fun t10() = tablet("tablet10")
    @Test @Config(qualifiers = "w1280dp-h720dp-land-xhdpi") fun t10dark() = tabletDark("tablet10")
    @Test @Config(qualifiers = "w960dp-h540dp-land-xhdpi") fun t7() = tablet("tablet7")
    @Test @Config(qualifiers = "w960dp-h540dp-land-xhdpi") fun t7dark() = tabletDark("tablet7")
    @Test @Config(qualifiers = "w1376dp-h1000dp-land-xhdpi") fun pad() = tablet("pad")
    @Test @Config(qualifiers = "w1376dp-h1000dp-land-xhdpi") fun padDark() = tabletDark("pad")
}
