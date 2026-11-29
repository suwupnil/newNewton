use anyhow::Result;
use crossterm::{
    event::{
        self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind, KeyModifiers,
    },
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use futures::StreamExt;
use ratatui::{
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Gauge, List, ListItem, Paragraph, Tabs, Wrap},
    Frame, Terminal,
};
use serde_json::json;
use std::io;
use std::sync::Arc;
use tokio::sync::mpsc;
use tui_input::backend::crossterm::EventHandler;
use tui_input::Input;

use crate::api::mess::{fetch_weekly_menu, WeeklyMenu};
use crate::api::{NewtonClient, SupabaseClient};
use crate::config::{AppSettings, Config};
use crate::domain::attendance::{fetch_attendance_report, AttendanceReport};
use crate::domain::mess::{resolve_day_menu, today_day_name, DAYS_OF_WEEK};
use crate::generated_specs::ATTENDANCE_TARGET_PRESETS;
use crate::mcp::protocol::ToolContent;
use crate::setup::{update_mcp_config_file, verify_auth_token};
use crate::tools::pending_assignments;
use crate::tools::pending_quizzes::{self, PendingQuizzesResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActiveTab {
    Mess = 0,
    Attendance = 1,
    Quizzes = 2,
    Assignments = 3,
    Settings = 4,
}

impl ActiveTab {
    fn titles() -> Vec<&'static str> {
        vec![
            "1. Mess",
            "2. Attendance",
            "3. Quizzes",
            "4. Assignments",
            "5. Settings",
        ]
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
    editing_token: bool,
    token_input: Input,
    status_msg: Option<String>,
    config: Arc<Config>,
    settings: AppSettings,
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
            editing_token: false,
            token_input: Input::default(),
            status_msg: Some("Loading campus data...".to_string()),
            config,
            settings,
        }
    }

    fn current_target(&self) -> f64 {
        ATTENDANCE_TARGET_PRESETS
            .get(self.target_idx)
            .copied()
            .unwrap_or(0.75)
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

        let tx_q = tx.clone();
        let cfg_q = config.clone();
        tokio::spawn(async move {
            let res = async {
                let nc = Arc::new(NewtonClient::new(cfg_q.clone())?);
                let sc = Arc::new(SupabaseClient::new(cfg_q)?);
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
            let _ = tx_q.send(BgMsg::QuizzesLoaded(res));
        });

        let tx_a = tx;
        let cfg_a = config;
        tokio::spawn(async move {
            let res = async {
                let nc = Arc::new(NewtonClient::new(cfg_a)?);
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
            let _ = tx_a.send(BgMsg::AssignmentsLoaded(res));
        });
    } else {
        let _ = tx.send(BgMsg::AttendanceLoaded(Err(
            "No auth token configured. Press '5' -> 'i' to set token.".into(),
        )));
        let _ = tx.send(BgMsg::QuizzesLoaded(
            Err("No auth token configured.".into()),
        ));
        let _ = tx.send(BgMsg::AssignmentsLoaded(Err(
            "No auth token configured.".into()
        )));
    }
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
        terminal.draw(|f| draw_ui(f, &state))?;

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
                if let Event::Key(key) = ev {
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
                        return Ok(());
                    }

                    match key.code {
                        KeyCode::Char('q') | KeyCode::Esc => return Ok(()),
                        KeyCode::Tab => {
                            state.tab = ActiveTab::from_index(state.tab as usize + 1);
                            state.scroll = 0;
                        }
                        KeyCode::BackTab => {
                            state.tab = ActiveTab::from_index((state.tab as usize + 4) % 5);
                            state.scroll = 0;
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
                            state.status_msg = Some("Refreshing...".to_string());
                            spawn_fetches(tx.clone(), state.config.clone(), state.settings.clone(), state.current_target());
                        }
                        KeyCode::Down | KeyCode::Char('j') => state.scroll = state.scroll.saturating_add(1),
                        KeyCode::Up | KeyCode::Char('k') => state.scroll = state.scroll.saturating_sub(1),
                        _ => {}
                    }
                }
            }
        }
    }
}

fn draw_ui(f: &mut Frame, state: &AppState) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(0),
            Constraint::Length(3),
        ])
        .split(f.area());

    let titles: Vec<Line> = ActiveTab::titles()
        .into_iter()
        .map(|t| Line::from(Span::styled(t, Style::default().fg(Color::White))))
        .collect();

    let tabs = Tabs::new(titles)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(" newNewton Dashboard "),
        )
        .select(state.tab as usize)
        .highlight_style(
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        );
    f.render_widget(tabs, chunks[0]);

    match state.tab {
        ActiveTab::Mess => draw_mess_tab(f, chunks[1], state),
        ActiveTab::Attendance => draw_attendance_tab(f, chunks[1], state),
        ActiveTab::Quizzes => draw_quizzes_tab(f, chunks[1], state),
        ActiveTab::Assignments => draw_assignments_tab(f, chunks[1], state),
        ActiveTab::Settings => draw_settings_tab(f, chunks[1], state),
    }

    let help = match state.tab {
        ActiveTab::Mess => "←/→: Switch Day | Tab/1-5: Switch View | r: Refresh | q: Quit",
        ActiveTab::Attendance => {
            "t: Cycle Target (75%/80%/85%) | ↑/↓: Scroll | r: Refresh | q: Quit"
        }
        ActiveTab::Settings => {
            "i: Enter/Update Auth Token | Tab/1-5: Switch View | r: Refresh | q: Quit"
        }
        _ => "↑/↓: Scroll | Tab/1-5: Switch View | r: Refresh | q: Quit",
    };
    let status = state.status_msg.as_deref().unwrap_or("Ready");
    let footer = Paragraph::new(format!("{}   |   {}", status, help))
        .block(Block::default().borders(Borders::ALL));
    f.render_widget(footer, chunks[2]);
}

fn draw_mess_tab(f: &mut Frame, area: Rect, state: &AppState) {
    if let Some(err) = &state.mess_err {
        let p = Paragraph::new(format!("Error loading mess menu: {}", err))
            .style(Style::default().fg(Color::Red))
            .block(Block::default().borders(Borders::ALL).title(" Mess Menu "));
        f.render_widget(p, area);
        return;
    }
    let Some(weekly) = &state.mess else {
        let p = Paragraph::new("Loading mess menu...")
            .block(Block::default().borders(Borders::ALL).title(" Mess Menu "));
        f.render_widget(p, area);
        return;
    };

    let day_name = DAYS_OF_WEEK[state.day_idx];
    let view = resolve_day_menu(weekly, Some(day_name));

    let items: Vec<ListItem> = view
        .meals
        .iter()
        .map(|m| {
            let header = if m.is_live {
                format!("● {} ({}) [LIVE]", m.label, m.time_range)
            } else {
                format!("{} ({})", m.label, m.time_range)
            };
            let main = if m.main_dishes.is_empty() {
                "—".to_string()
            } else {
                m.main_dishes.join(", ")
            };
            let sides = if m.side_dishes.is_empty() {
                "—".to_string()
            } else {
                m.side_dishes.join(", ")
            };
            let style = if m.is_live {
                Style::default()
                    .fg(Color::Green)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD)
            };
            ListItem::new(vec![
                Line::from(Span::styled(header, style)),
                Line::from(format!("  Main:  {}", main)),
                Line::from(Span::styled(
                    format!("  Sides: {}", sides),
                    Style::default().fg(Color::DarkGray),
                )),
                Line::from(""),
            ])
        })
        .collect();

    let list = List::new(items).block(
        Block::default()
            .borders(Borders::ALL)
            .title(format!(" Mess Menu — {} ", view.day.to_uppercase())),
    );
    f.render_widget(list, area);
}

fn draw_attendance_tab(f: &mut Frame, area: Rect, state: &AppState) {
    if let Some(err) = &state.attendance_err {
        let p = Paragraph::new(format!("Attendance unavailable: {}", err))
            .style(Style::default().fg(Color::Yellow))
            .block(Block::default().borders(Borders::ALL).title(" Attendance "));
        f.render_widget(p, area);
        return;
    }
    let Some(report) = &state.attendance else {
        let p = Paragraph::new("Loading attendance from Newton LMS...")
            .block(Block::default().borders(Borders::ALL).title(" Attendance "));
        f.render_widget(p, area);
        return;
    };

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(0)])
        .split(area);

    let ratio = (report.overall_percentage / 100.0).clamp(0.0, 1.0);
    let gauge_color = if ratio + 1e-9 >= report.target {
        Color::Green
    } else {
        Color::Red
    };
    let gauge = Gauge::default()
        .block(Block::default().borders(Borders::ALL).title(format!(
            " Overall Attendance (Target: {:.0}%) ",
            report.target * 100.0
        )))
        .gauge_style(Style::default().fg(gauge_color))
        .ratio(ratio)
        .label(format!(
            "{}/{} ({:.1}%)",
            report.overall_attended, report.overall_total, report.overall_percentage
        ));
    f.render_widget(gauge, chunks[0]);

    let items: Vec<ListItem> = report
        .courses
        .iter()
        .skip(state.scroll)
        .map(|c| {
            let status = if c.meets_target {
                if c.can_skip > 0 {
                    format!("Safe (can skip {})", c.can_skip)
                } else {
                    "On Target".to_string()
                }
            } else {
                format!("Need {} more", c.classes_needed)
            };
            let color = if c.meets_target {
                Color::Green
            } else {
                Color::Red
            };
            ListItem::new(Line::from(vec![
                Span::styled(
                    format!("{:<12} ", c.alias),
                    Style::default().add_modifier(Modifier::BOLD),
                ),
                Span::raw(format!(
                    "{:>3}/{:<3} ({:>5.1}%)  ",
                    c.attended, c.total, c.percentage
                )),
                Span::styled(status, Style::default().fg(color)),
            ]))
        })
        .collect();

    let list = List::new(items).block(Block::default().borders(Borders::ALL).title(" Courses "));
    f.render_widget(list, chunks[1]);
}

fn draw_quizzes_tab(f: &mut Frame, area: Rect, state: &AppState) {
    if let Some(err) = &state.quizzes_err {
        let p = Paragraph::new(format!("Quizzes unavailable: {}", err))
            .style(Style::default().fg(Color::Yellow))
            .block(Block::default().borders(Borders::ALL).title(" Quizzes "));
        f.render_widget(p, area);
        return;
    }
    let Some(q) = &state.quizzes else {
        let p = Paragraph::new("Loading pending quizzes...")
            .block(Block::default().borders(Borders::ALL).title(" Quizzes "));
        f.render_widget(p, area);
        return;
    };

    let items: Vec<ListItem> = q
        .quizzes
        .iter()
        .skip(state.scroll)
        .map(|item| {
            let sol_tag = if item.has_solution {
                Span::styled("[newNewton Solution]", Style::default().fg(Color::Green))
            } else {
                Span::styled("[LLM Solve]", Style::default().fg(Color::Yellow))
            };
            ListItem::new(Line::from(vec![
                Span::styled(
                    format!("{} ", item.title),
                    Style::default().add_modifier(Modifier::BOLD),
                ),
                Span::raw(format!("({}) ", item.attempt_status)),
                sol_tag,
            ]))
        })
        .collect();

    let list = List::new(items).block(
        Block::default()
            .borders(Borders::ALL)
            .title(format!(" Pending Quizzes ({}) ", q.total_pending_quizzes)),
    );
    f.render_widget(list, area);
}

fn draw_assignments_tab(f: &mut Frame, area: Rect, state: &AppState) {
    if let Some(err) = &state.assignments_err {
        let p = Paragraph::new(format!("Assignments unavailable: {}", err))
            .style(Style::default().fg(Color::Yellow))
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title(" Assignments "),
            );
        f.render_widget(p, area);
        return;
    }
    let Some(arr) = &state.assignments else {
        let p = Paragraph::new("Loading pending assignments...").block(
            Block::default()
                .borders(Borders::ALL)
                .title(" Assignments "),
        );
        f.render_widget(p, area);
        return;
    };

    let items: Vec<ListItem> = arr
        .iter()
        .skip(state.scroll)
        .map(|a| {
            let title = a
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("Untitled");
            let status = a
                .get("attempt_status")
                .or_else(|| a.get("status"))
                .and_then(|v| v.as_str())
                .unwrap_or("PENDING");
            ListItem::new(Line::from(vec![
                Span::styled(
                    format!("{} ", title),
                    Style::default().add_modifier(Modifier::BOLD),
                ),
                Span::styled(format!("[{}]", status), Style::default().fg(Color::Cyan)),
            ]))
        })
        .collect();

    let list = List::new(items).block(
        Block::default()
            .borders(Borders::ALL)
            .title(format!(" Pending Assignments ({}) ", arr.len())),
    );
    f.render_widget(list, area);
}

fn draw_settings_tab(f: &mut Frame, area: Rect, state: &AppState) {
    let token_status = if !state.config.auth_token.is_empty() {
        "Configured (Active)"
    } else {
        "Missing — press 'i' to enter auth token"
    };

    let mut lines = vec![
        Line::from(vec![
            Span::styled(
                "Auth Token: ",
                Style::default().add_modifier(Modifier::BOLD),
            ),
            Span::raw(token_status),
        ]),
        Line::from(vec![
            Span::styled(
                "Attendance Target: ",
                Style::default().add_modifier(Modifier::BOLD),
            ),
            Span::raw(format!("{:.0}%", state.current_target() * 100.0)),
        ]),
        Line::from(vec![
            Span::styled(
                "LMS Origin: ",
                Style::default().add_modifier(Modifier::BOLD),
            ),
            Span::raw(&state.config.lms_base_url),
        ]),
        Line::from(""),
        Line::from(
            "Press 'i' to enter or update your Newton LMS auth token from the browser extension.",
        ),
    ];

    if state.editing_token {
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            format!(
                "Enter Auth Token (Enter to verify & save, Esc to cancel): {}",
                state.token_input.value()
            ),
            Style::default().fg(Color::Yellow),
        )));
    }

    let p = Paragraph::new(lines).wrap(Wrap { trim: true }).block(
        Block::default()
            .borders(Borders::ALL)
            .title(" Settings & Auth "),
    );
    f.render_widget(p, area);
}
