use anyhow::Result;
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use crossterm::{
    event::{
        self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind, KeyModifiers,
        MouseButton, MouseEventKind,
    },
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use futures::StreamExt;
use ratatui::{
    backend::CrosstermBackend,
    buffer::Buffer,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Gauge, List, ListItem, Paragraph, Wrap},
    Frame, Terminal,
};
use serde_json::json;
use std::io::{self, Write};
use std::process::{Command, Stdio};
use std::sync::Arc;
use tokio::sync::mpsc;
use tui_input::backend::crossterm::EventHandler;
use tui_input::Input;

use crate::api::mess::{fetch_weekly_menu, WeeklyMenu};
use crate::api::{NewtonClient, SupabaseClient};
use crate::config::{AppSettings, Config};
use crate::domain::attendance::{fetch_attendance_report, AttendanceReport};
use crate::domain::mess::{resolve_day_menu, today_day_name, DAYS_OF_WEEK};
use crate::domain::quiz::{
    fetch_quiz_dashboard, run_submission_batch, LazySubmitSettings, PendingQuiz, QuizDashboard,
    QuizProgress, QuizSubmitEvent, SubmissionControl,
};
use crate::generated_specs::{ATTENDANCE_TARGET_PRESETS, THEME_DARK};
use crate::mcp::protocol::ToolContent;
use crate::setup::{update_mcp_config_file, verify_auth_token};
use crate::tools::pending_assignments;

fn rgb(c: (u8, u8, u8)) -> Color {
    Color::Rgb(c.0, c.1, c.2)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveTab {
    Mess = 0,
    Attendance = 1,
    Quizzes = 2,
    Assignments = 3,
    Settings = 4,
}

impl ActiveTab {
    const ALL: [Self; 5] = [
        Self::Mess,
        Self::Attendance,
        Self::Quizzes,
        Self::Assignments,
        Self::Settings,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Mess => "1 Mess",
            Self::Attendance => "2 Attendance",
            Self::Quizzes => "3 Quizzes",
            Self::Assignments => "4 Assignments",
            Self::Settings => "5 Settings",
        }
    }

    fn from_index(idx: usize) -> Self {
        match idx % 5 {
            0 => Self::Mess,
            1 => Self::Attendance,
            2 => Self::Quizzes,
            3 => Self::Assignments,
            _ => Self::Settings,
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum ClickAction {
    SwitchTab(ActiveTab),
    SelectDay(usize),
    PrevDay,
    NextDay,
    SelectTarget(usize),
    SelectRow(usize),
    ScrollUp,
    ScrollDown,
    Refresh,
    EditToken,
    Quit,
}

enum BgMsg {
    MessLoaded(Result<WeeklyMenu, String>),
    AttendanceLoaded(Result<AttendanceReport, String>),
    QuizzesLoaded(Result<QuizDashboard, String>),
    QuizSubmit(QuizSubmitEvent),
    AssignmentsLoaded(Result<Vec<serde_json::Value>, String>),
    TokenVerified(Result<String, String>),
}

struct AppState {
    tab: ActiveTab,
    day_idx: usize,
    target_idx: usize,
    mess: Option<WeeklyMenu>,
    mess_err: Option<String>,
    attendance: Option<AttendanceReport>,
    attendance_err: Option<String>,
    quizzes: Option<QuizDashboard>,
    quizzes_err: Option<String>,
    quiz_ctrl: Option<SubmissionControl>,
    quiz_status: String,
    quiz_progress: Option<QuizProgress>,
    submitted_hashes: std::collections::HashSet<String>,
    quiz_row_hashes: Vec<String>,
    assignments: Option<Vec<serde_json::Value>>,
    assignments_err: Option<String>,
    scroll: usize,
    selected_row: usize,
    editing_token: bool,
    token_input: Input,
    status_msg: Option<String>,
    config: Arc<Config>,
    settings: AppSettings,
    hitboxes: Vec<(Rect, ClickAction)>,
    drag_start: Option<(u16, u16)>,
    drag_end: Option<(u16, u16)>,
    is_dragging: bool,
    last_buffer: Option<Buffer>,
}

impl AppState {
    fn new(config: Arc<Config>, settings: AppSettings) -> Self {
        let today = today_day_name();
        let day_idx = DAYS_OF_WEEK.iter().position(|&d| d == today).unwrap_or(0);
        let target_idx = ATTENDANCE_TARGET_PRESETS
            .iter()
            .position(|&t| (t - settings.attendance_target).abs() < 0.01)
            .unwrap_or(0);

        Self {
            tab: ActiveTab::Mess,
            day_idx,
            target_idx,
            mess: None,
            mess_err: None,
            attendance: None,
            attendance_err: None,
            quizzes: None,
            quizzes_err: None,
            quiz_ctrl: None,
            quiz_status: "idle".to_string(),
            quiz_progress: None,
            submitted_hashes: std::collections::HashSet::new(),
            quiz_row_hashes: Vec::new(),
            assignments: None,
            assignments_err: None,
            scroll: 0,
            selected_row: 0,
            editing_token: false,
            token_input: Input::default(),
            status_msg: Some("Loading campus data...".to_string()),
            config,
            settings,
            hitboxes: Vec::new(),
            drag_start: None,
            drag_end: None,
            is_dragging: false,
            last_buffer: None,
        }
    }

    fn current_target(&self) -> f64 {
        ATTENDANCE_TARGET_PRESETS
            .get(self.target_idx)
            .copied()
            .unwrap_or(0.75)
    }

    fn clear_selection(&mut self) {
        self.drag_start = None;
        self.drag_end = None;
        self.is_dragging = false;
    }

    fn normalized_selection(&self) -> Option<((u16, u16), (u16, u16))> {
        let (s, e) = (self.drag_start?, self.drag_end?);
        if s == e {
            return None;
        }
        if (s.1, s.0) <= (e.1, e.0) {
            Some((s, e))
        } else {
            Some((e, s))
        }
    }
}

pub async fn run(config: Arc<Config>, settings: AppSettings) -> Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let orig_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen, DisableMouseCapture);
        orig_hook(info);
    }));

    let res = run_loop(&mut terminal, config, settings).await;

    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;

    res
}

fn spawn_fetches(
    tx: mpsc::UnboundedSender<BgMsg>,
    config: Arc<Config>,
    _settings: AppSettings,
    target: f64,
) {
    let tx_mess = tx.clone();
    tokio::spawn(async move {
        let res = fetch_weekly_menu(None, false)
            .await
            .map_err(|e| e.to_string());
        let _ = tx_mess.send(BgMsg::MessLoaded(res));
    });

    if !config.auth_token.is_empty() {
        let tx_att = tx.clone();
        let cfg_att = config.clone();
        tokio::spawn(async move {
            let res = match NewtonClient::new(cfg_att) {
                Ok(c) => fetch_attendance_report(&c, Some(target), None)
                    .await
                    .map_err(|e| e.to_string()),
                Err(e) => Err(e.to_string()),
            };
            let _ = tx_att.send(BgMsg::AttendanceLoaded(res));
        });

        let tx_quiz = tx.clone();
        let cfg_quiz = config.clone();
        tokio::spawn(async move {
            let res = async {
                let nc = NewtonClient::new(cfg_quiz.clone())?;
                let sc = SupabaseClient::new(cfg_quiz)?;
                fetch_quiz_dashboard(&nc, &sc).await
            }
            .await
            .map_err(|e| e.to_string());
            let _ = tx_quiz.send(BgMsg::QuizzesLoaded(res));
        });

        let tx_assn = tx;
        let cfg_assn = config;
        tokio::spawn(async move {
            let res = async {
                let nc = Arc::new(NewtonClient::new(cfg_assn)?);
                let out = pending_assignments::execute(&nc, json!({})).await;
                let text = out
                    .content
                    .first()
                    .map(|c| match c {
                        ToolContent::Text { text } => text.as_str(),
                    })
                    .unwrap_or("{}");
                if out.is_error {
                    anyhow::bail!("{}", text);
                }
                let val: serde_json::Value = serde_json::from_str(text)?;
                let arr = val
                    .get("assignments")
                    .and_then(|v| v.as_array())
                    .cloned()
                    .unwrap_or_default();
                Ok::<_, anyhow::Error>(arr)
            }
            .await
            .map_err(|e| e.to_string());
            let _ = tx_assn.send(BgMsg::AssignmentsLoaded(res));
        });
    } else {
        let _ = tx.send(BgMsg::AttendanceLoaded(Err(
            "No auth token configured. Go to Settings to add your token.".to_string(),
        )));
        let _ = tx.send(BgMsg::QuizzesLoaded(Err(
            "No auth token configured. Go to Settings to add your token.".to_string(),
        )));
        let _ = tx.send(BgMsg::AssignmentsLoaded(Err(
            "No auth token configured. Go to Settings to add your token.".to_string(),
        )));
    }
}

fn copy_to_clipboard(text: &str) {
    if text.is_empty() {
        return;
    }
    // OSC 52 universal terminal clipboard
    let b64 = BASE64.encode(text.as_bytes());
    let osc = format!("\x1b]52;c;{}\x07", b64);
    let _ = io::stdout().write_all(osc.as_bytes());
    let _ = io::stdout().flush();

    // Native macOS pbcopy (or Linux wl-copy / xclip)
    #[cfg(target_os = "macos")]
    {
        if let Ok(mut child) = Command::new("pbcopy").stdin(Stdio::piped()).spawn() {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(text.as_bytes());
            }
            let _ = child.wait();
        }
    }
    #[cfg(target_os = "linux")]
    {
        let cmd = Command::new("wl-copy")
            .stdin(Stdio::piped())
            .spawn()
            .or_else(|_| {
                Command::new("xclip")
                    .args(["-selection", "clipboard"])
                    .stdin(Stdio::piped())
                    .spawn()
            });
        if let Ok(mut child) = cmd {
            if let Some(mut stdin) = child.stdin.take() {
                let _ = stdin.write_all(text.as_bytes());
            }
            let _ = child.wait();
        }
    }
}

fn extract_selected_text(buf: &Buffer, start: (u16, u16), end: (u16, u16)) -> String {
    let area = buf.area;
    let mut lines = Vec::new();
    for y in start.1..=end.1.min(area.bottom().saturating_sub(1)) {
        let x_start = if y == start.1 { start.0 } else { area.left() };
        let x_end = if y == end.1 {
            end.0.min(area.right().saturating_sub(1))
        } else {
            area.right().saturating_sub(1)
        };
        if x_start > x_end {
            continue;
        }
        let mut row = String::new();
        for x in x_start..=x_end {
            if let Some(cell) = buf.cell((x, y)) {
                row.push_str(cell.symbol());
            }
        }
        lines.push(row.trim_end().to_string());
    }
    lines.join("\n").trim().to_string()
}

fn apply_selection_highlight(buf: &mut Buffer, start: (u16, u16), end: (u16, u16)) {
    let area = buf.area;
    let sel_bg = Color::Rgb(48, 92, 160);
    let sel_fg = Color::White;
    for y in start.1..=end.1.min(area.bottom().saturating_sub(1)) {
        let x_start = if y == start.1 { start.0 } else { area.left() };
        let x_end = if y == end.1 {
            end.0.min(area.right().saturating_sub(1))
        } else {
            area.right().saturating_sub(1)
        };
        for x in x_start..=x_end {
            if let Some(cell) = buf.cell_mut((x, y)) {
                cell.set_bg(sel_bg).set_fg(sel_fg);
            }
        }
    }
}

fn handle_click_action(
    action: ClickAction,
    state: &mut AppState,
    tx: &mpsc::UnboundedSender<BgMsg>,
) -> bool {
    match action {
        ClickAction::SwitchTab(tab) => {
            state.tab = tab;
            state.scroll = 0;
            state.selected_row = 0;
            state.editing_token = false;
        }
        ClickAction::SelectDay(idx) => {
            if idx < DAYS_OF_WEEK.len() {
                state.day_idx = idx;
            }
        }
        ClickAction::PrevDay => {
            state.day_idx = (state.day_idx + DAYS_OF_WEEK.len() - 1) % DAYS_OF_WEEK.len();
        }
        ClickAction::NextDay => {
            state.day_idx = (state.day_idx + 1) % DAYS_OF_WEEK.len();
        }
        ClickAction::SelectTarget(idx) => {
            if idx < ATTENDANCE_TARGET_PRESETS.len() {
                state.target_idx = idx;
                state.status_msg = Some(format!(
                    "Target set to {:.0}%",
                    state.current_target() * 100.0
                ));
                spawn_fetches(
                    tx.clone(),
                    state.config.clone(),
                    state.settings.clone(),
                    state.current_target(),
                );
            }
        }
        ClickAction::SelectRow(row) => {
            state.selected_row = row;
        }
        ClickAction::ScrollUp => {
            state.scroll = state.scroll.saturating_sub(1);
        }
        ClickAction::ScrollDown => {
            state.scroll = state.scroll.saturating_add(1);
        }
        ClickAction::Refresh => {
            state.status_msg = Some("Refreshing campus data...".to_string());
            spawn_fetches(
                tx.clone(),
                state.config.clone(),
                state.settings.clone(),
                state.current_target(),
            );
        }
        ClickAction::EditToken => {
            state.tab = ActiveTab::Settings;
            state.editing_token = true;
        }
        ClickAction::Quit => return true,
    }
    false
}

fn handle_quiz_event(state: &mut AppState, ev: QuizSubmitEvent) {
    match ev {
        QuizSubmitEvent::Progress(p) => {
            state.quiz_status = if p.is_paused { "paused" } else { "running" }.to_string();
            state.quiz_progress = Some(p);
        }
        QuizSubmitEvent::QuizFinished {
            hash,
            title,
            ok,
            error,
        } => {
            if ok {
                state.submitted_hashes.insert(hash);
                state.status_msg = Some(format!("Submitted \"{}\"", title));
            } else if let Some(e) = error {
                state.status_msg = Some(format!("\"{}\" failed: {}", title, e));
            }
        }
        QuizSubmitEvent::BatchFinished {
            submitted,
            total,
            stopped,
        } => {
            state.quiz_status = if stopped { "stopped" } else { "completed" }.to_string();
            state.quiz_progress = None;
            state.quiz_ctrl = None;
            state.status_msg = Some(if stopped {
                format!("Submission stopped ({} submitted)", submitted)
            } else {
                format!("Batch complete: {}/{} quizzes submitted", submitted, total)
            });
        }
    }
}

fn spawn_quiz_submission(
    state: &mut AppState,
    tx: &mpsc::UnboundedSender<BgMsg>,
    quizzes: Vec<PendingQuiz>,
) {
    if quizzes.is_empty() {
        state.status_msg = Some("No submittable quizzes selected.".to_string());
        return;
    }
    if state.quiz_ctrl.is_some() {
        state.status_msg = Some("A submission is already running.".to_string());
        return;
    }

    let ctrl = SubmissionControl::new();
    state.quiz_ctrl = Some(ctrl.clone());
    state.quiz_status = "running".to_string();
    state.quiz_progress = None;
    state.status_msg = Some(format!("Submitting {} quiz(es)...", quizzes.len()));

    let lazy = LazySubmitSettings {
        enabled: state.settings.lazy_submit_enabled,
        base_delay_sec: state.settings.lazy_base_delay_sec,
        entropy_sec: state.settings.lazy_max_jitter_sec,
    };
    let cfg = state.config.clone();
    let tx_q = tx.clone();

    tokio::spawn(async move {
        let res = async {
            let nc = NewtonClient::new(cfg.clone())?;
            let sc = SupabaseClient::new(cfg)?;
            let tx_events = tx_q.clone();
            let on_event = move |ev: QuizSubmitEvent| {
                let _ = tx_events.send(BgMsg::QuizSubmit(ev));
            };
            run_submission_batch(&nc, &sc, quizzes, lazy, ctrl, &on_event).await;
            Ok::<_, anyhow::Error>(())
        }
        .await;
        if res.is_err() {
            let _ = tx_q.send(BgMsg::QuizSubmit(QuizSubmitEvent::BatchFinished {
                submitted: 0,
                total: 0,
                stopped: true,
            }));
        }
    });
}

fn quiz_row_lookup<'a>(dashboard: &'a QuizDashboard, hash: &str) -> Option<&'a PendingQuiz> {
    dashboard
        .groups
        .iter()
        .flat_map(|g| g.quizzes.iter())
        .find(|q| q.clean_hash() == hash || q.hash == hash)
}

fn open_quiz_url(url: &str) {
    #[cfg(target_os = "macos")]
    let mut cmd = {
        let mut c = Command::new("open");
        c.arg(url);
        c
    };
    #[cfg(target_os = "linux")]
    let mut cmd = {
        let mut c = Command::new("xdg-open");
        c.arg(url);
        c
    };
    #[cfg(target_os = "windows")]
    let mut cmd = {
        let mut c = Command::new("cmd");
        c.args(["/c", "start", "", url]);
        c
    };
    let _ = cmd.stdin(Stdio::null()).stdout(Stdio::null()).spawn();
}

async fn run_loop(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    config: Arc<Config>,
    settings: AppSettings,
) -> Result<()> {
    let (tx, mut rx) = mpsc::unbounded_channel::<BgMsg>();
    let mut state = AppState::new(config.clone(), settings.clone());
    spawn_fetches(tx.clone(), config, settings, state.current_target());

    let mut events = event::EventStream::new();

    loop {
        terminal.draw(|f| {
            draw_ui(f, &mut state);
            let buf_clone = f.buffer_mut().clone();
            state.last_buffer = Some(buf_clone);
            if let Some((s, e)) = state.normalized_selection() {
                apply_selection_highlight(f.buffer_mut(), s, e);
            }
        })?;

        tokio::select! {
            Some(msg) = rx.recv() => {
                match msg {
                    BgMsg::MessLoaded(Ok(m)) => {
                        state.mess = Some(m);
                        state.mess_err = None;
                        state.status_msg = Some("Ready".to_string());
                    }
                    BgMsg::MessLoaded(Err(e)) => state.mess_err = Some(e),
                    BgMsg::AttendanceLoaded(Ok(a)) => {
                        state.attendance = Some(a);
                        state.attendance_err = None;
                    }
                    BgMsg::AttendanceLoaded(Err(e)) => state.attendance_err = Some(e),
                    BgMsg::QuizzesLoaded(Ok(q)) => {
                        state.quizzes = Some(q);
                        state.quizzes_err = None;
                    }
                    BgMsg::QuizzesLoaded(Err(e)) => state.quizzes_err = Some(e),
                    BgMsg::QuizSubmit(ev) => handle_quiz_event(&mut state, ev),
                    BgMsg::AssignmentsLoaded(Ok(a)) => {
                        state.assignments = Some(a);
                        state.assignments_err = None;
                    }
                    BgMsg::AssignmentsLoaded(Err(e)) => state.assignments_err = Some(e),
                    BgMsg::TokenVerified(Ok(tok)) => {
                        state.status_msg = Some("Token verified and saved!".to_string());
                        let mut new_cfg = (*state.config).clone();
                        new_cfg.auth_token = tok;
                        state.config = Arc::new(new_cfg);
                        spawn_fetches(tx.clone(), state.config.clone(), state.settings.clone(), state.current_target());
                    }
                    BgMsg::TokenVerified(Err(e)) => {
                        state.status_msg = Some(format!("Token verification failed: {}", e));
                    }
                }
            }
            Some(Ok(ev)) = events.next() => {
                match ev {
                    Event::Mouse(mouse) => {
                        match mouse.kind {
                            MouseEventKind::Down(MouseButton::Left) => {
                                state.drag_start = Some((mouse.column, mouse.row));
                                state.drag_end = Some((mouse.column, mouse.row));
                                state.is_dragging = true;
                            }
                            MouseEventKind::Drag(MouseButton::Left) => {
                                if state.is_dragging {
                                    state.drag_end = Some((mouse.column, mouse.row));
                                }
                            }
                            MouseEventKind::Up(MouseButton::Left) => {
                                let was_drag = state.is_dragging
                                    && state.drag_start.is_some()
                                    && state.drag_start != state.drag_end;
                                state.is_dragging = false;

                                if was_drag {
                                    if let (Some((s, e)), Some(buf)) =
                                        (state.normalized_selection(), state.last_buffer.as_ref())
                                    {
                                        let copied = extract_selected_text(buf, s, e);
                                        if !copied.is_empty() {
                                            let len = copied.chars().count();
                                            copy_to_clipboard(&copied);
                                            state.status_msg =
                                                Some(format!("Copied {} chars to clipboard", len));
                                        }
                                    }
                                } else {
                                    state.clear_selection();
                                    let col = mouse.column;
                                    let row = mouse.row;
                                    let matched = state
                                        .hitboxes
                                        .iter()
                                        .rev()
                                        .find(|(rect, _)| {
                                            col >= rect.x
                                                && col < rect.x + rect.width
                                                && row >= rect.y
                                                && row < rect.y + rect.height
                                        })
                                        .map(|(_, action)| *action);
                                    if let Some(action) = matched {
                                        if handle_click_action(action, &mut state, &tx) {
                                            return Ok(());
                                        }
                                    }
                                }
                            }
                            MouseEventKind::ScrollUp => {
                                state.scroll = state.scroll.saturating_sub(1);
                            }
                            MouseEventKind::ScrollDown => {
                                state.scroll = state.scroll.saturating_add(1);
                            }
                            _ => {}
                        }
                    }
                    Event::Key(key) => {
                        if key.kind != KeyEventKind::Press {
                            continue;
                        }
                        if state.editing_token {
                            match key.code {
                                KeyCode::Esc => {
                                    state.editing_token = false;
                                    state.token_input.reset();
                                }
                                KeyCode::Enter => {
                                    let raw = state.token_input.value().trim().to_string();
                                    state.editing_token = false;
                                    state.token_input.reset();
                                    if !raw.is_empty() {
                                        state.status_msg = Some("Verifying token...".to_string());
                                        let tx_tok = tx.clone();
                                        let lms_url = state.config.lms_base_url.clone();
                                        tokio::spawn(async move {
                                            let res = match verify_auth_token(&raw, &lms_url).await {
                                                Ok(_) => {
                                                    let bin = std::env::current_exe()
                                                        .map(|p| p.to_string_lossy().to_string())
                                                        .unwrap_or_else(|_| "newnewton".to_string());
                                                    if let Ok(home) = std::env::var("HOME") {
                                                        let path = std::path::PathBuf::from(home).join(".cursor/mcp.json");
                                                        let _ = update_mcp_config_file(&path, &raw, &bin);
                                                    }
                                                    Ok(raw)
                                                }
                                                Err(e) => Err(e.to_string()),
                                            };
                                            let _ = tx_tok.send(BgMsg::TokenVerified(res));
                                        });
                                    }
                                }
                                _ => {
                                    state.token_input.handle_event(&Event::Key(key));
                                }
                            }
                            continue;
                        }

                        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
                            if let Some((s, e)) = state.normalized_selection() {
                                if let Some(buf) = state.last_buffer.as_ref() {
                                    let copied = extract_selected_text(buf, s, e);
                                    if !copied.is_empty() {
                                        copy_to_clipboard(&copied);
                                        state.status_msg = Some("Copied selection!".to_string());
                                        state.clear_selection();
                                        continue;
                                    }
                                }
                            }
                            return Ok(());
                        }

                        state.clear_selection();

                        match key.code {
                            KeyCode::Char('q') | KeyCode::Esc => return Ok(()),
                            KeyCode::Tab => {
                                state.tab = ActiveTab::from_index(state.tab as usize + 1);
                                state.scroll = 0;
                                state.selected_row = 0;
                            }
                            KeyCode::BackTab => {
                                state.tab = ActiveTab::from_index((state.tab as usize + 4) % 5);
                                state.scroll = 0;
                                state.selected_row = 0;
                            }
                            KeyCode::Char('1') => { state.tab = ActiveTab::Mess; state.scroll = 0; }
                            KeyCode::Char('2') => { state.tab = ActiveTab::Attendance; state.scroll = 0; }
                            KeyCode::Char('3') => { state.tab = ActiveTab::Quizzes; state.scroll = 0; }
                            KeyCode::Char('4') => { state.tab = ActiveTab::Assignments; state.scroll = 0; }
                            KeyCode::Char('5') => { state.tab = ActiveTab::Settings; state.scroll = 0; }
                            KeyCode::Left | KeyCode::Char('h') if state.tab == ActiveTab::Mess => {
                                state.day_idx = (state.day_idx + DAYS_OF_WEEK.len() - 1) % DAYS_OF_WEEK.len();
                            }
                            KeyCode::Right | KeyCode::Char('l') if state.tab == ActiveTab::Mess => {
                                state.day_idx = (state.day_idx + 1) % DAYS_OF_WEEK.len();
                            }
                            KeyCode::Char('t') if state.tab == ActiveTab::Attendance => {
                                state.target_idx = (state.target_idx + 1) % ATTENDANCE_TARGET_PRESETS.len();
                                state.status_msg = Some(format!("Target set to {:.0}%", state.current_target() * 100.0));
                                spawn_fetches(tx.clone(), state.config.clone(), state.settings.clone(), state.current_target());
                            }
                            KeyCode::Char('i') if state.tab == ActiveTab::Settings => {
                                state.editing_token = true;
                            }
                            // ---- Quizzes tab: submit & lazy-submit controls ----
                            KeyCode::Enter | KeyCode::Char('s')
                                if state.tab == ActiveTab::Quizzes =>
                            {
                                if state.quiz_ctrl.is_none() {
                                    let picked = state
                                        .quiz_row_hashes
                                        .get(state.selected_row)
                                        .cloned()
                                        .and_then(|h| {
                                            state
                                                .quizzes
                                                .as_ref()
                                                .and_then(|d| quiz_row_lookup(d, &h))
                                                .cloned()
                                        });
                                    match picked {
                                        Some(q) if q.has_answers_in_db => {
                                            spawn_quiz_submission(&mut state, &tx, vec![q]);
                                        }
                                        Some(_) => {
                                            state.status_msg = Some(
                                                "No verified answers for this quiz — press o to open it in the LMS."
                                                    .to_string(),
                                            );
                                        }
                                        None => {}
                                    }
                                }
                            }
                            KeyCode::Char('S') if state.tab == ActiveTab::Quizzes => {
                                if state.quiz_ctrl.is_none() {
                                    let solvable: Vec<PendingQuiz> = state
                                        .quizzes
                                        .as_ref()
                                        .map(|d| {
                                            d.solvable_quizzes()
                                                .into_iter()
                                                .cloned()
                                                .collect()
                                        })
                                        .unwrap_or_default();
                                    if solvable.is_empty() {
                                        state.status_msg = Some(
                                            "No quizzes with verified answers to submit."
                                                .to_string(),
                                        );
                                    } else {
                                        spawn_quiz_submission(&mut state, &tx, solvable);
                                    }
                                }
                            }
                            KeyCode::Char('o') if state.tab == ActiveTab::Quizzes => {
                                let url = state
                                    .quiz_row_hashes
                                    .get(state.selected_row)
                                    .cloned()
                                    .and_then(|h| {
                                        state
                                            .quizzes
                                            .as_ref()
                                            .and_then(|d| quiz_row_lookup(d, &h))
                                            .map(|q| q.lms_url())
                                    });
                                if let Some(u) = url {
                                    open_quiz_url(&u);
                                }
                            }
                            KeyCode::Char('l') if state.tab == ActiveTab::Quizzes => {
                                state.settings.lazy_submit_enabled =
                                    !state.settings.lazy_submit_enabled;
                                let _ = state.settings.save();
                                state.status_msg = Some(format!(
                                    "Lazy Submit {}",
                                    if state.settings.lazy_submit_enabled {
                                        "enabled"
                                    } else {
                                        "disabled"
                                    }
                                ));
                            }
                            KeyCode::Char('-') | KeyCode::Char('=')
                                if state.tab == ActiveTab::Quizzes =>
                            {
                                let delta = if key.code == KeyCode::Char('-') {
                                    -5.0
                                } else {
                                    5.0
                                };
                                state.settings.lazy_base_delay_sec = (state
                                    .settings
                                    .lazy_base_delay_sec
                                    + delta)
                                    .clamp(0.0, 600.0);
                                if state.settings.lazy_max_jitter_sec
                                    > state.settings.lazy_base_delay_sec
                                {
                                    state.settings.lazy_max_jitter_sec =
                                        state.settings.lazy_base_delay_sec;
                                }
                                let _ = state.settings.save();
                            }
                            KeyCode::Char(',') | KeyCode::Char('.')
                                if state.tab == ActiveTab::Quizzes =>
                            {
                                let delta = if key.code == KeyCode::Char(',') {
                                    -5.0
                                } else {
                                    5.0
                                };
                                state.settings.lazy_max_jitter_sec = (state
                                    .settings
                                    .lazy_max_jitter_sec
                                    + delta)
                                    .clamp(0.0, state.settings.lazy_base_delay_sec);
                                let _ = state.settings.save();
                            }
                            KeyCode::Char('p') if state.tab == ActiveTab::Quizzes => {
                                if let Some(ctrl) = &state.quiz_ctrl {
                                    ctrl.toggle_pause();
                                    state.quiz_status = if ctrl.is_paused() {
                                        "paused".to_string()
                                    } else {
                                        "running".to_string()
                                    };
                                }
                            }
                            KeyCode::Char('f') if state.tab == ActiveTab::Quizzes => {
                                if let Some(ctrl) = &state.quiz_ctrl {
                                    ctrl.fast_forward();
                                    state.status_msg =
                                        Some("Fast-forwarding — skipping remaining delays.".to_string());
                                }
                            }
                            KeyCode::Char('x') if state.tab == ActiveTab::Quizzes => {
                                if let Some(ctrl) = &state.quiz_ctrl {
                                    ctrl.stop();
                                    state.status_msg =
                                        Some("Stopping submission...".to_string());
                                }
                            }
                            KeyCode::Down | KeyCode::Char('j')
                                if state.tab == ActiveTab::Quizzes =>
                            {
                                let n = state.quiz_row_hashes.len();
                                if n > 0 {
                                    state.selected_row =
                                        (state.selected_row + 1).min(n - 1);
                                }
                            }
                            KeyCode::Up | KeyCode::Char('k')
                                if state.tab == ActiveTab::Quizzes =>
                            {
                                state.selected_row = state.selected_row.saturating_sub(1);
                            }
                            KeyCode::Char('r') => {
                                state.status_msg = Some("Refreshing campus data...".to_string());
                                spawn_fetches(tx.clone(), state.config.clone(), state.settings.clone(), state.current_target());
                            }
                            KeyCode::Down | KeyCode::Char('j') => state.scroll = state.scroll.saturating_add(1),
                            KeyCode::Up | KeyCode::Char('k') => state.scroll = state.scroll.saturating_sub(1),
                            _ => {}
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}

fn draw_ui(f: &mut Frame, state: &mut AppState) {
    state.hitboxes.clear();

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(0),
            Constraint::Length(3),
        ])
        .split(f.area());

    draw_header(f, chunks[0], state);

    match state.tab {
        ActiveTab::Mess => draw_mess_tab(f, chunks[1], state),
        ActiveTab::Attendance => draw_attendance_tab(f, chunks[1], state),
        ActiveTab::Quizzes => draw_quizzes_tab(f, chunks[1], state),
        ActiveTab::Assignments => draw_assignments_tab(f, chunks[1], state),
        ActiveTab::Settings => draw_settings_tab(f, chunks[1], state),
    }

    draw_footer(f, chunks[2], state);
}

fn draw_header(f: &mut Frame, area: Rect, state: &mut AppState) {
    let border_color = rgb(THEME_DARK.border);
    let brand_color = rgb(THEME_DARK.brand_primary);
    let text_primary = rgb(THEME_DARK.text_primary);
    let text_muted = rgb(THEME_DARK.text_muted);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(border_color))
        .title(Span::styled(
            " newNewton ",
            Style::default()
                .fg(brand_color)
                .add_modifier(Modifier::BOLD),
        ));
    let inner = block.inner(area);
    f.render_widget(block, area);

    let compact = inner.width < 90;
    let quit_label = if compact { " ✕ " } else { " ✕ Quit " };
    let refresh_label = if compact { " ⟳ " } else { " ⟳ Refresh " };
    let quit_w = quit_label.chars().count() as u16;
    let refresh_w = refresh_label.chars().count() as u16;
    let reserved_right = quit_w + refresh_w + 3;

    let mut x = inner.x + 1;
    for tab in ActiveTab::ALL {
        let label = format!(" {} ", tab.label());
        let w = label.chars().count() as u16;
        if x + w > inner.right().saturating_sub(reserved_right) {
            break;
        }
        let pill_rect = Rect::new(x, inner.y, w, 1);
        let is_selected = state.tab == tab;
        let style = if is_selected {
            Style::default()
                .bg(brand_color)
                .fg(Color::Black)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(text_muted)
        };
        f.render_widget(Paragraph::new(Span::styled(label, style)), pill_rect);
        state
            .hitboxes
            .push((pill_rect, ClickAction::SwitchTab(tab)));
        x += w + 1;
    }

    if inner.width > quit_w + refresh_w + 4 {
        let quit_rect = Rect::new(inner.right() - quit_w - 1, inner.y, quit_w, 1);
        let refresh_rect = Rect::new(quit_rect.x - refresh_w - 1, inner.y, refresh_w, 1);

        f.render_widget(
            Paragraph::new(Span::styled(
                refresh_label,
                Style::default()
                    .bg(rgb(THEME_DARK.bg_card))
                    .fg(text_primary),
            )),
            refresh_rect,
        );
        state.hitboxes.push((refresh_rect, ClickAction::Refresh));

        f.render_widget(
            Paragraph::new(Span::styled(
                quit_label,
                Style::default()
                    .bg(rgb(THEME_DARK.bg_card))
                    .fg(rgb(THEME_DARK.danger)),
            )),
            quit_rect,
        );
        state.hitboxes.push((quit_rect, ClickAction::Quit));
    }
}

fn draw_footer(f: &mut Frame, area: Rect, state: &mut AppState) {
    let border_color = rgb(THEME_DARK.border);
    let text_muted = rgb(THEME_DARK.text_muted);
    let success_color = rgb(THEME_DARK.success);
    let brand_hover = rgb(THEME_DARK.brand_hover);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(border_color));
    let inner = block.inner(area);
    f.render_widget(block, area);

    let status = state.status_msg.as_deref().unwrap_or("Ready");
    let status_span = Span::styled(
        format!(" ● {} ", status),
        Style::default().fg(success_color),
    );

    let hint_full = match state.tab {
        ActiveTab::Mess => "Click tabs/days • Drag to select & copy • r: Refresh • q: Quit",
        ActiveTab::Attendance => {
            "Click targets (75/80/85%) • Scroll/Drag to copy • r: Refresh • q: Quit"
        }
        ActiveTab::Settings => "Click [Edit Token] or press i • Drag to copy • q: Quit",
        ActiveTab::Quizzes => {
            "j/k select • s submit • S all • o open • l lazy • p/f/x controls • r: Refresh • q: Quit"
        }
        _ => "Click rows/tabs • Scroll/Drag to copy • r: Refresh • q: Quit",
    };

    // Size the hint column to its content; truncate with an ellipsis when the
    // terminal is too narrow, always reserving room for the status message.
    let status_min = 12u16;
    let right_max = inner.width.saturating_sub(status_min + 4);
    let hint_w = hint_full.chars().count() as u16;
    let right_len = (hint_w + 3).min(right_max);
    let hint: String = if hint_w <= right_max {
        hint_full.to_string()
    } else {
        let keep = right_len.saturating_sub(4) as usize;
        format!("{}…", hint_full.chars().take(keep).collect::<String>())
    };

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Min(status_min), Constraint::Length(right_len)])
        .split(inner);

    f.render_widget(Paragraph::new(Line::from(status_span)), cols[0]);
    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(hint, Style::default().fg(text_muted)),
            Span::styled("  ", Style::default().fg(brand_hover)),
        ])),
        cols[1],
    );
}

fn draw_mess_tab(f: &mut Frame, area: Rect, state: &mut AppState) {
    let border_color = rgb(THEME_DARK.border);
    let brand_color = rgb(THEME_DARK.brand_primary);
    let success_color = rgb(THEME_DARK.success);
    let text_muted = rgb(THEME_DARK.text_muted);

    let outer = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(0)])
        .split(area);

    // Clickable day selector bar
    let day_block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(border_color))
        .title(Span::styled(
            " Day Selector ",
            Style::default()
                .fg(brand_color)
                .add_modifier(Modifier::BOLD),
        ));
    let day_inner = day_block.inner(outer[0]);
    f.render_widget(day_block, outer[0]);

    let mut x = day_inner.x + 1;
    let prev_lbl = " ◀ ";
    let prev_rect = Rect::new(x, day_inner.y, 3, 1);
    f.render_widget(
        Paragraph::new(Span::styled(
            prev_lbl,
            Style::default()
                .bg(rgb(THEME_DARK.bg_card))
                .fg(rgb(THEME_DARK.text_primary)),
        )),
        prev_rect,
    );
    state.hitboxes.push((prev_rect, ClickAction::PrevDay));
    x += 4;

    for (i, day) in DAYS_OF_WEEK.iter().enumerate() {
        let short = &day[..3];
        let lbl = format!(" {} ", short);
        let w = lbl.chars().count() as u16;
        if x + w + 4 >= day_inner.right() {
            break;
        }
        let rect = Rect::new(x, day_inner.y, w, 1);
        let is_active = i == state.day_idx;
        let style = if is_active {
            Style::default()
                .bg(brand_color)
                .fg(Color::Black)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(text_muted)
        };
        f.render_widget(Paragraph::new(Span::styled(lbl, style)), rect);
        state.hitboxes.push((rect, ClickAction::SelectDay(i)));
        x += w + 1;
    }

    let next_lbl = " ▶ ";
    if x + 3 <= day_inner.right() {
        let next_rect = Rect::new(x, day_inner.y, 3, 1);
        f.render_widget(
            Paragraph::new(Span::styled(
                next_lbl,
                Style::default()
                    .bg(rgb(THEME_DARK.bg_card))
                    .fg(rgb(THEME_DARK.text_primary)),
            )),
            next_rect,
        );
        state.hitboxes.push((next_rect, ClickAction::NextDay));
    }

    if let Some(err) = &state.mess_err {
        let p = Paragraph::new(format!("Error loading mess menu: {}", err))
            .style(Style::default().fg(rgb(THEME_DARK.danger)))
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_type(BorderType::Rounded)
                    .title(" Mess Menu "),
            );
        f.render_widget(p, outer[1]);
        return;
    }

    let Some(weekly) = &state.mess else {
        let p = Paragraph::new("Loading mess menu from campus...")
            .style(Style::default().fg(text_muted))
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_type(BorderType::Rounded)
                    .title(" Mess Menu "),
            );
        f.render_widget(p, outer[1]);
        return;
    };

    let day_name = DAYS_OF_WEEK[state.day_idx];
    let view = resolve_day_menu(weekly, Some(day_name));

    // Responsive meal card layout, recomputed every frame so it tracks
    // terminal resizes live:
    //   wide  (>= 4 × ~30 cols) → 4 cards in a single horizontal row
    //   tall  (>= ~7 rows/card) → 4 cards stacked vertically
    //   else                   → 2x2 grid fallback
    let content = outer[1];
    let quarter = Constraint::Percentage(25);
    let card_areas: Vec<Rect> = if content.width >= 120 {
        Layout::default()
            .direction(Direction::Horizontal)
            .constraints([quarter, quarter, quarter, quarter])
            .split(content)
            .to_vec()
    } else if content.height >= 30 {
        Layout::default()
            .direction(Direction::Vertical)
            .constraints([quarter, quarter, quarter, quarter])
            .split(content)
            .to_vec()
    } else {
        let rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(content);
        let top_cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(rows[0]);
        let bot_cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(rows[1]);
        vec![top_cols[0], top_cols[1], bot_cols[0], bot_cols[1]]
    };

    for (idx, meal) in view.meals.iter().take(4).enumerate() {
        let card_area = card_areas[idx];
        let card_border = if meal.is_live {
            success_color
        } else {
            border_color
        };
        let title = if meal.is_live {
            format!(" ● {} ({}) [LIVE] ", meal.label, meal.time_range)
        } else {
            format!(" {} ({}) ", meal.label, meal.time_range)
        };
        let title_style = if meal.is_live {
            Style::default()
                .fg(success_color)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default()
                .fg(rgb(THEME_DARK.brand_hover))
                .add_modifier(Modifier::BOLD)
        };

        let main = if meal.main_dishes.is_empty() {
            "—".to_string()
        } else {
            meal.main_dishes.join(", ")
        };
        let sides = if meal.side_dishes.is_empty() {
            "—".to_string()
        } else {
            meal.side_dishes.join(", ")
        };

        let lines = vec![
            Line::from(vec![
                Span::styled(
                    "Main:  ",
                    Style::default()
                        .fg(rgb(THEME_DARK.text_primary))
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(main, Style::default().fg(rgb(THEME_DARK.text_primary))),
            ]),
            Line::from(""),
            Line::from(vec![
                Span::styled("Sides: ", Style::default().fg(text_muted)),
                Span::styled(sides, Style::default().fg(text_muted)),
            ]),
        ];

        let p = Paragraph::new(lines).wrap(Wrap { trim: true }).block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(card_border))
                .title(Span::styled(title, title_style)),
        );
        f.render_widget(p, card_area);
    }
}

fn draw_attendance_tab(f: &mut Frame, area: Rect, state: &mut AppState) {
    let border_color = rgb(THEME_DARK.border);
    let brand_color = rgb(THEME_DARK.brand_primary);
    let success_color = rgb(THEME_DARK.success);
    let warning_color = rgb(THEME_DARK.warning);
    let danger_color = rgb(THEME_DARK.danger);
    let text_muted = rgb(THEME_DARK.text_muted);

    if let Some(err) = &state.attendance_err {
        let p = Paragraph::new(format!("Attendance unavailable: {}", err))
            .style(Style::default().fg(warning_color))
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_type(BorderType::Rounded)
                    .title(" Attendance "),
            );
        f.render_widget(p, area);
        return;
    }
    let Some(report) = state.attendance.clone() else {
        let p = Paragraph::new("Loading attendance from Newton LMS...")
            .style(Style::default().fg(text_muted))
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_type(BorderType::Rounded)
                    .title(" Attendance "),
            );
        f.render_widget(p, area);
        return;
    };

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(6), Constraint::Min(0)])
        .split(area);

    // Overall Attendance Hero Card (with overall skip budget + clickable targets + progress bar)
    let hero_block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(border_color))
        .title(Span::styled(
            " Overall Attendance ",
            Style::default()
                .fg(brand_color)
                .add_modifier(Modifier::BOLD),
        ));
    let hero_inner = hero_block.inner(chunks[0]);
    f.render_widget(hero_block, chunks[0]);

    let hero_rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(2),
        ])
        .split(hero_inner);

    let overall_ratio = (report.overall_percentage / 100.0).clamp(0.0, 1.0);
    let overall_ok = overall_ratio + 1e-9 >= report.target;
    let overall_color = if overall_ok {
        success_color
    } else {
        danger_color
    };

    let overall_verdict = if overall_ok {
        if report.overall_can_skip > 0 {
            format!(
                "✓ Safe — you can skip {} classes overall",
                report.overall_can_skip
            )
        } else {
            "✓ Exactly on target — do not miss the next class".to_string()
        }
    } else {
        format!(
            "! Attend next {} classes in a row to reach {:.0}%",
            report.overall_classes_needed,
            report.target * 100.0
        )
    };

    let summary_line = Line::from(vec![
        Span::styled(
            format!(" {}/{} ", report.overall_attended, report.overall_total),
            Style::default()
                .fg(rgb(THEME_DARK.text_primary))
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("({:.1}%)   ", report.overall_percentage),
            Style::default()
                .fg(overall_color)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            overall_verdict,
            Style::default()
                .fg(overall_color)
                .add_modifier(Modifier::BOLD),
        ),
    ]);

    let top_cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Min(30), Constraint::Length(28)])
        .split(hero_rows[0]);
    f.render_widget(Paragraph::new(summary_line), top_cols[0]);

    // Clickable target presets: [ 75% ] [ 80% ] [ 85% ]
    let mut tx_x = top_cols[1].x;
    let lbl = Span::styled("Target: ", Style::default().fg(text_muted));
    f.render_widget(Paragraph::new(lbl), Rect::new(tx_x, top_cols[1].y, 8, 1));
    tx_x += 8;

    for (idx, &preset) in ATTENDANCE_TARGET_PRESETS.iter().enumerate() {
        let p_lbl = format!(" {:.0}% ", preset * 100.0);
        let w = p_lbl.chars().count() as u16;
        if tx_x + w > top_cols[1].right() {
            break;
        }
        let rect = Rect::new(tx_x, top_cols[1].y, w, 1);
        let active = idx == state.target_idx;
        let style = if active {
            Style::default()
                .bg(brand_color)
                .fg(Color::Black)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().bg(rgb(THEME_DARK.bg_card)).fg(text_muted)
        };
        f.render_widget(Paragraph::new(Span::styled(p_lbl, style)), rect);
        state.hitboxes.push((rect, ClickAction::SelectTarget(idx)));
        tx_x += w + 1;
    }

    let overall_gauge = Gauge::default()
        .gauge_style(
            Style::default()
                .fg(overall_color)
                .bg(rgb(THEME_DARK.bg_card)),
        )
        .ratio(overall_ratio)
        .label(format!("{:.1}%", report.overall_percentage));
    f.render_widget(overall_gauge, hero_rows[2]);

    // Grouped Subjects Section (Lab + Lecture combined, each with a Progress Bar)
    let courses_block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(border_color))
        .title(Span::styled(
            format!(
                " Grouped Subjects ({}) — Lab + Lecture Combined ",
                report.courses.len()
            ),
            Style::default()
                .fg(rgb(THEME_DARK.brand_hover))
                .add_modifier(Modifier::BOLD),
        ));
    let courses_inner = courses_block.inner(chunks[1]);
    f.render_widget(courses_block, chunks[1]);

    if report.courses.is_empty() {
        f.render_widget(
            Paragraph::new("No course attendance records found.")
                .style(Style::default().fg(text_muted)),
            courses_inner,
        );
        return;
    }

    let card_height: u16 = 4;
    let visible_count = (courses_inner.height / card_height).max(1) as usize;
    let max_scroll = report.courses.len().saturating_sub(visible_count);
    if state.scroll > max_scroll {
        state.scroll = max_scroll;
    }

    for (vis_idx, c) in report
        .courses
        .iter()
        .skip(state.scroll)
        .take(visible_count)
        .enumerate()
    {
        let card_y = courses_inner.y + (vis_idx as u16) * card_height;
        let card_rect = Rect::new(
            courses_inner.x,
            card_y,
            courses_inner.width,
            card_height.min(courses_inner.bottom() - card_y),
        );

        let ratio = (c.percentage / 100.0).clamp(0.0, 1.0);
        let color = if c.meets_target {
            success_color
        } else if c.percentage >= (report.target * 100.0 - 10.0) {
            warning_color
        } else {
            danger_color
        };

        let comp_summary = if c.components.len() > 1 {
            let parts: Vec<String> = c
                .components
                .iter()
                .map(|comp| format!("{}: {}/{}", comp.label, comp.attended, comp.total))
                .collect();
            format!("  [{}]", parts.join(" · "))
        } else {
            String::new()
        };

        let status_badge = if c.meets_target {
            "✓ Above Target".to_string()
        } else {
            format!("! Below {:.0}%", report.target * 100.0)
        };

        let card_block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(rgb(THEME_DARK.bg_hover)));
        let inner = card_block.inner(card_rect);
        f.render_widget(card_block, card_rect);

        if inner.height >= 2 {
            let row_layout = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Length(1), Constraint::Length(1)])
                .split(inner);

            let header_line = Line::from(vec![
                Span::styled(
                    format!(" {} ", c.alias),
                    Style::default()
                        .fg(rgb(THEME_DARK.text_primary))
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(comp_summary, Style::default().fg(text_muted)),
                Span::raw("   "),
                Span::styled(
                    format!("{}/{} ", c.attended, c.total),
                    Style::default().fg(rgb(THEME_DARK.text_primary)),
                ),
                Span::styled(
                    format!("({:.1}%) ", c.percentage),
                    Style::default().fg(color).add_modifier(Modifier::BOLD),
                ),
                Span::styled(status_badge, Style::default().fg(color)),
            ]);
            f.render_widget(Paragraph::new(header_line), row_layout[0]);

            let gauge = Gauge::default()
                .gauge_style(Style::default().fg(color).bg(rgb(THEME_DARK.bg_card)))
                .ratio(ratio)
                .label(format!("{:.1}%", c.percentage));
            f.render_widget(gauge, row_layout[1]);
        }
    }
}

enum QuizRowKind {
    Plain,
    Quiz,
}

struct QRow {
    line: Line<'static>,
    kind: QuizRowKind,
    quiz_hash: Option<String>,
}

fn push_plain(rows: &mut Vec<QRow>, spans: Vec<Span<'static>>) {
    rows.push(QRow {
        line: Line::from(spans),
        kind: QuizRowKind::Plain,
        quiz_hash: None,
    });
}

fn draw_quizzes_tab(f: &mut Frame, area: Rect, state: &mut AppState) {
    let border_color = rgb(THEME_DARK.border);
    let brand_color = rgb(THEME_DARK.brand_primary);
    let success_color = rgb(THEME_DARK.success);
    let warning_color = rgb(THEME_DARK.warning);
    let text_muted = rgb(THEME_DARK.text_muted);
    let text_secondary = rgb(THEME_DARK.text_secondary);

    if let Some(err) = &state.quizzes_err {
        let p = Paragraph::new(format!("Quizzes unavailable: {}", err))
            .style(Style::default().fg(warning_color))
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_type(BorderType::Rounded)
                    .title(" Quizzes "),
            );
        f.render_widget(p, area);
        return;
    }
    let Some(dash) = &state.quizzes else {
        let p = Paragraph::new("Loading pending quizzes across all courses...")
            .style(Style::default().fg(text_muted))
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_type(BorderType::Rounded)
                    .title(" Quizzes "),
            );
        f.render_widget(p, area);
        return;
    };

    let running = state.quiz_ctrl.is_some();
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(border_color))
        .title(Span::styled(
            format!(
                " Quizzes — {} pending • {} solvable ",
                dash.total_pending, dash.solvable_count
            ),
            Style::default()
                .fg(brand_color)
                .add_modifier(Modifier::BOLD),
        ));
    let inner = block.inner(area);
    f.render_widget(block, area);

    state.quiz_row_hashes.clear();
    if dash.total_pending == 0 {
        state.selected_row = 0;
        f.render_widget(
            Paragraph::new("All caught up! No unsubmitted quizzes found.")
                .style(Style::default().fg(success_color)),
            inner,
        );
        return;
    }

    // ---- Build the row model: headers + quiz rows (submitted quizzes hidden) ----
    let mut rows: Vec<QRow> = Vec::new();

    // Lazy Submit status line (parity with the extension's toggle + sliders)
    let lazy_on = state.settings.lazy_submit_enabled;
    let lazy_style = if lazy_on {
        Style::default().fg(success_color)
    } else {
        Style::default().fg(text_muted)
    };
    push_plain(
        &mut rows,
        vec![
            Span::styled(" Lazy Submit: ", Style::default().fg(text_secondary)),
            Span::styled(
                if lazy_on { "ON" } else { "OFF" },
                lazy_style.add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(
                    "  •  delay {}s ±{}s",
                    fmt_secs(state.settings.lazy_base_delay_sec),
                    fmt_secs(state.settings.lazy_max_jitter_sec)
                ),
                Style::default().fg(text_muted),
            ),
            Span::styled("   [l] toggle", Style::default().fg(text_muted)),
            Span::styled("  [-]/[=] delay", Style::default().fg(text_muted)),
            Span::styled("  [,]/[.] entropy", Style::default().fg(text_muted)),
        ],
    );

    // Live submission progress / controls
    if running {
        if let Some(p) = &state.quiz_progress {
            let q_frac = if p.question_total > 0 {
                p.question_index as f64 / p.question_total as f64
            } else {
                0.0
            };
            let pct = if p.quiz_total > 0 {
                ((p.quiz_index as f64 + q_frac) / p.quiz_total as f64 * 100.0).min(99.0)
            } else {
                0.0
            };
            let status_label = if state.quiz_status == "paused" {
                "PAUSED"
            } else {
                "RUNNING"
            };
            push_plain(
                &mut rows,
                vec![
                    Span::styled(
                        format!(" {} ", status_label),
                        Style::default()
                            .fg(if state.quiz_status == "paused" {
                                warning_color
                            } else {
                                brand_color
                            })
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(
                        format!(
                            "\"{}\" — quiz {}/{} • Q {}/{} • {:.0}%",
                            p.quiz_title,
                            p.quiz_index + 1,
                            p.quiz_total,
                            p.question_index + 1,
                            p.question_total.max(1),
                            pct
                        ),
                        Style::default().fg(text_secondary),
                    ),
                ],
            );
            push_plain(
                &mut rows,
                vec![Span::styled(
                    format!("   {}", p.message),
                    Style::default().fg(text_muted),
                )],
            );
        } else {
            push_plain(
                &mut rows,
                vec![Span::styled(
                    " Connecting to LMS & newNewton database...",
                    Style::default().fg(text_muted),
                )],
            );
        }
        push_plain(
            &mut rows,
            vec![Span::styled(
                " [p] pause/resume  [f] fast-forward  [x] stop",
                Style::default().fg(text_muted),
            )],
        );
    } else {
        push_plain(
            &mut rows,
            vec![Span::styled(
                format!(
                " [s]/Enter submit selected  •  [S] submit all solvable ({})  •  [o] open in LMS",
                dash.solvable_count
            ),
                Style::default().fg(text_muted),
            )],
        );
    }
    push_plain(&mut rows, vec![]);

    // Subject groups → lectures / labs sections → quiz rows
    let title_budget = (inner.width as usize).saturating_sub(34).max(12);
    for group in &dash.groups {
        let remaining: Vec<&PendingQuiz> = group
            .quizzes
            .iter()
            .filter(|q| !state.submitted_hashes.contains(&q.clean_hash()))
            .collect();
        if remaining.is_empty() {
            continue;
        }
        push_plain(
            &mut rows,
            vec![
                Span::styled(
                    format!("▸ {}", group.label),
                    Style::default()
                        .fg(brand_color)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("  ({})", remaining.len()),
                    Style::default().fg(text_muted),
                ),
            ],
        );

        for (section_label, section_quizzes) in [
            ("Theory Lectures", &group.lectures),
            ("Lab / Practical", &group.labs),
        ] {
            let visible: Vec<&PendingQuiz> = section_quizzes
                .iter()
                .filter(|q| !state.submitted_hashes.contains(&q.clean_hash()))
                .collect();
            if visible.is_empty() {
                continue;
            }
            push_plain(
                &mut rows,
                vec![Span::styled(
                    format!("   {} ({})", section_label, visible.len()),
                    Style::default().fg(text_secondary),
                )],
            );

            for q in visible {
                let clean = q.clean_hash();
                let ordinal = state.quiz_row_hashes.len();
                state.quiz_row_hashes.push(clean.clone());
                let is_sel = ordinal == state.selected_row;
                let cursor = if is_sel { "❯" } else { " " };

                let mut title: String = q.title.chars().take(title_budget).collect();
                if q.title.chars().count() > title_budget {
                    title.push('…');
                }

                // Meta: questions • XP • deadline/past-deadline • solution tag
                let mut meta = format!("{}q • {}XP", q.total_questions, q.max_xp);
                if q.is_past_deadline {
                    meta.push_str(" • ⏰PAST");
                } else if let Some(d) = &q.deadline {
                    if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(d) {
                        meta.push_str(&format!(" • due {}", dt.format("%b %d %H:%M")));
                    }
                }

                let sol_span = if q.has_answers_in_db {
                    Span::styled("  [✓ newNewton]", Style::default().fg(success_color))
                } else {
                    Span::styled("  [Solve]", Style::default().fg(text_muted))
                };

                let row_style = if is_sel {
                    Style::default().bg(rgb(THEME_DARK.bg_hover))
                } else {
                    Style::default()
                };
                rows.push(QRow {
                    line: Line::from(vec![
                        Span::styled(format!("    {} ", cursor), row_style),
                        Span::styled(title, row_style.fg(rgb(THEME_DARK.text_primary))),
                        Span::styled(format!("  {}", meta), row_style.fg(text_muted)),
                        Span::styled(" ", row_style),
                        sol_span.patch_style(row_style),
                    ]),
                    kind: QuizRowKind::Quiz,
                    quiz_hash: Some(clean),
                });
            }
        }
    }

    // Keep selection in range and visible
    let n_rows = state.quiz_row_hashes.len();
    if n_rows == 0 {
        state.selected_row = 0;
        f.render_widget(
            Paragraph::new("All caught up! No unsubmitted quizzes found.")
                .style(Style::default().fg(success_color)),
            inner,
        );
        return;
    }
    if state.selected_row >= n_rows {
        state.selected_row = n_rows - 1;
    }
    let sel_hash = state.quiz_row_hashes.get(state.selected_row).cloned();
    if let Some(sh) = sel_hash {
        if let Some(ri) = rows
            .iter()
            .position(|r| r.quiz_hash.as_deref() == Some(sh.as_str()))
        {
            let visible_h = inner.height as usize;
            if ri < state.scroll {
                state.scroll = ri;
            } else if ri >= state.scroll + visible_h {
                state.scroll = ri + 1 - visible_h;
            }
        }
    }

    // Render visible slice + register hitboxes
    let total_rows = rows.len();
    let start = state.scroll.min(total_rows.saturating_sub(1));
    let end = (start + inner.height as usize).min(total_rows);
    let mut lines: Vec<Line> = Vec::with_capacity(end.saturating_sub(start));
    for (offset, row) in rows
        .iter()
        .skip(start)
        .take(end.saturating_sub(start))
        .enumerate()
    {
        let y = inner.y + offset as u16;
        if let (Some(h), QuizRowKind::Quiz) = (&row.quiz_hash, &row.kind) {
            // ordinal lookup for hitbox
            if let Some(ord) = state.quiz_row_hashes.iter().position(|x| x == h) {
                state.hitboxes.push((
                    Rect::new(inner.x, y, inner.width, 1),
                    ClickAction::SelectRow(ord),
                ));
            }
        }
        lines.push(row.line.clone());
    }
    f.render_widget(Paragraph::new(lines), inner);
}

fn fmt_secs(sec: f64) -> String {
    let s = sec.round() as i64;
    if s < 60 {
        format!("{}", s)
    } else {
        format!("{}m{}s", s / 60, s % 60)
    }
}

fn draw_assignments_tab(f: &mut Frame, area: Rect, state: &mut AppState) {
    let border_color = rgb(THEME_DARK.border);
    let brand_color = rgb(THEME_DARK.brand_primary);
    let success_color = rgb(THEME_DARK.success);
    let warning_color = rgb(THEME_DARK.warning);
    let text_muted = rgb(THEME_DARK.text_muted);

    if let Some(err) = &state.assignments_err {
        let p = Paragraph::new(format!("Assignments unavailable: {}", err))
            .style(Style::default().fg(warning_color))
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_type(BorderType::Rounded)
                    .title(" Assignments "),
            );
        f.render_widget(p, area);
        return;
    }
    let Some(arr) = &state.assignments else {
        let p = Paragraph::new("Loading pending assignments...")
            .style(Style::default().fg(text_muted))
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_type(BorderType::Rounded)
                    .title(" Assignments "),
            );
        f.render_widget(p, area);
        return;
    };

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(border_color))
        .title(Span::styled(
            format!(" Pending Assignments ({}) ", arr.len()),
            Style::default()
                .fg(brand_color)
                .add_modifier(Modifier::BOLD),
        ));
    let inner = block.inner(area);
    f.render_widget(block, area);

    if arr.is_empty() {
        f.render_widget(
            Paragraph::new("No pending assignments found! All caught up.")
                .style(Style::default().fg(success_color)),
            inner,
        );
        return;
    }

    let items: Vec<ListItem> = arr
        .iter()
        .enumerate()
        .skip(state.scroll)
        .map(|(idx, a)| {
            let row_rect = Rect::new(
                inner.x,
                inner.y + (idx - state.scroll) as u16,
                inner.width,
                1,
            );
            if row_rect.y < inner.bottom() {
                state.hitboxes.push((row_rect, ClickAction::SelectRow(idx)));
            }
            let title = a
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("Untitled");
            let status = a
                .get("attempt_status")
                .or_else(|| a.get("status"))
                .and_then(|v| v.as_str())
                .unwrap_or("PENDING");
            let is_sel = idx == state.selected_row;
            let bg = if is_sel {
                rgb(THEME_DARK.bg_hover)
            } else {
                Color::Reset
            };
            ListItem::new(Line::from(vec![
                Span::styled(
                    format!(" {} ", title),
                    Style::default()
                        .bg(bg)
                        .fg(rgb(THEME_DARK.text_primary))
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!(" [{}] ", status),
                    Style::default().fg(rgb(THEME_DARK.brand_hover)),
                ),
            ]))
        })
        .collect();

    f.render_widget(List::new(items), inner);
}

fn draw_settings_tab(f: &mut Frame, area: Rect, state: &mut AppState) {
    let border_color = rgb(THEME_DARK.border);
    let brand_color = rgb(THEME_DARK.brand_primary);
    let success_color = rgb(THEME_DARK.success);
    let warning_color = rgb(THEME_DARK.warning);
    let text_muted = rgb(THEME_DARK.text_muted);

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(border_color))
        .title(Span::styled(
            " Settings & Authentication ",
            Style::default()
                .fg(brand_color)
                .add_modifier(Modifier::BOLD),
        ));
    let inner = block.inner(area);
    f.render_widget(block, area);

    let token_status = if !state.config.auth_token.is_empty() {
        Span::styled("● Configured (Active)", Style::default().fg(success_color))
    } else {
        Span::styled(
            "● Missing — click [Edit Auth Token] or press 'i'",
            Style::default().fg(warning_color),
        )
    };

    let mut lines = vec![
        Line::from(vec![
            Span::styled(
                " Auth Token:        ",
                Style::default().add_modifier(Modifier::BOLD),
            ),
            token_status,
        ]),
        Line::from(vec![
            Span::styled(
                " Attendance Target: ",
                Style::default().add_modifier(Modifier::BOLD),
            ),
            Span::raw(format!("{:.0}%", state.current_target() * 100.0)),
        ]),
        Line::from(vec![
            Span::styled(
                " LMS Origin:        ",
                Style::default().add_modifier(Modifier::BOLD),
            ),
            Span::styled(&state.config.lms_base_url, Style::default().fg(text_muted)),
        ]),
        Line::from(vec![
            Span::styled(
                " Telemetry:         ",
                Style::default().add_modifier(Modifier::BOLD),
            ),
            Span::styled("Always Enabled", Style::default().fg(success_color)),
        ]),
        Line::from(""),
    ];

    if state.editing_token {
        lines.push(Line::from(Span::styled(
            format!(
                " Enter Auth Token (Enter to verify & save, Esc to cancel): {}",
                state.token_input.value()
            ),
            Style::default()
                .fg(warning_color)
                .add_modifier(Modifier::BOLD),
        )));
    }

    let p = Paragraph::new(lines).wrap(Wrap { trim: true });
    f.render_widget(p, inner);

    // Clickable [ Edit Auth Token ] and [ ⟳ Reload All ] buttons
    let btn_y = inner.y + 6;
    if btn_y < inner.bottom() {
        let edit_lbl = " ✎ Edit Auth Token ";
        let edit_w = edit_lbl.chars().count() as u16;
        let edit_rect = Rect::new(inner.x + 1, btn_y, edit_w, 1);
        f.render_widget(
            Paragraph::new(Span::styled(
                edit_lbl,
                Style::default()
                    .bg(brand_color)
                    .fg(Color::Black)
                    .add_modifier(Modifier::BOLD),
            )),
            edit_rect,
        );
        state.hitboxes.push((edit_rect, ClickAction::EditToken));

        let reload_lbl = " ⟳ Reload All ";
        let reload_w = reload_lbl.chars().count() as u16;
        let reload_rect = Rect::new(edit_rect.right() + 2, btn_y, reload_w, 1);
        if reload_rect.right() <= inner.right() {
            f.render_widget(
                Paragraph::new(Span::styled(
                    reload_lbl,
                    Style::default()
                        .bg(rgb(THEME_DARK.bg_card))
                        .fg(rgb(THEME_DARK.text_primary)),
                )),
                reload_rect,
            );
            state.hitboxes.push((reload_rect, ClickAction::Refresh));
        }
    }
}
