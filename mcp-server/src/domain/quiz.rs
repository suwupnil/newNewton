//! Quiz discovery, subject grouping (lectures vs labs), and the Lazy Submit
//! engine — a Rust port of the browser extension's Mystery tab pipeline
//! (`extension/src/quiz-client.js` + `extension/src/background.js`).

use anyhow::{bail, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use crate::api::{NewtonClient, SupabaseClient};
use crate::domain::attendance::{parse_course_unit, shorten_course_name};
use crate::models::{
    determine_answer_value, find_matching_db_question, AppliedCourse, AssessmentItem,
    LearningUnitCourse, LiveQuizQuestion, SupabaseQuestionItem, SupabaseQuizRecord,
};

// ============================================================================
// Discovery & grouping (port of fetchUnsubmittedQuizzes)
// ============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PendingQuiz {
    pub hash: String,
    pub title: String,
    /// Resolved child learning-unit course hash used for LMS quiz URLs.
    pub course_hash: String,
    pub subject_key: String,
    pub subject_label: String,
    /// e.g. "Lecture", "Lab 1", "Practical"
    pub component: String,
    pub is_practical: bool,
    pub raw_xp: i64,
    /// Earnable XP after the past-deadline 50% penalty.
    pub max_xp: i64,
    pub is_past_deadline: bool,
    pub deadline: Option<String>,
    pub total_questions: usize,
    pub has_answers_in_db: bool,
    #[serde(skip)]
    pub solution_data: Option<SupabaseQuizRecord>,
}

impl PendingQuiz {
    pub fn clean_hash(&self) -> String {
        self.hash
            .trim_start_matches("h/")
            .trim_matches('/')
            .to_string()
    }

    pub fn clean_course_hash(&self) -> String {
        self.course_hash
            .trim_start_matches("h/")
            .trim_matches('/')
            .to_string()
    }

    pub fn lms_url(&self) -> String {
        format!(
            "https://my.newtonschool.co/course/{}/assessment/{}",
            self.clean_course_hash(),
            self.clean_hash()
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubjectGroup {
    pub key: String,
    pub label: String,
    pub quizzes: Vec<PendingQuiz>,
    pub lectures: Vec<PendingQuiz>,
    pub labs: Vec<PendingQuiz>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuizDashboard {
    pub total_pending: usize,
    pub solvable_count: usize,
    pub groups: Vec<SubjectGroup>,
}

impl QuizDashboard {
    /// All pending quizzes flattened (group order preserved).
    pub fn all_quizzes(&self) -> Vec<&PendingQuiz> {
        self.groups.iter().flat_map(|g| g.quizzes.iter()).collect()
    }

    /// Quizzes that can be auto-submitted (verified answers in newNewton DB).
    pub fn solvable_quizzes(&self) -> Vec<&PendingQuiz> {
        self.groups
            .iter()
            .flat_map(|g| g.quizzes.iter())
            .filter(|q| q.has_answers_in_db)
            .collect()
    }
}

struct UnitInfo {
    hash: String,
    name: String,
    full_name: String,
    component: String,
    is_practical: bool,
    subject_label: String,
}

fn unit_info_from_name(hash: &str, short: Option<&str>, title: &str) -> UnitInfo {
    let name = short
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .unwrap_or_else(|| {
            if title.trim().is_empty() {
                hash.to_string()
            } else {
                title.to_string()
            }
        });
    let (base, component) = parse_course_unit(&name);
    let is_practical = !component.eq_ignore_ascii_case("lecture");
    let subject_label = shorten_course_name(&base);
    UnitInfo {
        hash: hash.to_string(),
        name,
        full_name: title.to_string(),
        component,
        is_practical,
        subject_label,
    }
}

fn normalize_key(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// Fetches every unsubmitted quiz across all parent admin courses and groups
/// them by subject with Theory/Lecture and Lab/Practical sections — parity
/// with the extension's `fetchUnsubmittedQuizzes`.
pub async fn fetch_quiz_dashboard(
    client: &NewtonClient,
    supabase: &SupabaseClient,
) -> Result<QuizDashboard> {
    let applied = client.get_applied_courses().await?;

    // 1. Keep only parent admin unit courses (same filter as the extension).
    let parents: Vec<&AppliedCourse> = applied
        .iter()
        .filter(|c| {
            c.children_courses
                .as_ref()
                .map(|cc| cc.is_parent_admin_unit_course || !cc.admin_unit_courses.is_empty())
                .unwrap_or(false)
        })
        .collect();

    if parents.is_empty() {
        return Ok(QuizDashboard {
            total_pending: 0,
            solvable_count: 0,
            groups: Vec::new(),
        });
    }

    // 2. Discover assessment containers: admin units + their learning units.
    struct Container {
        hash: String,
        title: String,
        is_child: bool,
    }
    let mut containers: Vec<Container> = Vec::new();
    let mut seen_containers: HashSet<String> = HashSet::new();
    let mut units: Vec<UnitInfo> = Vec::new();
    let mut admin_hashes: HashSet<String> = HashSet::new();
    let mut unit_by_hash: HashMap<String, usize> = HashMap::new();

    let add_container = |hash: &str,
                         title: &str,
                         is_child: bool,
                         containers: &mut Vec<Container>,
                         seen: &mut HashSet<String>| {
        let h = hash.trim();
        if h.is_empty() || h == "h" || seen.contains(h) {
            return;
        }
        seen.insert(h.to_string());
        containers.push(Container {
            hash: h.to_string(),
            title: if title.trim().is_empty() {
                "Enrolled Course".to_string()
            } else {
                title.to_string()
            },
            is_child,
        });
    };

    for prog in &parents {
        let Some(cc) = &prog.children_courses else {
            continue;
        };
        for admin in &cc.admin_unit_courses {
            if admin.hash.is_empty() {
                continue;
            }
            admin_hashes.insert(admin.hash.clone());
            let admin_title = admin
                .short_display_name
                .clone()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| {
                    if admin.title.is_empty() {
                        prog.title.clone()
                    } else {
                        admin.title.clone()
                    }
                });
            add_container(
                &admin.hash,
                &admin_title,
                false,
                &mut containers,
                &mut seen_containers,
            );

            for lu in &admin.learning_unit_courses {
                if lu.hash.is_empty() {
                    continue;
                }
                let lu_title = lu
                    .short_display_name
                    .clone()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| {
                        if lu.title.is_empty() {
                            lu.hash.clone()
                        } else {
                            lu.title.clone()
                        }
                    });
                let idx = units.len();
                unit_by_hash.insert(lu.hash.clone(), idx);
                units.push(unit_info_from_name(
                    &lu.hash,
                    lu.short_display_name.as_deref(),
                    &lu.title,
                ));
                add_container(
                    &lu.hash,
                    &lu_title,
                    true,
                    &mut containers,
                    &mut seen_containers,
                );
            }
        }
    }

    if containers.is_empty() {
        return Ok(QuizDashboard {
            total_pending: 0,
            solvable_count: 0,
            groups: Vec::new(),
        });
    }

    // 3. Fetch assessments across all containers (deduped by hash).
    let mut raw: Vec<(AssessmentItem, Container)> = Vec::new();
    let mut seen_assessments: HashSet<String> = HashSet::new();
    for container in &containers {
        if let Ok(items) = client.get_assessments(&container.hash).await {
            for item in items {
                if !item.hash.is_empty() && seen_assessments.insert(item.hash.clone()) {
                    raw.push((
                        item,
                        Container {
                            hash: container.hash.clone(),
                            title: container.title.clone(),
                            is_child: container.is_child,
                        },
                    ));
                }
            }
        }
    }

    // 4. Filter to unsubmitted and build pending quiz entries.
    let mut pending: Vec<PendingQuiz> = Vec::new();
    for (item, container) in raw {
        if let Some(mapping) = &item.course_user_assessment_mapping {
            if mapping.completed {
                continue;
            }
        }

        // Resolve the child learning-unit course hash (never an admin container).
        let course_obj: Option<LearningUnitCourse> = item.course.clone();
        let mut resolved_hash = course_obj
            .as_ref()
            .map(|c| c.hash.clone())
            .filter(|h| !admin_hashes.contains(h));

        if resolved_hash.is_none() && container.is_child {
            resolved_hash = Some(container.hash.clone());
        }
        if resolved_hash.is_none() {
            // Match a learning unit by normalized course title.
            let probe = course_obj
                .as_ref()
                .map(|c| {
                    c.short_display_name
                        .clone()
                        .filter(|s| !s.trim().is_empty())
                        .unwrap_or_else(|| c.title.clone())
                })
                .unwrap_or_else(|| container.title.clone());
            let probe_key = normalize_key(&probe);
            if let Some((_, info)) = units.iter().enumerate().find(|(_, u)| {
                normalize_key(&u.name) == probe_key || normalize_key(&u.full_name) == probe_key
            }) {
                resolved_hash = Some(info.hash.clone());
            }
        }
        let effective_course_hash = resolved_hash
            .or_else(|| course_obj.as_ref().map(|c| c.hash.clone()))
            .unwrap_or_else(|| {
                units
                    .first()
                    .map(|u| u.hash.clone())
                    .unwrap_or_else(|| container.hash.clone())
            });

        // Subject info: prefer the resolved unit's parsed components, else parse the course title.
        let (subject_label, component, is_practical, subject_key) =
            if let Some(&ui) = unit_by_hash.get(&effective_course_hash) {
                let u = &units[ui];
                (
                    u.subject_label.clone(),
                    u.component.clone(),
                    u.is_practical,
                    normalize_key(&u.subject_label),
                )
            } else {
                let name = course_obj
                    .as_ref()
                    .map(|c| {
                        c.short_display_name
                            .clone()
                            .filter(|s| !s.trim().is_empty())
                            .unwrap_or_else(|| c.title.clone())
                    })
                    .unwrap_or_else(|| container.title.clone());
                let (base, comp) = parse_course_unit(&name);
                let practical = !comp.eq_ignore_ascii_case("lecture");
                let label = shorten_course_name(&base);
                (label.clone(), comp, practical, normalize_key(&label))
            };

        // XP & deadline (LMS halves earnable XP after the deadline).
        let raw_xp = item
            .earnable_xp
            .as_ref()
            .and_then(|x| x.earnable_points)
            .or(item.max_marks)
            .unwrap_or(0);
        let deadline = item.earnable_xp.as_ref().and_then(|x| x.deadline.clone());
        let is_past_deadline = deadline
            .as_deref()
            .and_then(|d| DateTime::parse_from_rfc3339(d).ok())
            .map(|dt| Utc::now() > dt.with_timezone(&Utc))
            .unwrap_or(false);
        let max_xp = if is_past_deadline { raw_xp / 2 } else { raw_xp };

        let total_q = item
            .course_user_assessment_mapping
            .as_ref()
            .and_then(|m| m.total_question_count)
            .or(item.total_questions)
            .unwrap_or(0);

        pending.push(PendingQuiz {
            hash: item.hash,
            title: if item.title.trim().is_empty() {
                "Quiz Assessment".to_string()
            } else {
                item.title
            },
            course_hash: effective_course_hash,
            subject_key,
            subject_label,
            component,
            is_practical,
            raw_xp,
            max_xp,
            is_past_deadline,
            deadline,
            total_questions: total_q,
            has_answers_in_db: false,
            solution_data: None,
        });
    }

    // 5. Cross-reference with newNewton's verified solutions (single batch call).
    let hashes: Vec<String> = pending.iter().map(|q| q.clean_hash()).collect();
    let solution_map = supabase
        .get_quizzes_by_hashes(&hashes)
        .await
        .unwrap_or_default();

    for q in &mut pending {
        let clean = q.clean_hash();
        if let Some(rec) = solution_map.get(&clean) {
            let has_answers = rec.has_answers_revealed && !rec.questions.is_empty();
            q.has_answers_in_db = has_answers;
            if has_answers {
                q.solution_data = Some(rec.clone());
            }
            if q.total_questions == 0 {
                q.total_questions = rec.total_questions.unwrap_or(0);
            }
        }
    }

    // 6. Drop placeholder quizzes with zero questions, then group by subject.
    pending.retain(|q| q.total_questions > 0);

    let mut group_map: BTreeMap<String, SubjectGroup> = BTreeMap::new();
    for q in pending {
        let entry = group_map
            .entry(q.subject_key.clone())
            .or_insert_with(|| SubjectGroup {
                key: q.subject_key.clone(),
                label: q.subject_label.clone(),
                quizzes: Vec::new(),
                lectures: Vec::new(),
                labs: Vec::new(),
            });
        entry.quizzes.push(q.clone());
        if q.is_practical {
            entry.labs.push(q);
        } else {
            entry.lectures.push(q);
        }
    }

    let sort_fn = |a: &PendingQuiz, b: &PendingQuiz| {
        b.has_answers_in_db
            .cmp(&a.has_answers_in_db)
            .then_with(|| a.title.cmp(&b.title))
    };

    let mut groups: Vec<SubjectGroup> = group_map.into_values().collect();
    for g in &mut groups {
        g.quizzes.sort_by(sort_fn);
        g.lectures.sort_by(sort_fn);
        g.labs.sort_by(sort_fn);
    }
    groups.sort_by(|a, b| a.label.cmp(&b.label));

    let total_pending = groups.iter().map(|g| g.quizzes.len()).sum();
    let solvable_count = groups
        .iter()
        .flat_map(|g| g.quizzes.iter())
        .filter(|q| q.has_answers_in_db)
        .count();

    Ok(QuizDashboard {
        total_pending,
        solvable_count,
        groups,
    })
}

// ============================================================================
// Lazy Submit engine (port of submitQuizWithSupabaseSolutions + background.js)
// ============================================================================

#[derive(Debug, Clone)]
pub struct LazySubmitSettings {
    pub enabled: bool,
    /// Base per-question delay in seconds (extension "delay" slider).
    pub base_delay_sec: f64,
    /// Random jitter applied as ±entropy around the base (extension "entropy").
    pub entropy_sec: f64,
}

impl Default for LazySubmitSettings {
    fn default() -> Self {
        Self {
            enabled: false,
            base_delay_sec: 15.0,
            entropy_sec: 5.0,
        }
    }
}

/// Shared control flags for a running submission batch — mirrors the
/// extension's `submissionState` (isPaused / isStopped / skipRemainingDelay).
#[derive(Clone, Default)]
pub struct SubmissionControl {
    pub pause: Arc<AtomicBool>,
    pub stop: Arc<AtomicBool>,
    pub skip_delay: Arc<AtomicBool>,
}

impl SubmissionControl {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_paused(&self) -> bool {
        self.pause.load(Ordering::Relaxed)
    }

    pub fn is_stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    pub fn toggle_pause(&self) {
        let cur = self.pause.load(Ordering::Relaxed);
        self.pause.store(!cur, Ordering::Relaxed);
    }

    pub fn fast_forward(&self) {
        self.skip_delay.store(true, Ordering::Relaxed);
        self.pause.store(false, Ordering::Relaxed);
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
        self.pause.store(false, Ordering::Relaxed);
    }
}

#[derive(Debug, Clone)]
pub struct QuizProgress {
    /// "starting" | "waiting" | "answering" | "submitting" | "done"
    pub stage: String,
    pub quiz_title: String,
    pub quiz_index: usize,
    pub quiz_total: usize,
    pub question_index: usize,
    pub question_total: usize,
    pub delay_sec: f64,
    pub remaining_sec: f64,
    pub is_paused: bool,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct QuizSubmitOutcome {
    pub assessment_hash: String,
    pub title: String,
    pub answered_count: usize,
    pub total_questions: usize,
    pub marks: Option<f64>,
    pub completed: bool,
}

/// Events emitted while a batch submission runs (mapped to BgMsg in the TUI).
#[derive(Debug, Clone)]
pub enum QuizSubmitEvent {
    Progress(QuizProgress),
    QuizFinished {
        hash: String,
        title: String,
        ok: bool,
        error: Option<String>,
    },
    BatchFinished {
        submitted: usize,
        total: usize,
        stopped: bool,
    },
}

// Tiny thread-local xorshift RNG so entropy doesn't need a new dependency.
thread_local! {
    static RNG_STATE: std::cell::Cell<u64> = std::cell::Cell::new(0);
}

fn rand_f64() -> f64 {
    RNG_STATE.with(|cell| {
        let mut x = cell.get();
        if x == 0 {
            x = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos() as u64)
                .unwrap_or(0x9E3779B97F4A7C15)
                ^ 0x9E3779B97F4A7C15;
        }
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        cell.set(x);
        let v = x.wrapping_mul(0x2545F4914F6CDD1D);
        ((v >> 11) as f64) / ((1u64 << 53) as f64)
    })
}

/// Port of `computeQuestionDelay`: `base ± random(0..entropy)`, clamped ≥ 0.1s.
pub fn compute_question_delay(base_delay_sec: f64, entropy_sec: f64) -> f64 {
    let base = base_delay_sec.max(0.0);
    let entropy = entropy_sec.max(0.0).min(base);
    if entropy == 0.0 {
        return base;
    }
    let r = rand_f64() * entropy;
    let sign = if rand_f64() < 0.5 { -1.0 } else { 1.0 };
    (base + sign * r).max(0.1)
}

fn emit_progress(on_event: &(dyn Fn(QuizSubmitEvent) + Send + Sync), p: QuizProgress) {
    on_event(QuizSubmitEvent::Progress(p));
}

/// True when the error chain bottoms out in a transport-level failure
/// (DNS, refused/reset connection, timeout) rather than an HTTP/business error.
/// Used to distinguish "internet is dead" from a real per-quiz failure.
pub fn is_connectivity_error(err: &anyhow::Error) -> bool {
    for cause in err.chain() {
        if let Some(re) = cause.downcast_ref::<reqwest::Error>() {
            if re.is_connect() || re.is_timeout() || re.is_body() {
                return true;
            }
        }
        if let Some(ioe) = cause.downcast_ref::<std::io::Error>() {
            use std::io::ErrorKind as K;
            if matches!(
                ioe.kind(),
                K::ConnectionReset
                    | K::ConnectionAborted
                    | K::ConnectionRefused
                    | K::TimedOut
                    | K::BrokenPipe
                    | K::UnexpectedEof
                    | K::NotConnected
                    | K::HostUnreachable
                    | K::NetworkUnreachable
                    | K::NetworkDown
            ) {
                return true;
            }
        }
    }
    false
}

/// Polls the LMS and Supabase reachability probes every 2s until both
/// respond, the user stops the batch, or connectivity returns. Emits a
/// "waiting" progress event while offline so the UI can show the halt.
/// Returns `true` when connectivity is restored, `false` if stopped.
async fn wait_for_connectivity(
    client: &NewtonClient,
    supabase: &SupabaseClient,
    ctrl: &SubmissionControl,
    quiz_title: &str,
    quiz_index: usize,
    quiz_total: usize,
    on_event: &(dyn Fn(QuizSubmitEvent) + Send + Sync),
) -> bool {
    let mut waited_secs = 0u64;
    loop {
        if ctrl.is_stopped() {
            return false;
        }
        if client.is_reachable().await && supabase.is_reachable().await {
            emit_progress(
                on_event,
                QuizProgress {
                    stage: "resumed".to_string(),
                    quiz_title: quiz_title.to_string(),
                    quiz_index,
                    quiz_total,
                    question_index: 0,
                    question_total: 0,
                    delay_sec: 0.0,
                    remaining_sec: 0.0,
                    is_paused: false,
                    message: "Connection restored — resuming submission...".to_string(),
                },
            );
            return true;
        }
        waited_secs += 2;
        emit_progress(
            on_event,
            QuizProgress {
                stage: "waiting".to_string(),
                quiz_title: quiz_title.to_string(),
                quiz_index,
                quiz_total,
                question_index: 0,
                question_total: 0,
                delay_sec: 0.0,
                remaining_sec: waited_secs as f64,
                is_paused: false,
                message: format!(
                    "Internet disconnected — waiting to resume... ({}s)",
                    waited_secs
                ),
            },
        );
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
}

/// Pauseable, cancellable, skippable delay — port of `pauseableDelay` in
/// background.js. Reports progress ~10x/sec while waiting.
async fn pauseable_delay(
    target_ms: f64,
    ctrl: &SubmissionControl,
    quiz_title: &str,
    quiz_index: usize,
    quiz_total: usize,
    question_index: usize,
    question_total: usize,
    delay_sec: f64,
    on_event: &(dyn Fn(QuizSubmitEvent) + Send + Sync),
) -> Result<()> {
    let mut remaining_ms = target_ms;
    while remaining_ms > 0.0 {
        if ctrl.is_stopped() {
            bail!("SUBMISSION_STOPPED");
        }
        if ctrl.skip_delay.load(Ordering::Relaxed) {
            break;
        }
        if ctrl.is_paused() {
            emit_progress(
                on_event,
                QuizProgress {
                    stage: "waiting".to_string(),
                    quiz_title: quiz_title.to_string(),
                    quiz_index,
                    quiz_total,
                    question_index,
                    question_total,
                    delay_sec,
                    remaining_sec: remaining_ms / 1000.0,
                    is_paused: true,
                    message: format!("Paused ({:.1}s remaining)", remaining_ms / 1000.0),
                },
            );
            tokio::time::sleep(Duration::from_millis(200)).await;
            continue;
        }
        let step = remaining_ms.min(100.0);
        tokio::time::sleep(Duration::from_millis(step as u64)).await;
        remaining_ms -= step;
        emit_progress(
            on_event,
            QuizProgress {
                stage: "waiting".to_string(),
                quiz_title: quiz_title.to_string(),
                quiz_index,
                quiz_total,
                question_index,
                question_total,
                delay_sec,
                remaining_sec: (remaining_ms / 1000.0).max(0.0),
                is_paused: false,
                message: format!(
                    "Q {}/{} • Waiting {:.1}s before submit...",
                    question_index + 1,
                    question_total,
                    (remaining_ms / 1000.0).max(0.0)
                ),
            },
        );
    }
    Ok(())
}

/// Port of `submitQuizWithSupabaseSolutions`: honor code → attempt session →
/// per-question viewed ping + lazy delay + matched answer → finalize.
pub async fn submit_quiz_with_solutions(
    client: &NewtonClient,
    supabase: &SupabaseClient,
    quiz: &PendingQuiz,
    lazy: &LazySubmitSettings,
    ctrl: &SubmissionControl,
    quiz_index: usize,
    quiz_total: usize,
    on_event: &(dyn Fn(QuizSubmitEvent) + Send + Sync),
) -> Result<QuizSubmitOutcome> {
    let clean_assessment = quiz.clean_hash();
    let clean_course = quiz.clean_course_hash();
    if clean_assessment.is_empty() || clean_course.is_empty() {
        bail!("MISSING_IDENTIFIERS");
    }

    // 1. Resolve verified solutions (prefer the pre-fetched dashboard record).
    let mut db_questions: Vec<SupabaseQuestionItem> = quiz
        .solution_data
        .as_ref()
        .map(|d| d.questions.clone())
        .unwrap_or_default();
    if db_questions.is_empty() {
        emit_progress(
            on_event,
            QuizProgress {
                stage: "starting".to_string(),
                quiz_title: quiz.title.clone(),
                quiz_index,
                quiz_total,
                question_index: 0,
                question_total: 0,
                delay_sec: 0.0,
                remaining_sec: 0.0,
                is_paused: false,
                message: "Fetching solutions from newNewton database...".to_string(),
            },
        );
        match supabase.get_quiz_solutions(&clean_assessment).await {
            Ok(Some(rec)) => db_questions = rec.questions,
            Ok(None) => {}
            // Transport failure → propagate so the batch halts & waits for
            // reconnect instead of misreporting "no verified answers".
            Err(e) if is_connectivity_error(&e) => return Err(e),
            Err(_) => {}
        }
    }
    if db_questions.is_empty() {
        bail!("No verified answers found in database for this assessment.");
    }

    // 2. Open/resume the LMS attempt session (handles honor code internally).
    emit_progress(
        on_event,
        QuizProgress {
            stage: "starting".to_string(),
            quiz_title: quiz.title.clone(),
            quiz_index,
            quiz_total,
            question_index: 0,
            question_total: 0,
            delay_sec: 0.0,
            remaining_sec: 0.0,
            is_paused: false,
            message: "Opening quiz attempt session on LMS...".to_string(),
        },
    );
    let session = client
        .get_quiz_session(&clean_course, &clean_assessment)
        .await?;
    let live_questions: Vec<LiveQuizQuestion> = session.questions;
    if live_questions.is_empty() {
        bail!("Newton LMS returned 0 questions for this assessment attempt.");
    }
    let total_q = live_questions.len();

    // 3. Answer each question sequentially.
    let mut answered = 0usize;
    for (i, active_q) in live_questions.iter().enumerate() {
        if ctrl.is_stopped() {
            bail!("SUBMISSION_STOPPED");
        }

        // Register "viewed" state (non-fatal, mirrors the extension).
        if !active_q.hash.is_empty() {
            let _ = client
                .mark_question_viewed(&clean_course, &clean_assessment, &active_q.hash)
                .await;
        }

        // Lazy Submit delay before answering this question.
        if lazy.enabled && !ctrl.skip_delay.load(Ordering::Relaxed) {
            let delay_sec = compute_question_delay(lazy.base_delay_sec, lazy.entropy_sec);
            let delay_ms = (delay_sec * 1000.0).round();
            if delay_ms > 0.0 {
                emit_progress(
                    on_event,
                    QuizProgress {
                        stage: "waiting".to_string(),
                        quiz_title: quiz.title.clone(),
                        quiz_index,
                        quiz_total,
                        question_index: i,
                        question_total: total_q,
                        delay_sec,
                        remaining_sec: delay_sec,
                        is_paused: false,
                        message: format!(
                            "Q {}/{} • Waiting {:.1}s before submit...",
                            i + 1,
                            total_q,
                            delay_sec
                        ),
                    },
                );
                pauseable_delay(
                    delay_ms,
                    ctrl,
                    &quiz.title,
                    quiz_index,
                    quiz_total,
                    i,
                    total_q,
                    delay_sec,
                    on_event,
                )
                .await?;
            }
        }

        if ctrl.is_stopped() {
            bail!("SUBMISSION_STOPPED");
        }

        emit_progress(
            on_event,
            QuizProgress {
                stage: "answering".to_string(),
                quiz_title: quiz.title.clone(),
                quiz_index,
                quiz_total,
                question_index: i,
                question_total: total_q,
                delay_sec: 0.0,
                remaining_sec: 0.0,
                is_paused: false,
                message: format!("Answering question {}/{}...", i + 1, total_q),
            },
        );

        let matched_db = find_matching_db_question(active_q, &db_questions, i);
        let Some(db_q) = matched_db else {
            continue;
        };
        let answer_val = determine_answer_value(active_q, db_q);

        let marked_at = chrono::Utc::now().timestamp_millis();
        match client
            .save_quiz_question(
                &clean_course,
                &clean_assessment,
                &active_q.hash,
                Some(&answer_val),
                Some(&answer_val),
                Some(marked_at),
            )
            .await
        {
            Ok(_) => answered += 1,
            // Dead internet mid-quiz → abort so the batch waits & retries the
            // whole quiz rather than silently dropping answers.
            Err(e) if is_connectivity_error(&e) => return Err(e),
            Err(_) => {}
        }
    }

    if ctrl.is_stopped() {
        bail!("SUBMISSION_STOPPED");
    }

    // 4. Finalize the attempt.
    emit_progress(
        on_event,
        QuizProgress {
            stage: "submitting".to_string(),
            quiz_title: quiz.title.clone(),
            quiz_index,
            quiz_total,
            question_index: total_q,
            question_total: total_q,
            delay_sec: 0.0,
            remaining_sec: 0.0,
            is_paused: false,
            message: "Submitting finalized quiz...".to_string(),
        },
    );
    let result = client
        .finalize_quiz(&clean_course, &clean_assessment)
        .await?;

    let marks = result
        .get("marks")
        .or_else(|| {
            result
                .get("course_user_assessment_mapping")
                .and_then(|m| m.get("marks"))
        })
        .and_then(|v| v.as_f64());
    let completed = result
        .get("completed")
        .and_then(|v| v.as_bool())
        .unwrap_or(true);

    Ok(QuizSubmitOutcome {
        assessment_hash: clean_assessment,
        title: quiz.title.clone(),
        answered_count: answered,
        total_questions: total_q,
        marks,
        completed,
    })
}

/// Sequential batch runner — port of `runBackgroundSubmission`. Only quizzes
/// with verified answers are submitted; each outcome is reported via events.
pub async fn run_submission_batch<F>(
    client: &NewtonClient,
    supabase: &SupabaseClient,
    quizzes: Vec<PendingQuiz>,
    lazy: LazySubmitSettings,
    ctrl: SubmissionControl,
    on_event: &F,
) where
    F: Fn(QuizSubmitEvent) + Send + Sync,
{
    let total = quizzes.len();
    let mut submitted = 0usize;
    let mut i = 0usize;

    while i < quizzes.len() {
        let quiz = &quizzes[i];
        if ctrl.is_stopped() {
            break;
        }
        match submit_quiz_with_solutions(client, supabase, quiz, &lazy, &ctrl, i, total, on_event)
            .await
        {
            Ok(outcome) => {
                submitted += 1;
                i += 1;
                on_event(QuizSubmitEvent::QuizFinished {
                    hash: quiz.clean_hash(),
                    title: outcome.title,
                    ok: true,
                    error: None,
                });
            }
            Err(e) => {
                let msg = e.to_string();
                if msg == "SUBMISSION_STOPPED" || ctrl.is_stopped() {
                    break;
                }
                if is_connectivity_error(&e) {
                    // Internet dropped mid-submission: halt, poll until the
                    // LMS + Supabase are reachable again, then retry this
                    // same quiz (the LMS attempt session resumes server-side).
                    let restored = wait_for_connectivity(
                        client,
                        supabase,
                        &ctrl,
                        &quiz.title,
                        i,
                        total,
                        on_event,
                    )
                    .await;
                    if !restored {
                        break;
                    }
                    continue; // retry quizzes[i] — do not advance
                }
                i += 1;
                on_event(QuizSubmitEvent::QuizFinished {
                    hash: quiz.clean_hash(),
                    title: quiz.title.clone(),
                    ok: false,
                    error: Some(msg),
                });
            }
        }
    }

    on_event(QuizSubmitEvent::BatchFinished {
        submitted,
        total,
        stopped: ctrl.is_stopped(),
    });
}
