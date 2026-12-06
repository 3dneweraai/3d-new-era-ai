//! The AI assistant inside the editor: the person asks in words and it draws
//! in the open project, with the same tools as the MCP server (stage 1 of the
//! built-in AI plan).
//!
//! Free and without an account: it answers with the person's own key
//! (Anthropic, `OpenAI`, `OpenRouter`) or with a model on their machine
//! (Ollama). The key goes straight to the provider and never through the
//! project. The project's own credits do not exist yet: the option shows as
//! "coming soon", with a "let me know" button that only counts how many people
//! want it.
//!
//! Each request becomes one undo step, and the estimated cost shows while the
//! session runs. The telemetry (`assistant_session`) carries numbers only,
//! behind the same switch as the rest of the telemetry.

use eframe::egui::{self, RichText};
use newera_agent::anthropic::Anthropic;
use newera_agent::openai::{OpenAiCompatible, Preset};
use newera_agent::{Config, Effort, Event, Finish, Prices, Session, Wire};

use crate::app::NewEraApp;
use crate::assistant_run::{Done, Shared};
use crate::icon;

/// Where the person says "let me know" about the credits: the account page on
/// the project's service, which asks to sign in and notes the email.
const INTEREST_URL: &str = "https://mcp.3dneweraai.com/interest/ai";

/// Spending cap per request, when the model's price is known: it protects the
/// person's own money from a loop that does not end.
const CAP_PER_REQUEST_USD: f64 = 2.0;

/// How long after it ends a session can still be "undone" before it goes to
/// the count.
const UNDO_WINDOW_SECS: u64 = 600;

/// Who answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub(crate) enum Mode {
    /// Not chosen yet.
    #[default]
    Unset,
    Anthropic,
    OpenAi,
    OpenRouter,
    /// A model running on the person's machine.
    Ollama,
}

impl Mode {
    const CHOICES: [Self; 4] = [
        Self::Anthropic,
        Self::OpenAi,
        Self::OpenRouter,
        Self::Ollama,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Unset => "",
            Self::Anthropic => "Anthropic (Claude)",
            Self::OpenAi => "OpenAI",
            Self::OpenRouter => "OpenRouter",
            Self::Ollama => "Ollama",
        }
    }

    /// The provider's name in the telemetry and in the kept key.
    fn provider(self) -> &'static str {
        match self {
            Self::Unset | Self::Anthropic => "anthropic",
            Self::OpenAi => "openai",
            Self::OpenRouter => "openrouter",
            Self::Ollama => "ollama",
        }
    }

    fn needs_key(self) -> bool {
        !matches!(self, Self::Ollama | Self::Unset)
    }

    /// An example model, for the empty box.
    fn model_hint(self) -> &'static str {
        match self {
            Self::Unset | Self::Anthropic => "claude-haiku-5-5",
            Self::OpenAi => "gpt-…",
            Self::OpenRouter => "anthropic/claude-haiku-5-5",
            Self::Ollama => "qwen3:8b",
        }
    }
}

/// What is kept between one run and the next (not the key, which has a place
/// of its own: [`crate::assistant_keys`]).
#[derive(Debug, Clone, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct Settings {
    #[serde(default)]
    mode: Mode,
    #[serde(default)]
    model: String,
    /// "Think more": Opus 5.5 instead of Haiku 5.5, when the person leaves the
    /// model blank.
    #[serde(default)]
    think_more: bool,
    /// Another address for Ollama (another port, another machine).
    #[serde(default)]
    ollama_url: String,
    /// The person already asked to hear about the credits.
    #[serde(default)]
    interest: bool,
}

impl Settings {
    /// The model, and the default stage 0 chose (A7) when none is typed:
    /// Haiku 5.5 passed 95% of the benchmark at about US$ 0.02 a request;
    /// Opus 5.5 passed 99% at about eight times that.
    fn model(&self) -> String {
        let typed = self.model.trim();
        if typed.is_empty() && self.mode == Mode::Anthropic {
            return if self.think_more {
                "claude-opus-5-5"
            } else {
                "claude-haiku-5-5"
            }
            .to_owned();
        }
        typed.to_owned()
    }

    /// Haiku at medium effort and Opus at low were the best of each in the
    /// benchmark; any other model typed by hand gets medium.
    fn effort(&self) -> Effort {
        if self.model() == "claude-opus-5-5" {
            Effort::Low
        } else {
            Effort::Medium
        }
    }
}

/// One line of the conversation, as the panel draws it.
#[derive(Debug, Clone, PartialEq)]
enum Line {
    You(String),
    Said(String),
    Tool { name: String, ok: bool },
    Note(String),
}

/// What the telemetry carries about a session, held back to learn whether the
/// person undid it all.
#[derive(Debug, Clone, PartialEq)]
struct Counted {
    mode: &'static str,
    provider: &'static str,
    model: String,
    steps: u32,
    usage: newera_agent::Usage,
    cost_micro: u64,
    result: &'static str,
    undone: bool,
    undo_depth: usize,
    variant: usize,
    since: web_time::Instant,
}

/// The panel and the conversation in progress.
#[derive(Default)]
pub(crate) struct Assistant {
    pub(crate) open: bool,
    /// Showing the choice of provider instead of the conversation.
    choosing: bool,
    key_input: String,
    key_note: Option<String>,
    prompt: String,
    lines: Vec<Line>,
    session: Option<Session>,
    /// The model of the kept session: switching models starts another
    /// conversation.
    session_model: String,
    live: Option<Shared>,
    spent_micro: u64,
    priced: bool,
    pending: Option<Counted>,
}

impl std::fmt::Debug for Assistant {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Assistant")
            .field("open", &self.open)
            .field("lines", &self.lines.len())
            .field("running", &self.live.is_some())
            .finish_non_exhaustive()
    }
}

impl Assistant {
    fn running(&self) -> bool {
        self.live.is_some()
    }
}

/// The toolbar button that opens and closes the panel.
pub(crate) fn button(app: &mut NewEraApp, ui: &mut egui::Ui) {
    let t = crate::theme::of(ui.visuals());
    let on = app.assistant.open;
    let busy = app.assistant.running();
    let ink = if busy {
        t.accent_strong
    } else if on {
        t.accent
    } else {
        t.ink
    };
    let response = ui
        .add(
            egui::Button::new(RichText::new(icon::MAGIC_WAND).size(17.0).color(ink)).fill(if on {
                t.accent_soft
            } else {
                t.raised
            }),
        )
        .on_hover_text(crate::i18n::tr(
            "Assistente de IA: peça em texto e ele desenha",
        ));
    if response.clicked() {
        app.assistant.open = !app.assistant.open;
    }
}

/// What happened since the last frame: it arrives from the session and goes
/// into the conversation, and the count goes out when it is time. Runs whether
/// the panel is open or not.
pub(crate) fn tick(app: &mut NewEraApp) {
    let a = &mut app.assistant;
    if let Some(live) = &a.live {
        let (events, done) = {
            let mut l = live
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            (std::mem::take(&mut l.events), l.done.take())
        };
        for event in events {
            match event {
                Event::Text(text) => a.lines.push(Line::Said(text.trim().to_owned())),
                Event::ToolDone { name, ok, .. } => a.lines.push(Line::Tool { name, ok }),
                Event::Call(call) => a.spent_micro += call.cost_micro,
                Event::ToolCalled { .. } => {}
            }
        }
        if let Some(done) = done {
            a.live = None;
            finished(app, done);
        }
    }
    let a = &mut app.assistant;
    if let Some(p) = &mut a.pending {
        let doc = app.document.read();
        if doc.active_variant() == p.variant && doc.undo_depth() < p.undo_depth {
            p.undone = true;
        }
        let old = p.since.elapsed().as_secs() > UNDO_WINDOW_SECS;
        drop(doc);
        if old {
            flush(a);
        }
    }
}

fn result_name(finish: &Finish) -> &'static str {
    match finish {
        Finish::Done => "done",
        Finish::Stopped => "stopped",
        Finish::StepLimit | Finish::MaxTokens => "limit",
        Finish::Refused => "refused",
        Finish::Budget => "budget",
        Finish::Error(_) => "error",
    }
}

fn finished(app: &mut NewEraApp, done: Done) {
    let a = &mut app.assistant;
    let report = done.session.report();
    // The count is per request; the session may carry the conversation before it.
    let (steps, usage, cost_micro) = done.session.this_request();
    let note = match &done.finish {
        Finish::Done => None,
        Finish::Stopped => {
            Some(crate::i18n::tr("Parado. O que já foi feito volta com um Ctrl+Z.").to_owned())
        }
        Finish::StepLimit => {
            Some(crate::i18n::tr("Parei no limite de passos deste pedido.").to_owned())
        }
        Finish::MaxTokens => {
            Some(crate::i18n::tr("A resposta passou do tamanho máximo.").to_owned())
        }
        Finish::Refused => Some(crate::i18n::tr("O provedor recusou o pedido.").to_owned()),
        Finish::Budget => {
            Some(crate::i18n::tr("Parei antes de passar do teto de gasto deste pedido.").to_owned())
        }
        Finish::Error(why) => Some(crate::i18n::fill("Erro do provedor: {}", &[why])),
    };
    if let Some(note) = note {
        a.lines.push(Line::Note(note));
    }
    // A finished conversation keeps the session for the next request; an error
    // starts another, because the history may have been left half done.
    let mode = app.settings.assistant.mode;
    a.pending = Some(Counted {
        mode: if mode == Mode::Ollama {
            "local"
        } else {
            "byok"
        },
        provider: mode.provider(),
        model: report.model.clone(),
        steps,
        usage,
        cost_micro,
        result: result_name(&done.finish),
        undone: false,
        undo_depth: done.undo_depth,
        variant: done.variant,
        since: web_time::Instant::now(),
    });
    a.priced = report.priced;
    // A call that went out and never came back may have been billed: it goes
    // into the cost shown, at its worst case. Only this request's: a kept
    // session carries the earlier ones, already counted.
    a.spent_micro += done.session.unconfirmed_this_request();
    a.session = matches!(done.finish, Finish::Done).then_some(done.session);
}

/// Sends the count held back.
fn flush(a: &mut Assistant) {
    if let Some(c) = a.pending.take() {
        count_session(&c);
    }
}

fn count_session(c: &Counted) {
    if cfg!(test) {
        return;
    }
    #[cfg(not(target_arch = "wasm32"))]
    newera_telemetry::analytics::assistant_session(
        &newera_telemetry::analytics::AssistantSession {
            mode: c.mode,
            provider: c.provider,
            model: c.model.clone(),
            steps: c.steps,
            input_tokens: c.usage.input,
            cache_read_tokens: c.usage.cache_read,
            cache_write_tokens: c.usage.cache_write,
            output_tokens: c.usage.output,
            cost_micro: c.cost_micro,
            result: c.result,
            undone: c.undone,
        },
    );
    #[cfg(target_arch = "wasm32")]
    gtag(
        "assistant_session",
        &[
            ("mode", c.mode.to_owned()),
            ("provider", c.provider.to_owned()),
            ("model", c.model.clone()),
            ("steps", c.steps.to_string()),
            ("input_tokens", c.usage.input.to_string()),
            ("cache_read_tokens", c.usage.cache_read.to_string()),
            ("cache_write_tokens", c.usage.cache_write.to_string()),
            ("output_tokens", c.usage.output.to_string()),
            ("cost_micro", c.cost_micro.to_string()),
            ("result", c.result.to_owned()),
            ("undone", if c.undone { "1" } else { "0" }.to_owned()),
        ],
    );
}

fn count_interest() {
    if cfg!(test) {
        return;
    }
    #[cfg(not(target_arch = "wasm32"))]
    newera_telemetry::analytics::hosted_interest();
    #[cfg(target_arch = "wasm32")]
    gtag("hosted_interest", &[]);
}

/// An event through the Google tag the editor's page already loads, like the
/// rest of the count on the web: without the tag (blocked, or counting
/// refused), nothing leaves.
#[cfg(target_arch = "wasm32")]
fn gtag(event: &str, params: &[(&str, String)]) {
    use wasm_bindgen::JsCast as _;
    let tag = js_sys::Reflect::get(&js_sys::global(), &"gtag".into()).ok();
    if let Some(tag) = tag.as_ref().and_then(|g| g.dyn_ref::<js_sys::Function>()) {
        let object = js_sys::Object::new();
        for (k, v) in params {
            let _ = js_sys::Reflect::set(&object, &(*k).into(), &v.as_str().into());
        }
        let _ = tag.call3(
            &wasm_bindgen::JsValue::NULL,
            &"event".into(),
            &event.into(),
            &object,
        );
    }
}

/// The panel: beside the plan on a wide screen, over everything on a narrow one.
pub(crate) fn show(app: &mut NewEraApp, ui: &mut egui::Ui, narrow: bool) {
    if !app.assistant.open {
        return;
    }
    if narrow {
        let mut open = true;
        let ctx = ui.ctx().clone();
        egui::Window::new(crate::i18n::tr("Assistente"))
            .open(&mut open)
            .default_width(320.0)
            .show(&ctx, |ui| body(app, ui));
        if !open {
            app.assistant.open = false;
        }
    } else {
        egui::Panel::right("assistant")
            .resizable(true)
            .default_size(340.0)
            .show(ui, |ui| body(app, ui));
    }
}

fn body(app: &mut NewEraApp, ui: &mut egui::Ui) {
    let t = crate::theme::of(ui.visuals());
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!(
                "{}  {}",
                icon::MAGIC_WAND,
                crate::i18n::tr("Assistente")
            ))
            .strong()
            .size(15.0),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .small_button(icon::X)
                .on_hover_text(crate::i18n::tr("Fechar"))
                .clicked()
            {
                app.assistant.open = false;
            }
            if app.settings.assistant.mode != Mode::Unset
                && ui
                    .small_button(icon::SLIDERS_HORIZONTAL)
                    .on_hover_text(crate::i18n::tr("Trocar provedor ou modelo"))
                    .clicked()
            {
                app.assistant.choosing = !app.assistant.choosing;
            }
        });
    });
    ui.separator();
    if app.settings.assistant.mode == Mode::Unset || app.assistant.choosing {
        egui::ScrollArea::vertical()
            .id_salt("assistant_setup")
            .show(ui, |ui| setup(app, ui));
        return;
    }

    // The conversation, top to bottom, scrolling to the end by itself.
    let room = (ui.available_height() - 130.0).max(80.0);
    egui::ScrollArea::vertical()
        .id_salt("assistant_chat")
        .max_height(room)
        .stick_to_bottom(true)
        .show(ui, |ui| {
            if app.assistant.lines.is_empty() {
                ui.label(
                    RichText::new(crate::i18n::tr(
                        "Peça o que quiser no projeto aberto, como um quarto de 4 × 5 m mobiliado ou uma sala mais iluminada. Cada pedido se desfaz com um Ctrl+Z.",
                    ))
                    .color(t.ink_dim),
                );
            }
            for line in &app.assistant.lines {
                match line {
                    Line::You(text) => {
                        ui.add_space(6.0);
                        ui.label(RichText::new(text).strong());
                    }
                    Line::Said(text) => {
                        ui.label(text);
                    }
                    Line::Tool { name, ok } => {
                        let (mark, color) = if *ok { ("✓", t.ok) } else { ("✗", t.warn) };
                        ui.label(RichText::new(format!("{mark} {name}")).small().color(color));
                    }
                    Line::Note(text) => {
                        ui.label(RichText::new(text).color(t.warn));
                    }
                }
            }
        });
    ui.separator();

    // What it has cost so far, as far as it is known.
    let a = &app.assistant;
    let cost = if a.priced || a.spent_micro > 0 {
        crate::i18n::fill(
            "Custo estimado desta conversa: US$ {}",
            &[&format!("{:.4}", newera_agent::pricing::usd(a.spent_micro))],
        )
    } else if a.lines.is_empty() {
        String::new()
    } else {
        crate::i18n::tr("Custo: o que o seu provedor cobrar (modelo sem preço na tabela).")
            .to_owned()
    };
    if !cost.is_empty() {
        ui.label(RichText::new(cost).small().color(t.ink_faint));
    }

    let running = app.assistant.running();
    ui.add_enabled(
        !running,
        egui::TextEdit::multiline(&mut app.assistant.prompt)
            .desired_rows(3)
            .desired_width(f32::INFINITY)
            .hint_text(crate::i18n::tr("O que fazer no projeto?")),
    );
    ui.horizontal(|ui| {
        if running {
            ui.spinner();
            if ui.button(crate::i18n::tr("Parar")).clicked()
                && let Some(live) = &app.assistant.live
            {
                live.lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .stop = true;
            }
        } else {
            let ready = !app.assistant.prompt.trim().is_empty();
            if ui
                .add_enabled(ready, egui::Button::new(crate::i18n::tr("Enviar")))
                .clicked()
            {
                send(app, ui.ctx());
            }
            if !app.assistant.lines.is_empty()
                && ui.button(crate::i18n::tr("Nova conversa")).clicked()
            {
                let a = &mut app.assistant;
                a.lines.clear();
                a.session = None;
                a.spent_micro = 0;
            }
        }
    });
}

/// The choice of who answers, the key and the "coming soon" credits.
fn setup(app: &mut NewEraApp, ui: &mut egui::Ui) {
    let t = crate::theme::of(ui.visuals());
    let s = &mut app.settings.assistant;
    ui.label(RichText::new(crate::i18n::tr("Quem responde?")).strong());
    for mode in Mode::CHOICES {
        let label = if mode == Mode::Ollama {
            format!(
                "{} — {}",
                mode.label(),
                crate::i18n::tr("modelo local, experimental")
            )
        } else {
            format!("{} — {}", mode.label(), crate::i18n::tr("sua chave"))
        };
        if ui.radio_value(&mut s.mode, mode, label).changed() {
            app.assistant.key_input.clear();
            app.assistant.key_note = None;
        }
    }
    if s.mode == Mode::Unset {
        credits(app, ui);
        return;
    }
    ui.add_space(6.0);
    ui.label(crate::i18n::tr("Modelo"));
    ui.add(
        egui::TextEdit::singleline(&mut s.model)
            .hint_text(s.mode.model_hint())
            .desired_width(f32::INFINITY),
    );
    if s.mode == Mode::Anthropic {
        ui.checkbox(
            &mut s.think_more,
            crate::i18n::tr("Pensar mais (modelo maior, custa cerca de 8 vezes mais)"),
        );
    }
    if s.mode == Mode::Ollama {
        ui.label(crate::i18n::tr("Endereço do Ollama"));
        ui.add(
            egui::TextEdit::singleline(&mut s.ollama_url)
                .hint_text(Preset::Ollama.base_url())
                .desired_width(f32::INFINITY),
        );
    }
    let mode = s.mode;
    if mode.needs_key() {
        ui.add_space(6.0);
        let saved = crate::assistant_keys::load(mode.provider()).is_some();
        ui.label(if saved {
            crate::i18n::tr("Chave guardada. Cole outra para trocar.")
        } else {
            crate::i18n::tr("Sua chave de API")
        });
        ui.add(
            egui::TextEdit::singleline(&mut app.assistant.key_input)
                .password(true)
                .desired_width(f32::INFINITY),
        );
        #[cfg(target_arch = "wasm32")]
        ui.label(
            RichText::new(crate::i18n::tr(
                "A chave fica guardada neste navegador e qualquer script desta página consegue lê-la. Use uma chave com limite de gasto no provedor.",
            ))
            .small()
            .color(t.warn),
        );
        #[cfg(not(target_arch = "wasm32"))]
        ui.label(
            RichText::new(crate::i18n::tr(
                "A chave fica no chaveiro do sistema e vai direto ao provedor: o 3D New Era nunca a vê.",
            ))
            .small()
            .color(t.ink_dim),
        );
        if saved
            && ui
                .small_button(crate::i18n::tr("Esquecer a chave"))
                .clicked()
        {
            crate::assistant_keys::forget(mode.provider());
        }
    }
    if let Some(note) = &app.assistant.key_note {
        ui.label(RichText::new(note).small().color(t.warn));
    }
    ui.add_space(6.0);
    if ui.button(crate::i18n::tr("Pronto")).clicked() {
        let key = app.assistant.key_input.trim().to_owned();
        app.assistant.key_note = None;
        if !key.is_empty() {
            match crate::assistant_keys::save(mode.provider(), &key) {
                Ok(_) => app.assistant.key_input.clear(),
                Err(why) => app.assistant.key_note = Some(why),
            }
        }
        if app.assistant.key_note.is_none() {
            app.assistant.choosing = false;
        }
    }
    ui.separator();
    credits(app, ui);
}

/// The third option, which does not exist yet: the project's own credits.
fn credits(app: &mut NewEraApp, ui: &mut egui::Ui) {
    let t = crate::theme::of(ui.visuals());
    ui.label(RichText::new(crate::i18n::tr("Usar créditos do 3D New Era")).strong());
    ui.label(
        RichText::new(crate::i18n::tr(
            "Em breve: o assistente sem conta em provedor, pagando antes só o que for usar. Nada é vendido ainda.",
        ))
        .small()
        .color(t.ink_dim),
    );
    if app.settings.assistant.interest {
        ui.label(RichText::new(crate::i18n::tr("Anotado. Avisamos quando existir.")).color(t.ok));
    } else if ui.button(crate::i18n::tr("Me avise")).clicked() {
        app.settings.assistant.interest = true;
        count_interest();
        ui.ctx().open_url(egui::OpenUrl::new_tab(INTEREST_URL));
    }
}

/// Sends the request typed in.
fn send(app: &mut NewEraApp, ctx: &egui::Context) {
    let request = app.assistant.prompt.trim().to_owned();
    if request.is_empty() || app.assistant.running() {
        return;
    }
    // The previous session goes to the count before the next one starts.
    flush(&mut app.assistant);
    let s = app.settings.assistant.clone();
    let model = s.model();
    if model.is_empty() {
        app.assistant.lines.push(Line::Note(
            crate::i18n::tr("Escolha um modelo antes.").to_owned(),
        ));
        app.assistant.choosing = true;
        return;
    }
    let wire: Box<dyn Wire + Send> = match s.mode {
        Mode::Unset => {
            app.assistant.choosing = true;
            return;
        }
        Mode::Anthropic | Mode::OpenAi | Mode::OpenRouter => {
            let Some(key) = crate::assistant_keys::load(s.mode.provider()) else {
                app.assistant.lines.push(Line::Note(
                    crate::i18n::tr("Falta a chave de API.").to_owned(),
                ));
                app.assistant.choosing = true;
                return;
            };
            match s.mode {
                Mode::Anthropic => {
                    let wire = Anthropic::new(key, None);
                    #[cfg(target_arch = "wasm32")]
                    let wire = wire.from_browser();
                    Box::new(wire)
                }
                Mode::OpenAi => Box::new(OpenAiCompatible::new(Preset::OpenAi, Some(key), None)),
                _ => Box::new(OpenAiCompatible::new(Preset::OpenRouter, Some(key), None)),
            }
        }
        Mode::Ollama => Box::new(OpenAiCompatible::new(
            Preset::Ollama,
            None,
            Some(s.ollama_url.clone()),
        )),
    };
    let prices = Prices::embedded();
    let a = &mut app.assistant;
    let session = match a.session.take() {
        Some(mut session) if a.session_model == model => {
            session.follow_up(&request);
            session
        }
        _ => {
            let config = Config::new(&model, s.effort());
            // With a known price (the Anthropic models the table has) the
            // session has a bill and a cap; the others run with no estimated
            // cost.
            match Session::new(config.clone(), &prices, &request) {
                Ok(session) => session,
                Err(_) => Session::unpriced(config, &prices, &request),
            }
        }
    };
    a.session_model = model;
    a.lines.push(Line::You(request));
    a.prompt.clear();
    a.live = Some(crate::assistant_run::start(
        session,
        wire,
        app.document.clone(),
        ctx.clone(),
        CAP_PER_REQUEST_USD,
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_ending_has_a_name_the_count_accepts() {
        for (finish, name) in [
            (Finish::Done, "done"),
            (Finish::Stopped, "stopped"),
            (Finish::StepLimit, "limit"),
            (Finish::MaxTokens, "limit"),
            (Finish::Refused, "refused"),
            (Finish::Budget, "budget"),
            (Finish::Error("x".into()), "error"),
        ] {
            assert_eq!(result_name(&finish), name);
        }
    }

    /// With no model typed in, Anthropic uses the default; the others need one.
    #[test]
    fn the_default_model_is_only_for_anthropic() {
        let mut s = Settings {
            mode: Mode::Anthropic,
            ..Settings::default()
        };
        assert_eq!(s.model(), "claude-haiku-5-5");
        assert_eq!(s.effort(), Effort::Medium);
        s.think_more = true;
        assert_eq!(s.model(), "claude-opus-5-5");
        assert_eq!(s.effort(), Effort::Low);
        s.mode = Mode::Ollama;
        assert_eq!(s.model(), "");
        assert!(!Mode::Ollama.needs_key() && Mode::OpenRouter.needs_key());
    }
}
