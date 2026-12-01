# Newton LMS Portal — System Architecture & UI/UX Overhaul Master Index

> **Document Status**: Production-Ready Architectural Reference  
> **Target Platform**: Newton LMS (`https://my.newtonschool.co`)  
> **Privacy Classification**: Strictly Anonymized & Sanitized (Zero sensitive student/auth data)  
> **Authoring Team**: Core Architecture & UI/UX Engineering  

---

## 1. Executive Summary & Overhaul Mission

The Newton School of Technology (NST) Learning Management System (LMS) portal (`https://my.newtonschool.co`) is the primary digital operating environment for students enrolled in the four-year undergraduate Computer Science & Artificial Intelligence (CS & AI) degree program. The platform centralizes day-to-day academic operations, including:

1. **Curricular Learning Units**: Synchronous live and asynchronous recorded video lectures with real-time classroom chat, downloadable instructor blackboard notes, and automated attendance logging.
2. **Auto-Graded Coding Assignments**: Integrated algorithmic problem solving powered by Monaco Editor and remote Judge0 execution clusters supporting multiple programming languages (Python 3.13, Java 21, C++20, C17, JavaScript).
3. **Timed Assessments & Quizzes**: Multiple-choice, multi-select, and numerical code-tracing evaluations featuring honor code acknowledgments, dynamic question shuffling, and draft auto-saving.
4. **Academic Progression & Governance**: Official provisional grade tracking via component weightage scorecards, degree milestone timelines, attendance tracking, and administrative leave/waiver requests.
5. **Campus Community & Gamification**: Cohort-wide Experience Points (XP) leaderboards, timeliness multipliers (`2x`), peer social walls, and student public portfolios.

### The UI/UX Overhaul Mission
While the existing portal is functionally comprehensive, it exhibits architectural friction: legacy CSS-in-JS runtime overhead (`styled-components`), fragmented navigation paradigms between dashboard tabs and subject workspaces, isolated window spawning for code editors and quizzes, and manual attendance calculation requirements.

This documentation suite establishes the **definitive blueprint for a comprehensive UI/UX and architectural overhaul**, modernizing the frontend into a high-performance, responsive, zero-latency desktop and mobile web application built with modern web primitives.

---

## 2. High-Level System Architecture

The Newton LMS ecosystem comprises client-side Single-Page Applications (SPAs), RESTful API gateways, distributed sandboxed code execution environments, real-time messaging buses, and the **newNewton** zero-overhead desktop companion layer.

```
+----------------------------------------------------------------------------------------------------+
|                                    STUDENT CLIENT INTERFACES                                       |
|                                                                                                    |
|  +--------------------------------+  +-------------------------------+  +-----------------------+  |
|  | Modern Web Application (SPA)   |  | newNewton Browser Extension   |  | newNewton macOS Suite |  |
|  | - Next.js App Router (React 19)|  | - Manifest V3 (Chrome/FF/Saf) |  | - Native SwiftUI Host |  |
|  | - Tailwind CSS v4 + Radix UI   |  | - Telemetry Neutralizer       |  | - Glanceable Widgets  |  |
|  | - Monaco Editor + KaTeX        |  | - 4-Tier Quiz Matcher         |  | - App Group Dual Sync |  |
|  +--------------------------------+  +-------------------------------+  +-----------------------+  |
+--------------------------------------------------+-------------------------------------------------+
                                                   | Authenticated HTTPS Requests
                                                   v
+----------------------------------------------------------------------------------------------------+
|                                      API & SERVICE GATEWAYS                                        |
|                                                                                                    |
|  +----------------------------------+  +--------------------------------+  +--------------------+  |
|  | Newton LMS RESTful API           |  | Judge0 Sandbox Cluster         |  | Firebase Realtime  |  |
|  | - Python / Django REST Framework |  | - Distributed Worker Nodes     |  | - Live Lecture     |  |
|  | - Bearer JWT Authentication      |  | - Base64 STDIN / STDOUT        |  |   Classroom Chat   |  |
|  | - Curricula, Quizzes, Grading    |  | - Resource Cgroups & Quotas    |  | - Live Event Bus   |  |
|  +----------------------------------+  +--------------------------------+  +--------------------+  |
|                                                                                                    |
|  +----------------------------------+  +--------------------------------+  +--------------------+  |
|  | Clean-Room Supabase LMS Archiver |  | Rust MCP Server (stdio RPC)    |  | Telemetry Engines  |  |
|  | - Public RLS Verified Solvers    |  | - Curriculum Scope Invariant   |  | - AWS ECS Collector|  |
|  | - Deno Edge Worker Submissions   |  | - Judge0 Pre-submission Grading|  | - OpenPanel Tracker|  |
|  +----------------------------------+  +--------------------------------+  +--------------------+  |
+----------------------------------------------------------------------------------------------------+
```

### 2.1 Architectural Invariants
1. **Parent Admin Course vs. Child Learning Course Hierarchy**:
   Academic content is partitioned into **Parent Admin Courses** (cohort containers like `Newton School of Technology'26 (CS+AI) - Semester 1`) and **Child Learning Courses** (individual subjects like `Problem Solving and Programming (PSP) - D`). Parent containers govern permissions, global leaderboards, scorecards, and timelines, while child containers govern specific modules, lectures, assignments, and quizzes.
2. **Session Persistence & Dual-Mode Saves**:
   All user inputs—whether code in the Monaco editor or option selections in timed assessments—must implement continuous draft auto-saving with optimistic UI updates. Network blips must never result in lost student progress.
3. **Strict Privacy & Token Security**:
   Client interfaces must never expose raw tokens, student identification numbers, or private hashes to third-party telemetry scripts. Diagnostic tracking must be strictly isolated from functional grading pipelines.

---

## 3. Master Route & Navigation Taxonomy

The portal routing architecture organizes all student activities into predictable URL patterns. During the overhaul, these routes map to nested layouts:

| Category | Route Pattern | Purpose & Description | Context / Layout Mode |
| :--- | :--- | :--- | :--- |
| **Root Gateway** | `/dashboard` | Legacy entrypoint; redirects to the student's active parent course container. | Root Shell |
| **Course Home** | `/course/<COURSE_HASH>/details` | Primary student dashboard: urgent deadlines, task carousels, performance meters. | Dashboard Mode |
| **Subject Root** | `/course/<COURSE_HASH>/details?tab=course&subject=<SUBJECT_ID>` | Entry into a specific child subject; defaults to the Overview subtab. | Subject Mode |
| **Subject Lectures** | `...&subject=<SUBJECT_ID>&subTab=Lectures` | Lecture history, attendance markers (`Attended` vs `Watched`), video notes. | Subject Mode |
| **Lecture Player** | `/course/<COURSE_HASH>/lecture/<LECTURE_HASH>` | Video.js media player, live chat stream, instructor slides, linked assignments. | Media Split-Pane |
| **Subject Assignments** | `...&subject=<SUBJECT_ID>&subTab=Assignments` | Auto-graded problem sets, algorithm topic tags, completion gauges, difficulty filters. | Subject Mode |
| **Subject Quizzes** | `...&subject=<SUBJECT_ID>&subTab=Quiz` | Conceptual multiple-choice assessments, revision quizzes, score breakdowns. | Subject Mode |
| **Subject Contests** | `...&subject=<SUBJECT_ID>&subTab=Contest` | Timed coding contests, semester midsem/endsem coding papers, contest standings. | Subject Mode |
| **Mock Interviews** | `...&subject=<SUBJECT_ID>&subTab=Mock+Interviews` | Koyo AI conversational technical mock interviews and voice feedback. | Subject Mode |
| **Academic Scorecard** | `/course/<COURSE_HASH>/details?tab=scorecard` | Official provisional marks, component weightages, GPA, and attendance cutoff ratios. | Dashboard Mode |
| **Timetable Calendar** | `/course/<COURSE_HASH>/details?tab=calendar` | Weekly and monthly class schedule, lecture time intervals, and room allocations. | Dashboard Mode |
| **Student Requests** | `/course/<COURSE_HASH>/details?tab=my-requests` | Self-service portal for attendance waivers (medical/sports) and contest leave requests. | Dashboard Mode |
| **Milestone Timeline** | `/course/<COURSE_HASH>/timeline` | Sequential roadmap tracking degree onboarding, fee payments, and academic milestones. | Full Canvas |
| **Course Catalog** | `/my-tracks` | Comprehensive directory of active and historical enrolled programs and bootcamps. | Full Canvas |
| **Cohort Leaderboard** | `/course/<COURSE_HASH>/leaderboard` | Real-time cohort ranking based on earned XP with pagination and self-rank sticky bar. | Full Canvas |
| **Coding Playground** | `/playground/code/<PLAYGROUND_HASH>` | In-browser IDE: Monaco Editor, Judge0 runner, custom STDIN/STDOUT, problem statement. | Fullscreen Workspace |
| **Assessment Setup** | `/course/<COURSE_HASH>/assessment/<ASSESSMENT_HASH>/instructions` | Pre-quiz briefing: instructions, duration, honor code acceptance agreement. | Modal / Focused |
| **Active Assessment** | `/course/<COURSE_HASH>/assessment/<ASSESSMENT_HASH>` | Timed quiz runner: question palette, auto-saving choices, countdown timer. | Fullscreen Exam |
| **Assessment Result** | `/course/<COURSE_HASH>/assessment/<ASSESSMENT_HASH>/result` | Post-submission review: score breakdown, accuracy percentages, correct explanations. | Focused Review |
| **Community Feed** | `/feed` | Campus social wall: institutional updates, student achievements, video highlights. | Two-Column Social |
| **Student Profile** | `/user/<USERNAME>` | Public resume portfolio: verified skills, coding contest ratings, project showcases. | Full Canvas |
| **Profile Settings** | `/user/<USERNAME>?modal_type=<MODAL_TAB>` | Tabbed profile editor: general demographics, social handles, work experience. | Modal Dialog |
| **Global Contests** | `/contest/all` | University-wide competitive programming contest hub (live, upcoming, past). | Full Canvas |
| **Daily Practice** | `/question-of-the-day` | Daily algorithm puzzle with continuous streak maintenance and bonus XP. | Focused Workspace |

---

## 4. UI/UX Overhaul Strategy & Design Philosophy

The overhaul transforms the Newton LMS interface from a fragmented, server-rendered portal with high runtime overhead into a razor-sharp, distraction-free productivity engine for software engineering students.

### 4.1 Guiding Product Principles

```
+----------------------------------------------------------------------------------------------------+
|                                    CORE OVERHAUL PRINCIPLES                                        |
+----------------------------------+----------------------------------+------------------------------+
| 1. ZERO-LATENCY INTERACTION      | 2. UNIFIED WORKSPACE PARADIGM    | 3. TRANSPARENT ACADEMICS     |
| Sub-10ms UI state transitions.   | Eliminate context switching.     | Real-time combined lecture + |
| Optimistic updates on all user   | Problem statements, editor, and  | lab attendance safety rollups|
| inputs, pre-fetched route trees, | test runner exist in a cohesive, | with instant "classes you    |
| and zero-runtime CSS generation. | single-window split workspace.   | can skip" projections.       |
+----------------------------------+----------------------------------+------------------------------+
| 4. RESILIENT OFFLINE DRAFTS      | 5. DISTRACTION-FREE GRAUITY DARK | 6. OPEN EXTENSION SYNERGY    |
| Zero lost work. LocalStorage and | High-contrast, deeply ergonomic  | Seamless bi-directional      |
| IndexedDB dual-persistence for   | dark palette tailored for night  | parity with newNewton Chrome |
| all Monaco code and quiz radios. | coding, with crisp light mode.   | extension and macOS widgets. |
+----------------------------------+----------------------------------+------------------------------+
```

### 4.2 Current Portal Bottlenecks vs. Overhaul Solutions

| Current Bottleneck | Technical Root Cause | Overhaul Architectural Solution |
| :--- | :--- | :--- |
| **Flash of Unstyled Content & Slow First Paint** | Heavy client-side JS bundle with Emotion/Styled-Components runtime style injection. | Migrate to **Next.js 15 App Router** with React Server Components (RSC) and **Tailwind CSS v4** for zero-runtime CSS. |
| **Disjointed Window Spawning** | Coding assignments and quizzes launch in separate browser tabs via `window.open`, losing navigation context. | Implement a **unified full-screen in-app workspace** with floating breadcrumbs and instant modal minimization. |
| **Laggy Filtering & Empty Table States** | Every filter chip click triggers an un-debounced network roundtrip (`limit=10&offset=0`). | Pre-fetch and cache module problem sets in **TanStack Query** memory; execute full-text search and filtering **locally in < 1ms**. |
| **Siloed Attendance Metrics** | Students must cross-reference disparate rows in the Scorecard table to calculate combined Lecture + Lab ratios. | Embed the **newNewton Attendance Engine** (`math.js` + `grouping.js`) directly into subject headers with dynamic skip/recovery meters. |
| **Intrusive Third-Party Telemetry** | Uncontrolled background trackers (CleverTap, Clarity, Sentry) increase memory pressure and input latency. | Route all necessary telemetry through a lightweight, opt-in client proxy while preserving developer privacy. |

---

## 5. Component Taxonomy & System Directory

The redesigned portal frontend is organized into six structured component layers:

```
newton-portal-ui/
├── 1. Layout Primitives (`components/layout/`)
│   ├── AppShell.tsx               # Top Header + Sidebar + Main Canvas wrapper
│   ├── TopHeader.tsx              # Batch switcher, XP counter, notifications, profile menu
│   ├── DualModeSidebar.tsx        # Dashboard vs. Subject Context navigation tree
│   ├── ScheduleRail.tsx           # Right-hand calendar rail with upcoming class cards
│   └── SplitWorkspace.tsx         # Draggable multi-pane layout for code & media views
├── 2. Data Display & Metrics (`components/display/`)
│   ├── CompletionBanner.tsx       # "Almost There!" urgent task carousel
│   ├── RadialProgressGauge.tsx    # Circular completion meters (Lectures, Assignments, etc.)
│   ├── AttendanceRollupCard.tsx   # Combined lecture+lab attendance with skip/recover math
│   ├── DataTable.tsx              # Sortable, filterable virtualized table with status icons
│   ├── MarkdownViewer.tsx         # Rendered problem statements with KaTeX math formatting
│   └── Badge.tsx                  # Difficulty tags, XP multipliers, and status indicators
├── 3. Code & Execution Engine (`components/editor/`)
│   ├── MonacoCodeEditor.tsx       # Core VS Code editor wrapper with language boilerplates
│   ├── LanguagePicker.tsx         # Runtime selector (Python 3.13, Java 21, C++20, etc.)
│   ├── ConsoleDrawer.tsx          # Tabbed STDIN, STDOUT, and STDERR execution logs
│   ├── TestCaseTriage.tsx         # Public vs. Hidden test case comparison grids
│   └── ExecutionStatsBar.tsx      # Runtime latency (s), peak memory (KB), and exit codes
├── 4. Assessment & Quiz Engine (`components/quiz/`)
│   ├── HonorCodeModal.tsx         # Anti-plagiarism agreement and test start gateway
│   ├── QuestionPalette.tsx        # Quick jump navigation grid (answered, flagged, pending)
│   ├── ChoiceRadioGroup.tsx       # Shuffled single-select MCQ cards with instant draft save
│   ├── NumericalPuzzleInput.tsx   # Monospace text input for code-tracing puzzle outputs
│   └── QuizTimerBar.tsx           # Sticky top countdown timer with auto-submit trigger
├── 5. Overlays, Drawers & Modals (`components/overlays/`)
│   ├── BatchSwitcherPopover.tsx   # Enrolled track selector with "Practice Hub" CTA
│   ├── NotificationsDrawer.tsx    # Push alerts, announcement pings, and grading feedback
│   ├── UserProfileDrawer.tsx      # Account summary, sign-out action, and theme toggle
│   ├── EditProfileModal.tsx       # 8-tab comprehensive student portfolio manager
│   ├── ConcernModal.tsx           # "Your Voice Matters" confidential reporting dialog
│   └── FeedbackDrawer.tsx         # "We're Listening" platform suggestions drawer
└── 6. Grauity Design Tokens (`styles/tokens/`)
    ├── colors.ts                  # Dark & Light semantic token scales
    ├── typography.ts              # Inter / JetBrains Mono font definitions
    ├── elevation.ts               # Shadow and z-index elevation planes
    └── transitions.ts             # Micro-interaction curves and animation durations
```

---

## 6. Documentation Suite Navigation Map

This master index introduces the four specialized technical manuals comprising the complete Newton LMS reverse-engineering and overhaul specification:

```
documentation/
├── INDEX.md                     # [THIS FILE] System overview, master route catalog, overhaul strategy
├── UI_UX_SPECIFICATION.md       # Exhaustive visual blueprint: screen layouts, Grauity tokens, modal state machines
├── MODULE_INTERACTIONS.md       # Deep workflow engines: Judge0 execution, 4-tier quiz matching, attendance math
├── API_SPECIFICATION.md         # 39 reverse-engineered REST endpoints: schemas, auth, payloads, error codes
└── validate_documentation.py    # Automated test suite enforcing schema completeness and 100% strict anonymization
```

### 6.1 Guide to Companion Specifications
- **`UI_UX_SPECIFICATION.md`**:  
  Consult this document for exact pixel-level layout specifications, ASCII wireframes, responsive breakpoints, the canonical Grauity color palette (Dark & Light), typography hierarchies, and complete state machine definitions for all 9 interactive modal dialogs and drawers.
- **`MODULE_INTERACTIONS.md`**:  
  Consult this document for deep procedural logic: the Judge0 Base64 execution lifecycle, public vs hidden test case grading triage, the 4-tier quiz question matching and option-shuffling resolution engine, draft auto-save debounce patterns, and the exact mathematical formulas governing attendance skip and recovery calculations.
- **`API_SPECIFICATION.md`**:  
  Consult this document for the complete backend integration guide: all 39 reverse-engineered endpoints organized into 9 subsystems (Auth, Curriculum, Attendance, Assignments, Playground, Quizzes, Social, Telemetry, and Supabase Archiver) with full HTTP headers, query parameters, request schemas, response models, and error states.
- **`validate_documentation.py`**:  
  The automated verification script that parses this documentation suite, verifies section coverage against architectural requirements, and executes a zero-tolerance privacy scan to guarantee no credentials or sensitive student identifiers are leaked.

---

## 7. Strict Privacy & Anonymization Invariants

To comply with educational data privacy regulations, internal security mandates, and open-source contribution guidelines, this entire documentation suite enforces **100% strict anonymization**.

### 7.1 Canonical Placeholder Dictionary
Whenever specific resources, users, or credentials are cited in examples or schemas, authors and contributors **must** employ these standard architectural placeholders:

| Real-World Data Type | Architectural Placeholder | Example Context |
| :--- | :--- | :--- |
| **Student Username / ID** | `<USER_ID>` or `<USERNAME>` | `@<USER_ID>`, `/user/<USERNAME>` |
| **Student Full Name** | `<USER_NAME>` | `"name": "<USER_NAME>"` |
| **Institutional Email** | `<USER_EMAIL>` | `student.<USER_ID>@nst.newtonschool.co` |
| **Parent Course Container Hash** | `<COURSE_HASH>` or `<PARENT_COURSE_HASH>` | `/course/<COURSE_HASH>/details` |
| **Child Subject Learning Hash** | `<SUBJECT_ID>` or `<LEARNING_COURSE_HASH>` | `?subject=<SUBJECT_ID>` |
| **Lecture Session Hash** | `<LECTURE_HASH>` | `/lecture/<LECTURE_HASH>` |
| **Video Recording Hash** | `<RECORDING_HASH>` | `?video_recording_hash=<RECORDING_HASH>` |
| **Coding Problem / Playground Hash**| `<PLAYGROUND_HASH>` or `<QUESTION_HASH>` | `/playground/code/<PLAYGROUND_HASH>` |
| **Quiz / Assessment Hash** | `<ASSESSMENT_HASH>` or `<QUIZ_HASH>` | `/assessment/<ASSESSMENT_HASH>` |
| **Bearer Authentication Token** | `<AUTH_TOKEN>` | `Authorization: Bearer <AUTH_TOKEN>` |
| **Client Secrets & Signatures** | `<CLIENT_SECRET>` | `client-secret: <CLIENT_SECRET>` |
| **Judge0 Token / Dispatch ID** | `<EXECUTION_TOKEN>` | `GET /submissions/<EXECUTION_TOKEN>` |

### 7.2 Programmatic Privacy Verification
No document in `/documentation/` is considered valid until it passes `validate_documentation.py`. The validator inspects every file for unauthorized hexadecimal tokens, active API credentials, real student login handles, or private course IDs, aborting with exit code `1` if any violation is detected.
