//! The AI assistant inside the editor: the person asks in words and it draws
//! in the open project, with the same tools as the MCP server (stage 1 of the
//! built-in AI plan).
//!
//! Free and without an account: it answers with the person's own key
//! (Anthropic, `OpenAI`, `OpenRouter`) or with a model on their machine
//! (Ollama). The key goes straight to the provider and never through the
//! project. Or, signed in to the project's account, on its credits
//! ([`Mode::Hosted`]): the same Messages API through the project's service,
//! which reserves the credits before each call ([`crate::hosted_account`]).
//!
//! Each request becomes one undo step, and the estimated cost shows while the
//! session runs. The telemetry (`assistant_session`) carries numbers only,
//! behind the same switch as the rest of the telemetry.

use eframe::egui::{self, RichText};
use newera_agent::anthropic::{Anthropic, HOSTED_BASE_URL};
use newera_agent::openai::{OpenAiCompatible, Preset};
use newera_agent::{Config, Effort, Event, Finish, Prices, Session, Wire};

use crate::app::NewEraApp;
use crate::assistant_run::{Done, Shared};
use crate::hosted::Trouble;
use crate::hosted_account::{Fresh, Happened};
use crate::icon;

/// Spending cap per request, when the model's price is known: it protects the
/// person's own money from a loop that does not end.
const CAP_PER_REQUEST_USD: f64 = 2.0;

/// On credits the service reserves each call's worst case before it goes out
/// and refuses what the balance does not cover: the cap above is not the
/// person's money to protect. This only keeps the session's own arithmetic
/// finite.
const HOSTED_CAP_USD: f64 = 1_000_000.0;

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
    /// The project's own credits, signed in to its account.
    Hosted,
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
            Self::Hosted => "3D New Era",
        }
    }

    /// The provider's name in the telemetry and in the kept key.
    fn provider(self) -> &'static str {
        match self {
            Self::Unset | Self::Anthropic => "anthropic",
            Self::OpenAi => "openai",
            Self::OpenRouter => "openrouter",
            Self::Ollama => "ollama",
            Self::Hosted => "newera-hosted",
        }
    }

    /// How the telemetry counts who paid: the person's key, their machine,
    /// or the project's credits.
    fn paid_by(self) -> &'static str {
        match self {
            Self::Ollama => "local",
            Self::Hosted => "hosted",
            Self::Unset | Self::Anthropic | Self::OpenAi | Self::OpenRouter => "byok",
        }
    }

    fn needs_key(self) -> bool {
        !matches!(self, Self::Ollama | Self::Unset | Self::Hosted)
    }

    /// An example model, for the empty box.
    fn model_hint(self) -> &'static str {
        match self {
            Self::Unset | Self::Anthropic | Self::Hosted => "claude-haiku-5-5",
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
}

impl Settings {
    /// The model, and the default stage 0 chose (A7) when none is typed:
    /// Haiku 5.5 passed 95% of the benchmark at about US$ 0.02 a request;
    /// Opus 5.5 passed 99% at about eight times that. On credits there is no
    /// box: "think more" alone chooses.
    fn model(&self) -> String {
        let typed = self.model.trim();
        if self.mode == Mode::Hosted || (typed.is_empty() && self.mode == Mode::Anthropic) {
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
    /// The project's account, for the credits.
    account: crate::hosted_account::Account,
    /// The credits panel is open.
    credits_open: bool,
    /// A request on credits waits for the access token to be renewed.
    queued: bool,
    /// The request sent last, to send again after a renewed session.
    last_request: String,
    /// A refused session was renewed once for this request already.
    renewed: bool,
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
        self.live.is_some() || self.queued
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
pub(crate) fn tick(app: &mut NewEraApp, ctx: &egui::Context) {
    let mode = app.settings.assistant.mode;
    let a = &mut app.assistant;
    // The balance stays fresh while it is on screen: under the title on
    // credits, in the choice of who answers, in the credits panel.
    let watching =
        a.open && (matches!(mode, Mode::Hosted | Mode::Unset) || a.choosing || a.credits_open);
    match a.account.tick(ctx, watching) {
        Some(Happened::SignedIn) => {
            app.settings.assistant.mode = Mode::Hosted;
            a.choosing = false;
        }
        Some(Happened::SignedOut) if a.queued => {
            a.queued = false;
            a.lines.push(Line::Note(
                crate::i18n::tr("A sessão terminou. Entre de novo com a sua conta.").to_owned(),
            ));
        }
        _ => {}
    }
    if a.queued && a.live.is_none() {
        send(app, ctx);
    }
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
    let mode = app.settings.assistant.mode;
    let trouble = match &done.finish {
        Finish::Error(why) if mode == Mode::Hosted => crate::hosted::trouble(why),
        _ => None,
    };
    let note = match trouble {
        Some(trouble) => hosted_note(a, trouble, steps),
        None => note,
    };
    if let Some(note) = note {
        a.lines.push(Line::Note(note));
    }
    if mode == Mode::Hosted {
        // What the request spent comes off the balance on the service.
        a.account.stale_balance();
        // The one renewal is per refusal: any other ending starts over.
        if trouble != Some(Trouble::SignIn) {
            a.renewed = false;
        }
    }
    // A finished conversation keeps the session for the next request; an error
    // starts another, because the history may have been left half done.
    a.pending = Some(Counted {
        mode: mode.paid_by(),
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

/// What to say when a request on credits was refused, and what to do about
/// it. A refused session is renewed once: when nothing had run yet, the same
/// request goes again by itself.
fn hosted_note(a: &mut Assistant, trouble: Trouble, steps: u32) -> Option<String> {
    let said = match trouble {
        Trouble::NoCredits => crate::i18n::tr(
            "Sem créditos para este pedido. Veja o saldo em Créditos, ou use a sua própria chave.",
        ),
        Trouble::Off => crate::i18n::tr(
            "O assistente hospedado está desligado agora. Use a sua própria chave enquanto isso.",
        ),
        Trouble::Cap => crate::i18n::tr(
            "O assistente hospedado chegou ao limite de hoje. Tente amanhã, ou use a sua própria chave.",
        ),
        Trouble::SignIn if !a.renewed => {
            a.renewed = true;
            a.account.expire_access();
            if steps == 0 {
                // Nothing ran: the same request goes again, as if never sent.
                if matches!(a.lines.last(), Some(Line::You(_))) {
                    a.lines.pop();
                }
                a.prompt = std::mem::take(&mut a.last_request);
                a.queued = true;
                return None;
            }
            crate::i18n::tr(
                "A sessão foi renovada no meio do pedido. Envie de novo para continuar.",
            )
        }
        Trouble::SignIn => {
            a.renewed = false;
            a.account.refused();
            a.choosing = true;
            crate::i18n::tr("A sessão terminou. Entre de novo com a sua conta.")
        }
    };
    Some(said.to_owned())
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
    // On credits, the balance under the title, and the way to the panel.
    if app.settings.assistant.mode == Mode::Hosted && app.assistant.account.signed_in() {
        ui.horizontal(|ui| {
            let balance = app.assistant.account.balance;
            let text = match balance {
                Some(b) => crate::i18n::fill("Saldo: {} créditos", &[&b.credits]),
                None => crate::i18n::tr("Saldo: …").to_owned(),
            };
            ui.label(RichText::new(text).small().color(t.ink_dim));
            if ui
                .small_button(crate::i18n::tr("Créditos"))
                .on_hover_text(crate::i18n::tr("Saldo, extrato e preços"))
                .clicked()
            {
                app.assistant.credits_open = !app.assistant.credits_open;
                if app.assistant.credits_open {
                    app.assistant.account.want_credits();
                }
            }
        });
    }
    credits_window(app, ui.ctx());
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

    // What it has cost so far, as far as it is known. On credits the balance
    // above says it, in credits.
    let a = &app.assistant;
    let cost = if app.settings.assistant.mode == Mode::Hosted {
        String::new()
    } else if a.priced || a.spent_micro > 0 {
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
            if ui.button(crate::i18n::tr("Parar")).clicked() {
                // A request still waiting for its session never goes.
                app.assistant.queued = false;
                if let Some(live) = &app.assistant.live {
                    live.lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .stop = true;
                }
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
    // On credits the model is the project's choice: Haiku, or Opus to think
    // more.
    if s.mode != Mode::Hosted {
        ui.label(crate::i18n::tr("Modelo"));
        ui.add(
            egui::TextEdit::singleline(&mut s.model)
                .hint_text(s.mode.model_hint())
                .desired_width(f32::INFINITY),
        );
    }
    if matches!(s.mode, Mode::Anthropic | Mode::Hosted) {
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

/// The third option: the project's own credits, signing in to its account
/// first.
fn credits(app: &mut NewEraApp, ui: &mut egui::Ui) {
    let t = crate::theme::of(ui.visuals());
    let ctx = ui.ctx().clone();
    ui.label(RichText::new(crate::i18n::tr("Usar créditos do 3D New Era")).strong());
    let a = &mut app.assistant;
    let s = &mut app.settings.assistant;
    if a.account.signed_in() {
        let label = format!(
            "{} — {}",
            Mode::Hosted.label(),
            crate::i18n::tr("créditos da sua conta")
        );
        if ui.radio_value(&mut s.mode, Mode::Hosted, label).changed() {
            a.key_input.clear();
            a.key_note = None;
        }
        if let Some(balance) = a.account.balance {
            ui.label(
                RichText::new(crate::i18n::fill("Saldo: {} créditos", &[&balance.credits]))
                    .small()
                    .color(t.ink_dim),
            );
            if !balance.enabled {
                ui.label(
                    RichText::new(crate::i18n::tr(
                        "O assistente hospedado está desligado agora. Use a sua própria chave enquanto isso.",
                    ))
                    .small()
                    .color(t.warn),
                );
            }
        }
        ui.horizontal(|ui| {
            if ui.button(crate::i18n::tr("Créditos")).clicked() {
                a.credits_open = true;
                a.account.want_credits();
            }
            if ui.button(crate::i18n::tr("Sair da conta")).clicked() {
                sign_out(a, s, &ctx);
            }
        });
    } else if a.account.signing_in() {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(crate::i18n::tr("Esperando a entrada no navegador…"));
        });
        if let Some(url) = &a.account.sign_in_url {
            ui.hyperlink_to(crate::i18n::tr("Abrir a página de entrada"), url);
        }
        if ui.button(crate::i18n::tr("Cancelar")).clicked() {
            a.account.cancel_sign_in();
        }
    } else {
        a.account.prepare(&ctx);
        ui.label(
            RichText::new(crate::i18n::tr(
                "O assistente sem conta em provedor: entre com a sua conta do 3D New Era e use os créditos dela. Durante o teste os créditos são concedidos; ainda não há compra.",
            ))
            .small()
            .color(t.ink_dim),
        );
        if ui
            .button(crate::i18n::tr("Usar créditos do 3D New Era — entrar"))
            .clicked()
        {
            a.account.sign_in(&ctx);
        }
    }
    if let Some(note) = &a.account.note {
        ui.label(RichText::new(note).small().color(t.warn));
    }
}

/// Forgets the account's session; the assistant goes back to the choice of
/// who answers.
fn sign_out(a: &mut Assistant, s: &mut Settings, ctx: &egui::Context) {
    a.account.sign_out(ctx);
    a.credits_open = false;
    a.queued = false;
    if s.mode == Mode::Hosted {
        s.mode = Mode::Unset;
        a.session = None;
    }
}

/// The credits panel: the balance, the statement and the price of each
/// render. Nothing is sold: during the test, credits are granted.
fn credits_window(app: &mut NewEraApp, ctx: &egui::Context) {
    if !app.assistant.credits_open {
        return;
    }
    let mut open = true;
    let a = &mut app.assistant;
    let s = &mut app.settings.assistant;
    let comma = crate::i18n::decimal_comma();
    egui::Window::new(crate::i18n::tr("Créditos"))
        .open(&mut open)
        .default_width(360.0)
        .collapsible(false)
        .show(ctx, |ui| {
            let t = crate::theme::of(ui.visuals());
            match &a.account.credits {
                None => {
                    ui.spinner();
                }
                Some(c) => {
                    ui.label(
                        RichText::new(crate::i18n::fill("{} créditos", &[&c.credits]))
                            .size(22.0)
                            .strong(),
                    );
                    ui.label(
                        RichText::new(crate::i18n::fill(
                            "Do plano: {} · De pacotes: {}",
                            &[&c.plan, &c.topup],
                        ))
                        .small()
                        .color(t.ink_dim),
                    );
                    ui.label(
                        RichText::new(crate::i18n::tr(
                            "Durante o teste os créditos são concedidos pelo 3D New Era; ainda não há compra.",
                        ))
                        .small()
                        .color(t.ink_dim),
                    );
                    if !c.ai_enabled {
                        ui.label(
                            RichText::new(crate::i18n::tr(
                                "O assistente hospedado está desligado agora. Use a sua própria chave enquanto isso.",
                            ))
                            .small()
                            .color(t.warn),
                        );
                    }
                    ui.separator();
                    ui.label(RichText::new(crate::i18n::tr("Extrato")).strong());
                    if c.statement.is_empty() {
                        ui.label(
                            RichText::new(crate::i18n::tr("Nada no extrato ainda."))
                                .color(t.ink_dim),
                        );
                    }
                    egui::ScrollArea::vertical()
                        .id_salt("credits_statement")
                        .max_height(220.0)
                        .show(ui, |ui| {
                            egui::Grid::new("credits_statement_grid")
                                .striped(true)
                                .num_columns(3)
                                .show(ui, |ui| {
                                    for e in &c.statement {
                                        let when: String =
                                            e.at.replace('T', " ").chars().take(16).collect();
                                        ui.label(RichText::new(when).small().color(t.ink_dim));
                                        ui.label(crate::hosted::what_label(&e.what));
                                        let color = if e.milli < 0 { t.ink } else { t.ok };
                                        ui.label(
                                            RichText::new(crate::hosted::milli_text(e.milli, comma))
                                                .color(color),
                                        );
                                        ui.end_row();
                                    }
                                });
                        });
                    ui.separator();
                    ui.label(RichText::new(crate::i18n::tr("Preço de cada render")).strong());
                    egui::Grid::new("credits_prices_grid")
                        .num_columns(3)
                        .show(ui, |ui| {
                            for r in &c.renders {
                                ui.label(crate::hosted::render_label(r));
                                #[allow(clippy::cast_precision_loss)]
                                let mp = format!("{:.1}", r.max_pixels as f64 / 1_000_000.0);
                                let mp = if comma { mp.replace('.', ",") } else { mp };
                                ui.label(
                                    RichText::new(crate::i18n::fill("até {} MP", &[&mp]))
                                        .small()
                                        .color(t.ink_dim),
                                );
                                ui.label(crate::i18n::fill("{} créditos", &[&r.credits]));
                                ui.end_row();
                            }
                        });
                    if !c.prices_version.is_empty() {
                        ui.label(
                            RichText::new(crate::i18n::fill(
                                "Tabela de preços de {}",
                                &[&c.prices_version],
                            ))
                            .small()
                            .color(t.ink_faint),
                        );
                    }
                }
            }
            if let Some(note) = &a.account.note {
                ui.label(RichText::new(note).small().color(t.warn));
            }
            ui.horizontal(|ui| {
                if ui.button(crate::i18n::tr("Atualizar")).clicked() {
                    a.account.want_credits();
                }
                if ui.button(crate::i18n::tr("Sair da conta")).clicked() {
                    sign_out(a, s, ctx);
                }
            });
        });
    if !open {
        app.assistant.credits_open = false;
    }
}

/// Sends the request typed in.
fn send(app: &mut NewEraApp, ctx: &egui::Context) {
    let request = app.assistant.prompt.trim().to_owned();
    // A request queued for its session comes back through here.
    app.assistant.queued = false;
    if request.is_empty() || app.assistant.live.is_some() {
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
        Mode::Hosted => {
            let a = &mut app.assistant;
            // Switched off on the service: said at once, instead of after the
            // retries a 503 gets.
            if a.account.balance.is_some_and(|b| !b.enabled) {
                a.account.stale_balance();
                a.lines.push(Line::Note(
                    crate::i18n::tr(
                        "O assistente hospedado está desligado agora. Use a sua própria chave enquanto isso.",
                    )
                    .to_owned(),
                ));
                return;
            }
            match a.account.fresh(ctx) {
                // The same request the app always sends: the service may put
                // its own system prompt in, and charges the credits.
                Fresh::Ready(token) => Box::new(Anthropic::hosted(token, HOSTED_BASE_URL)),
                Fresh::Waiting => {
                    a.queued = true;
                    ctx.request_repaint();
                    return;
                }
                Fresh::Out => {
                    a.lines.push(Line::Note(
                        crate::i18n::tr(
                            "Entre com a sua conta do 3D New Era para usar os créditos.",
                        )
                        .to_owned(),
                    ));
                    a.choosing = true;
                    return;
                }
                Fresh::Failed(why) => {
                    a.lines.push(Line::Note(crate::i18n::fill(
                        "Não foi possível renovar a sessão: {}",
                        &[&why],
                    )));
                    return;
                }
            }
        }
    };
    let cap = if s.mode == Mode::Hosted {
        HOSTED_CAP_USD
    } else {
        CAP_PER_REQUEST_USD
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
    a.last_request.clone_from(&request);
    a.lines.push(Line::You(request));
    a.prompt.clear();
    a.live = Some(crate::assistant_run::start(
        session,
        wire,
        app.document.clone(),
        ctx.clone(),
        cap,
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

    /// On credits there is no key and no model box: Haiku by default, Opus to
    /// think more, whatever was typed for another provider.
    #[test]
    fn credits_take_haiku_or_opus_and_no_key() {
        let mut s = Settings {
            mode: Mode::Hosted,
            model: "gpt-typed-for-openai".into(),
            ..Settings::default()
        };
        assert_eq!(s.model(), "claude-haiku-5-5");
        s.think_more = true;
        assert_eq!(s.model(), "claude-opus-5-5");
        assert_eq!(s.effort(), Effort::Low);
        assert!(!Mode::Hosted.needs_key());
        assert_eq!(Mode::Hosted.provider(), "newera-hosted");
        assert_eq!(Mode::Hosted.paid_by(), "hosted");
        assert_eq!(Mode::Ollama.paid_by(), "local");
        assert_eq!(Mode::Anthropic.paid_by(), "byok");
    }

    /// The wire on credits: the account's token as a bearer, never
    /// `x-api-key`, to the project's service, and named for the telemetry.
    #[test]
    fn the_hosted_wire_sends_a_bearer_and_no_key() {
        let wire = Anthropic::hosted("acc-token", HOSTED_BASE_URL);
        assert_eq!(wire.name(), Mode::Hosted.provider());
        let tools = Vec::new();
        let messages = [newera_agent::Message::user("a bedroom")];
        let request = wire.build(&newera_agent::provider::Turn {
            model: "claude-haiku-5-5",
            effort: Effort::Medium,
            max_tokens: 100,
            system: "s",
            tools: &tools,
            loading: &newera_agent::provider::ToolLoading::All,
            messages: &messages,
            clear_tool_results: false,
        });
        assert_eq!(request.url, "https://mcp.3dneweraai.com/ai/v1/messages");
        assert!(
            request
                .headers
                .contains(&("authorization".to_owned(), "Bearer acc-token".to_owned()))
        );
        assert!(request.headers.iter().all(|(h, _)| h != "x-api-key"));
        assert!(
            request
                .headers
                .iter()
                .all(|(h, _)| h != "anthropic-dangerous-direct-browser-access"),
            "the project's service is not Anthropic's API"
        );
    }

    /// A refused session on credits is renewed once and the request goes
    /// again by itself, when nothing ran; the second refusal asks to sign in.
    #[test]
    fn a_refused_session_is_renewed_once() {
        let mut a = Assistant {
            last_request: "a bedroom".into(),
            lines: vec![Line::You("a bedroom".into())],
            ..Assistant::default()
        };
        assert_eq!(hosted_note(&mut a, Trouble::SignIn, 0), None);
        assert!(a.queued && a.renewed);
        assert_eq!(a.prompt, "a bedroom");
        assert!(a.lines.is_empty(), "the request shows once, when it goes");
        let mut midway = Assistant::default();
        assert!(hosted_note(&mut midway, Trouble::SignIn, 3).is_some());
        assert!(!midway.queued, "what ran is not run twice");
        for trouble in [Trouble::NoCredits, Trouble::Off, Trouble::Cap] {
            assert!(hosted_note(&mut Assistant::default(), trouble, 0).is_some());
        }
    }
}

/// Pictures of the panel, for review. They need a GPU (lavapipe in CI), so
/// they are ignored here and run in the "Review snapshot" job.
#[cfg(test)]
mod snapshots {
    use egui_kittest::Harness;
    use newera_core::{Document, SharedDocument};

    use super::*;

    /// The panel as it was, mid-request: kept for the before-and-after.
    #[test]
    #[ignore = "renders with wgpu: the Review snapshot job runs it"]
    fn assistant_before() {
        let document = SharedDocument::new(Document::default());
        let mut h = Harness::builder()
            .with_size(egui::vec2(1280.0, 800.0))
            .with_step_dt(1.0 / 60.0)
            .with_accessibility_check(false)
            // The old panel drew "✓", which the text font lacks: tofu, as it showed.
            .allow_missing_glyphs()
            .wgpu()
            .build_eframe(move |cc| NewEraApp::new(cc, document, None));
        h.run_steps(3);
        {
            let app = h.state_mut();
            app.support_ask = false;
            app.settings.assistant.mode = Mode::Anthropic;
            let a = &mut app.assistant;
            a.open = true;
            a.lines = vec![
                Line::Note(crate::i18n::tr("Escolha um modelo antes.").to_owned()),
                Line::You("Mobilie o quarto de 4 × 5 m".into()),
                Line::Tool {
                    name: "home".into(),
                    ok: true,
                },
                Line::Tool {
                    name: "layout".into(),
                    ok: true,
                },
                Line::Tool {
                    name: "catalog".into(),
                    ok: true,
                },
                Line::Tool {
                    name: "render_plan".into(),
                    ok: true,
                },
            ];
            a.live = Some(Shared::default());
        }
        h.run_steps(5);
        h.snapshot("assistant_before");
    }
}
