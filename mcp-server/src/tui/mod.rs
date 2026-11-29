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
use crate::generated_specs::{ATTENDANCE_TARGET_PRESETS, THEME_DARK};
use crate::mcp::protocol::ToolContent;
use crate::setup::{update_mcp_config_file, verify_auth_token};
use crate::tools::pending_assignments;
use crate::tools::pending_quizzes::{self, PendingQuizzesResult};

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
    QuizzesLoaded(Result<PendingQuizzesResult, String>),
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
    quizzes: Option<PendingQuizzesResult>,
    quizzes_err: Option<String>,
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
        let res = fetch_weekly_menu(None).await.map_err(|e| e.to_string());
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
                let nc = Arc::new(NewtonClient::new(cfg_quiz.clone())?);
                let sc = Arc::new(SupabaseClient::new(cfg_quiz)?);
                let out = pending_quizzes::execute(&nc, &sc, json!({})).await;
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
                let parsed: PendingQuizzesResult = serde_json::from_str(text)?;
                Ok::<_, anyhow::Error>(parsed)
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

    let hint = match state.tab {
        ActiveTab::Mess => "Click tabs/days • Drag to select & copy • r: Refresh • q: Quit",
        ActiveTab::Attendance => {
            "Click targets (75/80/85%) • Scroll/Drag to copy • r: Refresh • q: Quit"
        }
        ActiveTab::Settings => "Click [Edit Token] or press i • Drag to copy • q: Quit",
        _ => "Click rows/tabs • Scroll/Drag to copy • r: Refresh • q: Quit",
    };

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Min(20), Constraint::Length(68)])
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

    // Render 4 meal cards in a 2x2 grid
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(outer[1]);
    let top_cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(rows[0]);
    let bot_cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(rows[1]);
    let card_areas = [top_cols[0], top_cols[1], bot_cols[0], bot_cols[1]];

    for (idx, meal) in view.meals.iter().take(4).enumerate() {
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
        f.render_widget(p, card_areas[idx]);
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

fn draw_quizzes_tab(f: &mut Frame, area: Rect, state: &mut AppState) {
    let border_color = rgb(THEME_DARK.border);
    let brand_color = rgb(THEME_DARK.brand_primary);
    let success_color = rgb(THEME_DARK.success);
    let warning_color = rgb(THEME_DARK.warning);
    let text_muted = rgb(THEME_DARK.text_muted);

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
    let Some(q) = &state.quizzes else {
        let p = Paragraph::new("Loading pending quizzes...")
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

    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(border_color))
        .title(Span::styled(
            format!(" Pending Quizzes ({}) ", q.total_pending_quizzes),
            Style::default()
                .fg(brand_color)
                .add_modifier(Modifier::BOLD),
        ));
    let inner = block.inner(area);
    f.render_widget(block, area);

    if q.quizzes.is_empty() {
        f.render_widget(
            Paragraph::new("No pending quizzes found! All caught up.")
                .style(Style::default().fg(success_color)),
            inner,
        );
        return;
    }

    let items: Vec<ListItem> = q
        .quizzes
        .iter()
        .enumerate()
        .skip(state.scroll)
        .map(|(idx, item)| {
            let is_sel = idx == state.selected_row;
            let row_rect = Rect::new(
                inner.x,
                inner.y + (idx - state.scroll) as u16,
                inner.width,
                1,
            );
            if row_rect.y < inner.bottom() {
                state.hitboxes.push((row_rect, ClickAction::SelectRow(idx)));
            }
            let sol_tag = if item.has_solution {
                Span::styled(" [newNewton Solution] ", Style::default().fg(success_color))
            } else {
                Span::styled(" [LLM Solve] ", Style::default().fg(warning_color))
            };
            let bg = if is_sel {
                rgb(THEME_DARK.bg_hover)
            } else {
                Color::Reset
            };
            ListItem::new(Line::from(vec![
                Span::styled(
                    format!(" {} ", item.title),
                    Style::default()
                        .bg(bg)
                        .fg(rgb(THEME_DARK.text_primary))
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("({})", item.attempt_status),
                    Style::default().fg(text_muted),
                ),
                sol_tag,
            ]))
        })
        .collect();

    f.render_widget(List::new(items), inner);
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
