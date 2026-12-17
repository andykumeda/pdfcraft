//! PdfCraft's small host adapter for the reusable Craft assistant.

use craft_assistant_ui::assistant::{Action, State};
use serde_json::{Value, json};

use crate::PdfCraftApp;

#[cfg(not(target_arch = "wasm32"))]
mod host;
#[cfg(not(target_arch = "wasm32"))]
mod native;
#[cfg(not(target_arch = "wasm32"))]
mod remote;

pub struct Assistant {
    pub open: bool,
    pub widget: State,
    pub enabled: bool,
    /// The window's context, kept by [`poll`]: turns and settings work wake it.
    pub(crate) ctx: Option<egui::Context>,
    /// A file chooser of the panel is open; its answer is still to come.
    #[cfg(not(target_arch = "wasm32"))]
    choosing: bool,
    #[cfg(not(target_arch = "wasm32"))]
    native: native::Native,
    #[cfg(not(target_arch = "wasm32"))]
    remote: remote::Remote,
    #[cfg(not(target_arch = "wasm32"))]
    mcp: pdfcraft_automation::mcp::McpServer,
}

#[cfg(not(target_arch = "wasm32"))]
impl Assistant {
    pub(crate) fn can_restart_for_update(&self) -> bool {
        !self.choosing
            && if self.remote.enabled {
                self.remote.can_restart_for_update(self.widget.busy, self.widget.settings.busy)
            } else {
                !self.widget.busy && !self.widget.settings.busy && !self.native.has_active_work()
            }
    }
}

impl Drop for Assistant {
    fn drop(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        self.native.cancel();
        #[cfg(not(target_arch = "wasm32"))]
        self.remote.cancel();
    }
}

impl PdfCraftApp {
    /// Configure the same automation roots/path policies used by an external MCP connection.
    /// Set this before starting assistant turns; the default matches unconfined external MCP.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn set_assistant_automation(&mut self, automation: pdfcraft_automation::Automation) {
        self.assistant.mcp = pdfcraft_automation::mcp::McpServer::new(automation);
    }

    /// Attaches the independently installed assistant and leaves app updates to ArtCraft Launcher.
    /// Desktop entry points call this once before startup update checks.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn enable_shared_assistant(&mut self) {
        self.assistant.native.cancel();
        self.assistant.remote.enabled = true;
        self.assistant.enabled = true;
        self.assistant.widget.available = true;
        // ArtCraft Launcher installs this build: a standard release must not replace it.
        self.leave_updates_to_the_launcher();
    }
}

pub(crate) fn owns_keyboard(app: &PdfCraftApp) -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    {
        app.assistant.remote.enabled && app.assistant.remote.owns_keyboard()
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = app;
        false
    }
}

pub fn commands() -> Vec<Value> {
    vec![
        json!({"id":"ui.assistant","label":"Assistant","location":"View › Assistant","params":"value?: bool","enabled":true}),
        json!({"id":"ui.assistant.send","label":"Send assistant prompt","location":"Agents","params":"text: string; files?: array of exact paths","enabled":cfg!(not(target_arch="wasm32"))}),
        json!({"id":"ui.assistant.newChat","label":"New assistant chat","location":"Agents","params":"{}","enabled":cfg!(not(target_arch="wasm32"))}),
        json!({"id":"ui.assistant.stop","label":"Stop assistant","location":"Agents","params":"{}","enabled":true}),
        json!({"id":"ui.assistant.status","label":"Assistant status","location":"Agents","params":"{}","enabled":true}),
        json!({"id":"ui.assistant.updateCheck","label":"Check shared assistant updates","location":"Agents","params":"{}","enabled":cfg!(not(target_arch="wasm32"))}),
        json!({"id":"ui.assistant.updateInstall","label":"Install offered shared assistant update","location":"Agents","params":"{}","enabled":cfg!(not(target_arch="wasm32"))}),
        json!({"id":"ui.assistant.updateStatus","label":"Shared assistant update status","location":"Agents","params":"{}","enabled":cfg!(not(target_arch="wasm32"))}),
        json!({"id":"ui.assistant.reloadComponent","label":"Reload shared assistant component","location":"Agents","params":"{}","enabled":cfg!(not(target_arch="wasm32"))}),
    ]
}

pub(crate) fn command(app: &mut PdfCraftApp, id: &str, params: &Value) -> Option<Result<Value, String>> {
    if !id.starts_with("ui.assistant") {
        return None;
    }
    if matches!(id, "ui.assistant.updateCheck" | "ui.assistant.updateInstall" | "ui.assistant.updateStatus" | "ui.assistant.reloadComponent") {
        if !params.as_object().is_some_and(serde_json::Map::is_empty) {
            return Some(Err("This assistant service command takes an empty parameter object.".into()));
        }
        #[cfg(not(target_arch = "wasm32"))]
        return Some(remote::service_command(app, id));
        #[cfg(target_arch = "wasm32")]
        return Some(Err("The shared assistant is available in the desktop app.".into()));
    }
    let result = match id {
        "ui.assistant" => {
            app.assistant.open = params.get("value").and_then(Value::as_bool).unwrap_or(!app.assistant.open);
            ensure_loaded(app);
            Ok(json!({"open":app.assistant.open}))
        }
        "ui.assistant.send" => {
            let Some(text) = params.get("text").and_then(Value::as_str).filter(|s| !s.trim().is_empty()) else {
                return Some(Err("give a nonempty text prompt".into()));
            };
            if let Some(files) = params.get("files") {
                let Some(files) = files.as_array().filter(|files| files.len() <= 32) else {
                    return Some(Err("files must contain at most 32 exact file paths".into()));
                };
                let Some(files) = files.iter().map(|v| v.as_str().map(str::to_owned)).collect::<Option<Vec<_>>>() else {
                    return Some(Err("file paths must be strings".into()));
                };
                app.assistant.widget.authorized_files = files;
            }
            app.assistant.open = true;
            action(app, Action::Send(text.into())).map(|()| json!({"started":true}))
        }
        "ui.assistant.newChat" => action(app, Action::NewChat).map(|()| json!({"started":true})),
        "ui.assistant.stop" => action(app, Action::Stop).map(|()| json!({"stopped":true})),
        "ui.assistant.status" => Ok(
            json!({"open":app.assistant.open,"busy":app.assistant.widget.busy,"available":app.assistant.enabled,"settingsBusy":app.assistant.widget.settings.busy,"chatId":app.assistant.widget.active_chat,"model":app.assistant.widget.chat_route,"chatModel":app.assistant.widget.chat_route,"controlModel":app.assistant.widget.chat_route,"status":app.assistant.widget.status,"error":app.assistant.widget.error}),
        ),
        _ => Err("unknown assistant command".into()),
    };
    Some(result)
}

pub fn pane(app: &mut PdfCraftApp, ui: &mut egui::Ui) {
    #[cfg(not(target_arch = "wasm32"))]
    if app.assistant.remote.enabled {
        remote::show(app, ui, false);
        return;
    }
    ensure_loaded(app);
    if !app.assistant.widget.busy {
        app.assistant.widget.target_label =
            app.active_ids().and_then(|(_, id)| app.session.get(id)).map(|doc| doc.name.clone()).unwrap_or_else(|| "No active PDF".into());
    }
    #[cfg(not(target_arch = "wasm32"))]
    if app.assistant.widget.settings_open {
        configuration(app, ui);
    }
    let id = egui::Id::unique("assistant");
    let actions = craft_assistant_ui::assistant::show(ui, id, &mut app.assistant.widget, |text| tl!(text).into());
    apply_actions(app, actions);
}

/// The height of the assistant's settings on their Preferences page, which scrolls; longer settings scroll inside it.
const SETTINGS_HEIGHT: f32 = 480.0;

/// The framework runs a page once to measure it and once to show it, under the same ids. The settings handle input and
/// talk to their helper as they draw, so they run only to be shown; the measure gets their height.
pub fn settings(app: &mut PdfCraftApp, ui: &mut egui::Ui) {
    let size = egui::vec2(ui.available_width(), SETTINGS_HEIGHT);
    if ui.is_sizing_pass() {
        ui.allocate_space(size);
        return;
    }
    let room = egui::Rect::from_min_size(ui.available_rect_before_wrap().min, size);
    ui.scope_builder(egui::UiBuilder::new().max_rect(room), |ui| settings_body(app, ui));
}

fn settings_body(app: &mut PdfCraftApp, ui: &mut egui::Ui) {
    #[cfg(not(target_arch = "wasm32"))]
    if app.assistant.remote.enabled {
        remote::show(app, ui, true);
        return;
    }
    ensure_loaded(app);
    if !app.assistant.enabled {
        ui.label(tl!("The assistant is available in the desktop app."));
        return;
    }
    let id = egui::Id::unique("assistant_settings");
    let actions = egui::ScrollArea::vertical()
        .show(ui, |ui| {
            let actions = craft_assistant_ui::assistant::settings(ui, id, &mut app.assistant.widget.settings, |text| tl!(text).into());
            #[cfg(not(target_arch = "wasm32"))]
            configuration(app, ui);
            actions
        })
        .inner;
    apply_actions(app, actions);
}

#[cfg(not(target_arch = "wasm32"))]
fn configuration(app: &PdfCraftApp, ui: &mut egui::Ui) {
    if let Some(id) = &app.assistant.widget.settings.app_id
        && let Ok(choice) = craft_ai_native::resolve_choice(&app.assistant.widget.settings.store, id)
    {
        let endpoint =
            choice.connection.endpoint.as_deref().map(|endpoint| endpoint.split(['?', '#']).next().unwrap_or("")).unwrap_or("No HTTP endpoint");
        ui.label(format!("Effective provider: {} · Model: {}", choice.connection.provider, choice.model));
        ui.label(format!("Endpoint: {endpoint}"));
    }
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(config) = native::effective_config(app) {
        ui.label(format!(
            "Context budget: {} bytes · Response limit: {} bytes · Tool rounds: {}",
            config.max_context_bytes, config.max_response_bytes, config.max_rounds
        ));
        ui.label("Runtime limits: Craft/ai/runtime.json (CRAFT_AI_CONFIG_DIR overrides the root).");
    }
}

/// Asks for files to add to the prompt. Every chosen file is added; one that cannot be is reported.
#[cfg(not(target_arch = "wasm32"))]
fn choose_files(app: &mut PdfCraftApp) -> Result<(), String> {
    if app.assistant.choosing || app.picks_pending() {
        return Err("Finish the open file chooser first.".into());
    }
    app.assistant.choosing = true;
    app.pick_file(craft::host::PickRequest::open_many("assistant"), None, |app, _, picked| files_chosen(app, &picked));
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn files_chosen(app: &mut PdfCraftApp, picked: &craft::host::Picked) {
    app.assistant.choosing = false;
    let craft::host::Picked::Paths(paths) = picked else { return };
    for path in paths {
        if let Err(error) = action(app, Action::AddFile(path.to_string_lossy().into_owned())) {
            app.assistant.widget.error = Some(error);
        }
    }
}

fn apply_actions(app: &mut PdfCraftApp, actions: Vec<Action>) {
    for requested in actions {
        if let Err(error) = action(app, requested) {
            app.assistant.widget.error = Some(error.clone());
            app.assistant.widget.settings.error = Some(error);
        }
    }
}

fn ensure_loaded(app: &mut PdfCraftApp) {
    #[cfg(not(target_arch = "wasm32"))]
    if app.assistant.remote.enabled {
        remote::ensure_loaded(app);
        return;
    }
    #[cfg(not(target_arch = "wasm32"))]
    native::ensure_loaded(app);
    #[cfg(target_arch = "wasm32")]
    let _ = app;
}

fn action(app: &mut PdfCraftApp, action: Action) -> Result<(), String> {
    #[cfg(not(target_arch = "wasm32"))]
    if app.assistant.remote.enabled {
        return remote::action(app, action);
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        native::action(app, action)
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = (app, action);
        Err("The assistant is available in the desktop app.".into())
    }
}

pub(crate) fn poll(app: &mut PdfCraftApp, ctx: &egui::Context) {
    app.assistant.ctx = Some(ctx.clone());
    #[cfg(not(target_arch = "wasm32"))]
    if app.assistant.remote.enabled {
        remote::poll(app, ctx);
        return;
    }
    #[cfg(not(target_arch = "wasm32"))]
    native::poll(app, ctx);
    #[cfg(target_arch = "wasm32")]
    let _ = (app, ctx);
}

impl Default for Assistant {
    fn default() -> Self {
        Self {
            open: false,
            widget: State::default(),
            enabled: cfg!(not(target_arch = "wasm32")),
            ctx: None,
            #[cfg(not(target_arch = "wasm32"))]
            choosing: false,
            #[cfg(not(target_arch = "wasm32"))]
            native: native::Native::default(),
            #[cfg(not(target_arch = "wasm32"))]
            remote: remote::Remote::default(),
            #[cfg(not(target_arch = "wasm32"))]
            mcp: pdfcraft_automation::mcp::McpServer::new(pdfcraft_automation::Automation::new()),
        }
    }
}

pub(crate) fn panel(app: &mut PdfCraftApp, ui: &mut egui::Ui) {
    // Preferences ▸ Assistant shows the same helper's settings: one place at a time.
    if app.assistant.open && !app.assistant_settings_shown() {
        egui::Panel::right("assistant_panel").default_size(360.0).size_range(280.0..=600.0).resizable(true).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading(tl!("Assistant"));
                if ui.button(tl!("Close")).clicked() {
                    app.assistant.open = false;
                }
            });
            ui.small(tl!("Edits use normal Undo. Undo cannot reverse a saved file on disk."));
            pane(app, ui);
        });
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use egui_kittest::{Harness, kittest::Queryable as _};
    /// The picked files all reach the prompt, and a cancelled chooser leaves nothing pending.
    #[test]
    fn every_chosen_file_is_added_and_a_cancelled_chooser_frees_the_next() {
        use craft::host::Picked;
        let dir = std::env::temp_dir();
        let paths: Vec<_> = ["assistant-one.txt", "assistant-two.txt"].iter().map(|name| dir.join(name)).collect();
        let mut app = PdfCraftApp::for_unit_tests();
        native::enable_without_profile(&mut app);
        app.assistant.choosing = true;
        assert!(!app.assistant.can_restart_for_update(), "an open chooser holds an update");
        files_chosen(&mut app, &Picked::Cancelled);
        assert!(app.assistant.can_restart_for_update());
        assert!(app.assistant.widget.authorized_files.is_empty());
        files_chosen(&mut app, &Picked::Paths(paths.clone()));
        assert_eq!(app.assistant.widget.authorized_files.len(), paths.len(), "{:?}", app.assistant.widget.error);
    }
    #[test]
    fn panel_has_one_shared_settings_control_and_opens_its_editor() {
        let mut app = PdfCraftApp::for_unit_tests();
        native::enable_without_profile(&mut app);
        app.assistant.open = true;
        let mut fonts = false;
        let mut harness = Harness::builder().with_size(egui::vec2(1000.0, 700.0)).build_ui_state(
            move |ui, app: &mut PdfCraftApp| {
                if !fonts {
                    PdfCraftApp::install_runtime(ui.ctx());
                    fonts = true;
                    return;
                }
                panel(app, ui);
            },
            app,
        );
        harness.run();
        assert_eq!(harness.query_all_by_label("Settings").count(), 1);
        harness.get_by_label("Settings").click();
        harness.run();
        assert!(harness.state().assistant.widget.settings_open);
        assert_eq!(harness.query_all_by_label("Settings").count(), 1);
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod shared_component_commands {
    use super::*;
    #[test]
    fn update_controls_require_activation_and_report_status_without_starting_a_helper() {
        let mut app = PdfCraftApp::for_unit_tests();
        for id in ["ui.assistant.updateCheck", "ui.assistant.updateInstall", "ui.assistant.reloadComponent"] {
            assert!(command(&mut app, id, &json!({})).unwrap().is_err());
        }
        app.enable_shared_assistant();
        assert!(app.assistant.remote.enabled);
        assert!(command(&mut app, "ui.assistant.updateStatus", &json!({})).unwrap().is_ok());
        assert!(command(&mut app, "ui.assistant.updateStatus", &json!({"source":"untrusted"})).unwrap().is_err());
        assert!(command(&mut app, "ui.assistant.updateCheck", &json!({})).unwrap().unwrap_err().contains("active app window"));
    }
}
