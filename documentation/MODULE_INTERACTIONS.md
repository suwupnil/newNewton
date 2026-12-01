# Module Interactions, State Machines & Operational Workflows Specification

> **Document Version**: 1.0.0 (Production Blueprint)  
> **Target System**: Newton School of Technology (NST) LMS Portal (`https://my.newtonschool.co`)  
> **Classification**: Core Architectural Reference & UI/UX Overhaul Specification  
> **Privacy & Sanitization Status**: 100% Anonymized — Standard architectural placeholders strictly enforced (`<USER_ID>`, `<USER_NAME>`, `<USER_EMAIL>`, `<COURSE_HASH>`, `<PARENT_COURSE_HASH>`, `<LEARNING_COURSE_HASH>`, `<ASSIGNMENT_HASH>`, `<QUESTION_HASH>`, `<QUIZ_HASH>`, `<PLAYGROUND_HASH>`, `<AUTH_TOKEN>`, `<EXECUTION_TOKEN>`).

---

## 1. Executive Summary & Architecture Overview

The Newton LMS portal is an interactive, data-dense Next.js single-page application (SPA) backed by Django REST Framework services, an isolated Judge0 code compilation cluster, Supabase PostgreSQL archivers, and background telemetry pipelines.

This document specifies the exact behavioral models, state machines, data flow sequences, mathematical formulations, client-side validation rules, edge cases, and error recovery strategies for the five core student-facing interactive modules:

```
+--------------------------------------------------------------------------------------------------+
| NEWTON LMS STUDENT INTERACTION TOPOLOGY                                                          |
|                                                                                                  |
| [ MODULE 1: COURSE CONTAINERS & TOPIC HIERARCHY ]                                                |
|  - Parent Admin Unit Course vs Child Learning Units Disambiguation                               |
|  - Recursive Syllabus Topic Tree & Breadcrumbs Navigation                                        |
|  - Video.js Media Delivery, Chapter Seeking & Attendance Heartbeat Pings                         |
|  - Instructor Notes Markdown & PDF Rendering Engine                                              |
|                                                                                                  |
| [ MODULE 2: ASSIGNMENTS & PROBLEM SOLVING ENGINE ]                                               |
|  - Paginated Data Table with Multi-Filter Facets & Attempt Badges                                |
|  - Problem Narrative Anatomy, KaTeX Math Formulas & Constraints                                  |
|  - Public Sample Test Cases vs Redacted Hidden System Test Suite                                 |
|  - Run Code vs Final Submit Pipelines, Autosave Debounce & 2x Timeliness Multipliers             |
|                                                                                                  |
| [ MODULE 3: QUIZZES & ASSESSMENTS ENGINE ]                                                       |
|  - Complete 8-Stage Assessment Lifecycle State Machine                                           |
|  - Honor Code Verification Modal & E179 Session Recovery                                         |
|  - Multi-Format Question Handling (MCQ, MSQ, Numerical Puzzles, Code Blocks)                     |
|  - Anti-Cheating Option-Shuffling Detection & 4-Tier Matching Resolution Engine                  |
|  - Drift-Compensated Countdown Timer, Warning Thresholds & Auto-Submission Finalization          |
|                                                                                                  |
| [ MODULE 4: CODING PLAYGROUND & JUDGE0 REMOTE RUNNER ]                                           |
|  - Monaco Split-Pane IDE, Language Selection & Hidden Function Scaffolding                       |
|  - Judge0 REST Pipeline: Base64 Payloads, Non-Blocking Submit & Polling with Exponential Backoff |
|  - Standard I/O Formatting, Compilation Error Parsing & Resource Metering                       |
|  - Observability Telemetry Interception (AWS ECS `editor_save_event` & OpenPanel Analytics)      |
|                                                                                                  |
| [ MODULE 5: USER SETTINGS, ATTENDANCE PAIRING & XP LEADERBOARDS ]                                |
|  - Student Profile & Portfolio Constraints (3-Lifetime Username Changes, Bio, Skills)           |
|  - Theory + Practical Lab Pairing Engine (Section Stripping, Practical Markers & Aliasing)       |
|  - Complete Attendance Mathematics: Combined Ratio, Skips Affordable & Recovery Classes          |
|  - Dynamic QR Attendance Validation with Geolocation Bounds                                      |
|  - Gamification Engine: XP Multipliers, Missed Lecture Streaks & Cohort Leaderboard Rankings     |
+--------------------------------------------------------------------------------------------------+
```

---

## 2. Module 1: Course Containers & Topic Hierarchy

### 2.1 Academic Hierarchy & Container Disambiguation

Newton LMS models a student's academic enrollment using a two-level nested course container architecture:
1. **Parent Admin Unit Course (`AdminUnitCourse`)**:
   - High-level degree or cohort container (e.g., `Newton School of Technology'26 (CS+AI) - Semester 1`).
   - Represents the macro administrative entity that manages overall academic standing, aggregate timetable schedules, master attendance summaries, and cohort-wide XP leaderboards.
   - Identified in API payloads by `is_parent_admin_unit_course == true` and `is_active_admin_unit_course == true`.
   - Primary route: `/course/<PARENT_COURSE_HASH>/details`
2. **Child Learning Unit Course (`LearningUnitCourse`)**:
   - Represents specific subject courses (e.g., `Problem Solving and Programming (PSP) - D`, `Mathematics I - D`, `Systems & AI Essentials - D`).
   - Academic subjects are frequently partitioned into two distinct learning units:
     - **Theory Lecture Unit**: Focuses on conceptual lectures, classroom attendance, and weekly revision quizzes.
     - **Practical / Lab Unit**: Focuses on hands-on coding labs, algorithm design assignments, and programming practicals.
   - Identified in API payloads as items within the `children_courses` or `learning_unit_courses` array.
   - Subject route: `/course/<PARENT_COURSE_HASH>/details?subTab=<SUBTAB>&tab=course&subject=<LEARNING_COURSE_HASH>`

#### Data Flow: Container Disambiguation & Hash Resolution
When a student or automated client navigates to a subject resource (such as an assignment question or quiz), the frontend must resolve whether the current context uses a Parent Admin Course Hash or a Child Learning Course Hash:

```
[Incoming Subject/Resource Request]
               |
               v
   Is HASH a Parent Admin Course?
        /              \
      Yes               No (Is Child Learning Course)
      /                  \
Check Active              Invoke Resolution Endpoint:
Program from:             GET /api/v1/course/h/<LEARNING_COURSE_HASH>/course_redirection_details/
GET /api/v2/course/all/applied/               |
      |                                        v
Locate child units in:        Extract Parent Admin Course Hash:
GET /api/v2/course/h/<PARENT_COURSE_HASH>/     response.admin_course_hash
    learning_course/all/?pagination=false      Extract Subject Learning Course Hash:
      |                                        response.learning_course_hash
      +------------------------+---------------+
                               |
                               v
               Context Fully Disambiguated:
               - Parent Hash: <PARENT_COURSE_HASH> (for Leaderboard, Schedule, Cohort)
               - Learning Hash: <LEARNING_COURSE_HASH> (for Lectures, Assignments, Quizzes)
```

#### Container Hierarchy JSON Schema Representation
```json
{
  "id": 1042,
  "hash": "<PARENT_COURSE_HASH>",
  "title": "Newton School of Technology'26 (CS+AI) - Semester 1",
  "is_parent_admin_unit_course": true,
  "is_active_admin_unit_course": true,
  "children_courses": [
    {
      "id": 2041,
      "hash": "<PSP_THEORY_HASH>",
      "title": "Problem Solving and Programming (PSP) - D",
      "course_type": "THEORY",
      "parent_course_id": 1042
    },
    {
      "id": 2042,
      "hash": "<PSP_LAB_HASH>",
      "title": "PSP Lab 1 - D",
      "course_type": "PRACTICAL",
      "parent_course_id": 1042
    },
    {
      "id": 2043,
      "hash": "<MATHS_THEORY_HASH>",
      "title": "Mathematics I - D",
      "course_type": "THEORY",
      "parent_course_id": 1042
    }
  ]
}
```

---

### 2.2 Syllabus & Topic Navigation Tree

Curriculum navigation inside a learning unit is organized as a hierarchical, multi-tiered topic tree fetched via `GET /api/v1/course/h/<LEARNING_COURSE_HASH>/topic/all/`.

#### Topic Tree Structure & Recursion
- **Root Level**: Broad curricular modules (e.g., `Module 1: Foundations of Programming`, `Module 2: Linear Data Structures`).
- **Subtopic Level**: Specific instructional units (e.g., `Topic 1.1: Control Structures & Iteration`, `Topic 1.2: Functional Recursion`).
- **Leaf Level**: Interactive instructional assets linked directly to lectures, assignment problem sets, and assessment quizzes.

```
TOPIC TREE VISUAL MODEL:
├── [Module 1: Foundations of Programming] (4 Lectures, 12 Assignments, 1 Quiz)
│   ├── [Topic 1.1: Conditionals & Branching]
│   │   ├── Lecture #1: Boolean Algebra & Branching Logic (80 min)
│   │   ├── Assignment: Leap Year Calculation (Easy, 20 XP)
│   │   └── Assignment: Quadrant Determination (Easy, 20 XP)
│   └── [Topic 1.2: Loops & Iteration Patterns]
│       ├── Lecture #2: While Loops & Invariant Maintenance (80 min)
│       ├── Lecture #3: Nested For Loops & Pattern Printing (80 min)
│       └── Assignment: Hollow Square Pattern (Medium, 40 XP)
└── [Module 2: Functions & Recursion]
    ├── [Topic 2.1: Stack Frames & Recursion Basics]
    │   ├── Lecture #4: Memory Layout of Call Stack (80 min)
    │   ├── Assignment: Recursive Fibonacci with Tracing (Medium, 40 XP)
    │   └── Quiz #1: Recursion & Scope Assessment (45 min, 100 XP)
```

#### Client-Side Tree State Management
- Each node maintains an expanded/collapsed state in client memory (persisted in `sessionStorage` per course hash).
- Nodes calculate cumulative completion progress:
  $$\text{Progress}_{\text{topic}} = \frac{\sum \text{Completed Items}}{\sum \text{Total Assigned Items}} \times 100\%$$
- Selecting a leaf node dynamically updates the active breadcrumb trail:
  `Course > <PARENT_TITLE> > <SUBJECT_TITLE> > <MODULE_NAME> > <TOPIC_NAME>`

---

### 2.3 Media Delivery Engine & Attendance Heartbeat Pings

#### Video Player Architecture (`Video.js`)
Video lectures are rendered via a customized `Video.js` player instance wrapped inside a React responsive container (`sc-video-container`).
- **Streaming Protocol**: Adaptive Bitrate Streaming via HLS (`.m3u8`) with automatic fallback to MP4 progressive downloads.
- **Playback Controls**:
  - Variable Playback Speeds: `0.5x`, `0.75x`, `1.0x` (Default), `1.25x`, `1.5x`, `1.75x`, `2.0x`.
  - Chapter Navigation: Seek markers rendered on the timeline scrubber corresponding to lecture syllabus subtopics.
  - Picture-in-Picture (PiP): Invokes browser-native `HTMLVideoElement.requestPictureInPicture()`.
  - Quality Switcher: Auto (ABR), `1080p`, `720p`, `480p`, `360p`.
  - Fullscreen: Leverages Fullscreen API with vendor-prefixed fallbacks.

#### Attendance Heartbeat Telemetry & Attribution
To verify student participation and attribute academic attendance, the client initiates a periodic heartbeat stream during playback:
1. **Cadence**: Fires every 60 seconds of active playback.
2. **Payload**: Dispatched via `POST /api/v2/course/h/<COURSE_HASH>/lecture/heartbeat/`:
   ```json
   {
     "lecture_hash": "<LECTURE_HASH>",
     "video_recording_hash": "<RECORDING_HASH>",
     "current_playback_time": 1845.2,
     "playback_rate": 1.25,
     "is_tab_active": true,
     "client_timestamp": 1731089600000
   }
   ```
3. **Attendance Classification**:
   - **Live Attendance (`Session Attended`)**: Recorded when the student participates in the live interactive stream during scheduled class hours. Awards the full `30 XP` base plus applicable streak multipliers.
   - **Asynchronous Attendance (`Session Watched`)**: Recorded when the student completes watching the recorded lecture video retroactively (minimum 85% of total run time). Awards `Session Watched` badge and educational credit, but live attendance bonus XP is forfeited.
   - **Missed Session**: Awarded `0/30 XP`. Automatically increments the student's missed lecture counter fetched via `GET /api/v2/course/h/<COURSE_HASH>/lecture/missed/`.

---

### 2.4 Instructor Lecture Notes & Auxiliary Materials

Lectures are accompanied by instructor artifacts accessible under the **Lecture Notes** tab:
- **File Types**: Blackboard whiteboard exports (PNG/JPEG), presentation slide decks (PDF), and code walk-throughs (Markdown).
- **Embedded Viewer**: PDFs are loaded using PDF.js inside a responsive modal with zoom controls (`50%` to `200%`), full-width fit, and page jump inputs.
- **Direct Download**: Authenticated download links generated via pre-signed CDN URLs with forced Content-Disposition:
  `GET /api/v2/course/h/<COURSE_HASH>/lecture/<LECTURE_HASH>/notes/download/`

---

### 2.5 Edge Cases, Loading States & Error Fallbacks

| Scenario | Trigger / Cause | Visual State | Recovery Behavior |
|---|---|---|---|
| **Missing Recording URL** | Lecture recently concluded; video transcode in progress on AWS MediaConvert. | Player displays banner: *"Lecture recording is currently processing. Available shortly."* | Client polls lecture metadata with 30-second backoff. Disables playback controls. |
| **Stream Disconnect** | Student network drops during live video broadcast. | Video displays centered spinning loader with: *"Reconnecting to live stream..."* | Player attempts 5 reconnect retries using exponential backoff (1s, 2s, 4s, 8s, 16s). On failure, prompts: *"Check internet connection or switch to audio-only."* |
| **Heartbeat Ping Failure** | Network timeout during periodic attendance heartbeat. | No disruptive UI alert shown to student. | Heartbeats are buffered in an in-memory queue and flushed in a batch upon the next successful ping. |
| **Invalid Child Hash** | Student accesses stale bookmark with outdated subject course hash. | Global error card: *"Course container not found."* | Client queries `/course_redirection_details/` to resolve the current active parent container and redirects automatically. |

---

## 3. Module 2: Assignments & Problem Solving Engine

### 3.1 Assignment Aggregation & Table Structure

The assignments module aggregates all programming challenges, algorithmic tasks, and homework assignments across the active learning unit.

#### Route: `/course/<PARENT_COURSE_HASH>/details?subTab=Assignments&tab=course&subject=<LEARNING_COURSE_HASH>`

```
+----------------------------------------------------------------------------------------------------+
| ASSIGNMENTS DASHBOARD                                                                              |
| Finish your pending assignments to improve your placement score              [23% | 51/222 Solved] |
|                                                                                                    |
| Filters: [Status: All v]  [Difficulty: All v]  [Topic: All v]  [Bookmarked Only: Off]  [Search...] |
+----------------------------------------------------------------------------------------------------+
| STATUS | QUESTIONS                | DIFFICULTY | XP EARNED | TOPICS             | SOLVED BY  | ACT |
+--------+--------------------------+------------+-----------+--------------------+------------+-----+
|  (✓)   | Multiplication Table     | Easy       | 2x 20/20  | Loops, Basic I/O   | 2,744 (99%)| [*] |
|  (✓)   | Sum in Range L to R      | Easy       | 2x 20/20  | Recursion, Math    | 3,843 (98%)| [ ] |
|  (~)   | Hollow Square Pattern    | Medium     | 0/40      | Nested Loops       | 2,514 (92%)| [ ] |
|  ( )   | Reverse Linked List      | Hard       | 0/80      | Linked Lists, Ptrs | 1,120 (45%)| [*] |
+----------------------------------------------------------------------------------------------------+
```

#### Attempt Status Badges & State Transitions
Assignments progress through four well-defined lifecycle states:

```
                  +---------------------------------------------------+
                  |                                                   |
                  v                                                   |
           [NOT_STARTED]                                              |
                  |                                                   |
                  | User opens playground / saves code                |
                  v                                                   |
            [IN_PROGRESS]                                             |
                  |                                                   |
                  | User submits solution                             |
                  v                                                   |
             [SUBMITTED]                                              |
             /         \                                              |
100% Passes /           \ Failures (< 100%)                           |
           v             v                                            |
       [PASSED]       [FAILED]                                        |
          |              |                                            |
          |              +--- User edits code & re-submits -----------+
          v
   (Full Marks & XP)
```

1. **NOT_STARTED (Status code `1`)**: Gray open circle. No submissions or saved drafts recorded on backend.
2. **IN_PROGRESS (Status code `2`)**: Amber half-filled circle. Source code draft exists, or student has executed "Run Code" against sample test cases.
3. **SUBMITTED (Status code `3`)**: Blue loading/syncing badge. Active grading evaluation job running on Judge0 cluster.
4. **PASSED**: Green verified checkmark (`file-verified-status-icon.svg`). 100% of hidden and sample test cases passed (`all_test_cases_passing == true`).
5. **FAILED**: Red warning indicator. At least one hidden test case failed (Wrong Answer, Time Limit Exceeded, Runtime Error). Displays ratio (e.g., `8/12 Passed`).

---

### 3.2 Problem Narrative Anatomy & LaTeX Mathematical Formatting

When an assignment is opened (`/playground/code/<PLAYGROUND_HASH>`), the left-hand pane presents a structured technical problem narrative rendered from markdown and LaTeX:

#### Problem Narrative Elements
1. **Title & Metadata Bar**: Question title, difficulty badge (`Easy` `#00B8A9`, `Medium` `#F6993F`, `Hard` `#E3342F`), maximum earnable XP (`20`, `40`, `80`), timeliness tag (`2x Active`), maximum execution time (`2.0s`), and memory ceiling (`256 MB`).
2. **Problem Description**: Clear algorithmic specification detailing background, problem statement, and goals.
3. **Input Format**: Precise specification of standard input lines, tokens, data types, and delimiter expectations.
4. **Output Format**: Exact specification of expected STDOUT structure, including whitespace, newline rules, and precision for floating-point values.
5. **Constraints**: Mathematical bounds rendered via **KaTeX** using delimiters (`$` for inline, `$$` for block):
   - Constraints formula examples:
     - $1 \le T \le 100$
     - $1 \le N \le 10^5$
     - $0 \le A[i] \le 10^9$
     - Time Limit: $2.0 \text{ seconds}$
     - Memory Limit: $256 \text{ MB}$
6. **Sample Test Cases**: Input blocks paired with corresponding output blocks, followed by detailed step-by-step explanations demonstrating how input maps to output.

---

### 3.3 Test-Case Architecture: Public Sample vs Hidden System Cases

Newton LMS strictly separates test cases into two tiers to prevent test-case hardcoding while giving actionable feedback:

```
+--------------------------------------------------------------------------------------------------+
| TEST-CASE ARCHITECTURAL SPECIFICATION                                                            |
+--------------------------+------------------------------------+----------------------------------+
| ATTRIBUTE                | PUBLIC SAMPLE TEST CASES           | HIDDEN SYSTEM TEST CASES         |
+--------------------------+------------------------------------+----------------------------------+
| Execution Trigger        | "Run Code" button click            | "Submit Solution" button click   |
| API Parameter            | `run_hidden_test_cases=false`      | `run_hidden_test_cases=true`      |
| Input Visibility         | Fully visible in UI console        | Strictly redacted (`null`)       |
| Expected Output Vis.     | Fully visible in UI console        | Strictly redacted (`null`)       |
| Student STDOUT Vis.      | Fully visible with line-by-line    | Redacted on failure to prevent   |
|                          | visual diff comparison             | reverse-engineering hidden tests |
| Evaluation Purpose       | Syntax, contract, and basic I/O    | Scale ($O(N)$ vs $O(N^2)$), edge |
|                          | verification                       | bounds, memory leaks, correctness|
| Grading Weight           | 0% (Diagnostic only)               | 100% of awarded assignment score |
+--------------------------+------------------------------------+----------------------------------+
```

---

### 3.4 Execution Lifecycles: Run Code vs Final Submit

```
====================================================================================================
PIPELINE A: "RUN CODE" WORKFLOW (Public / Custom Test Execution)
====================================================================================================
Student clicks "Run Code"
       |
       v
1. Client validates code is non-empty.
2. Extracts active code from Monaco Editor instance.
3. Encodes `source_code` and `stdin` as Base64 strings.
4. Dispatches POST to Judge0 cluster:
   `POST https://judge0-public.newtonschool.co/submissions/?base64_encoded=true&wait=false`
       |
       v
5. Receives `{ "token": "<EXECUTION_TOKEN>" }`.
6. Client enters polling loop (500ms interval):
   `GET https://judge0-public.newtonschool.co/submissions/<EXECUTION_TOKEN>?base64_encoded=true`
       |
       v
7. Status reaches terminal state (Accepted, TLE, Compilation Error, Runtime Error).
8. Client decodes Base64 `stdout`, `stderr`, and `compile_output`.
9. Renders output tab with diff visualization against Sample Output.
10. Assignment status remains unchanged.

====================================================================================================
PIPELINE B: "FINAL SUBMIT" WORKFLOW (Official Grading Against Hidden Test Suite)
====================================================================================================
Student clicks "Submit"
       |
       v
1. Dispatches PATCH to save code and trigger hidden grading:
   `PATCH /api/v1/playground/coding/h/<PLAYGROUND_HASH>/?run_hidden_test_cases=true`
   Payload: `{ "code": "<SOURCE_CODE>", "language_id": 71 }`
       |
       v
2. Server initiates batch execution job across all Hidden Test Cases on internal workers.
3. UI shifts to "Submissions" tab, showing animated progress bar: *"Evaluating hidden test cases..."*
4. Client polls grading endpoint:
   `GET /api/v1/playground/coding/h/<PLAYGROUND_HASH>/latest_submission/?username=<USER_ID>`
       |
       v
5. Response returns `LatestSubmissionResponse`:
   {
     "all_test_cases_passing": true,
     "number_of_test_cases_passing": 12,
     "total_test_cases": 12,
     "submission_score": 40.0,
     "submission_test_case_mappings": [...]
   }
       |
       v
6. Update Global State:
   - If 100% passed: Mark assignment PASSED (Green badge).
   - If deadline active: Award 2x XP (`40 XP` for Medium).
   - If past deadline: Award 1x XP (`20 XP` for Medium).
   - Trigger Confetti particle celebration animation.
   - Re-fetch total XP and leaderboard rank.
```

#### Autosave Debounce Mechanics
To prevent code loss without overloading backend databases:
- An in-memory dirty flag (`isDirty`) is set on Monaco `onDidChangeModelContent` events.
- A 1,500ms debounce timer is reset on every keystroke.
- Upon timer expiration, the client dispatches a silent background auto-save:
  `PATCH /api/v1/playground/coding/h/<PLAYGROUND_HASH>/?run_hidden_test_cases=false`
  Payload: `{ "code": "<CURRENT_EDITOR_CONTENT>", "language_id": <ACTIVE_LANG_ID> }`
- Header bar displays micro-indicator: *"Saving..."* -> *"All changes saved to cloud"*.

---

### 3.5 Edge Cases, Loading States & Error Handling

- **Monaco Worker Failed to Initialize**: Occurs when Cross-Origin Resource Sharing (CORS) blocks Web Worker instantiation. System gracefully downgrades to a lightweight CodeMirror 5 instance with basic syntax highlighting.
- **Infinite Loop / TLE During Run Code**: If user code enters `while(true)`, Judge0 terminates execution at $2.0 \text{ seconds} \times 2$ (wall time $6.0 \text{s}$) and returns Status `5` (Time Limit Exceeded). Console outputs: *"Execution timed out after 2.0s. Check loop termination conditions or algorithmic complexity."*
- **Network Interruption During Submit**: If network drops while polling `latest_submission/`, client retains the last submission attempt timestamp in `localStorage`. Once reconnected, queries `submission/` history to fetch the final verdict without consuming a re-submission quota.

---

## 4. Module 3: Quizzes & Assessments Engine

### 4.1 Assessment Lifecycle State Machine

The Quizzes & Assessments engine enforces a rigorous, tamper-resistant assessment lifecycle:

```
[1. DISCOVERY] ----------------> GET /api/v2/course/h/<COURSE_HASH>/assessment/all/
       |
       | User clicks "Attempt Quiz"
       v
[2. INSTRUCTIONS SCREEN] ------> GET .../assessment/h/<QUIZ_HASH>/instructions/
       |                         - Returns duration, total marks, integrity rules
       |                         - (If already started, server returns E179 -> Auto-Resume)
       |
       | User checks "I agree to honor code" + clicks "Start Test"
       v
[3. HONOR CODE AGREEMENT] -----> POST .../honor_code/  { "acknowledged": true }
       |
       | Success (HTTP 200/204)
       v
[4. ATTEMPT INITIALIZATION] ---> GET .../questions/?new_attempt=true
       |                         - Initializes server timer, allocates session ID
       v
[5. ACTIVE EXAM SESSION] <---------------------------------------------+
       |                                                               |
       +--> [Question Navigation Palette] (Direct Jump Q1 -> Q10)       |
       +--> [Option Selection / Text Input]                           |
       +--> [Continuous Draft Auto-Save] ------------------------------+
       |    POST .../question/  { "hash": "<Q_HASH>", "value": "C" }
       |
       | Trigger: User clicks "Submit Quiz" OR Timer expires (00:00:00)
       v
[6. SUBMISSION CONFIRMATION]
       | - Displays summary: "You have answered 8 of 10 questions. Confirm submit?"
       | User clicks "Yes, Submit" (or bypassed on timer expiry)
       v
[7. FINALIZATION & LOCK] ------> POST .../questions/?auto_submit=false
       | - Locks attempt session; prevents further modifications
       v
[8. RESULTS & EDITORIAL] ------> GET .../assessment/h/<QUIZ_HASH>/result/
         - Unlocks score breakdown, correct answers, and editorial explanations
```

---

### 4.2 Honor Code Modal & Integrity Enforcement

#### Instructions Route: `/course/<COURSE_HASH>/assessment/<QUIZ_HASH>/instructions`
- Displays assessment rules:
  - Total Questions (e.g., 15 questions).
  - Time Limit (e.g., 45 minutes).
  - Marking Scheme (e.g., +4 for correct, 0 for unattempted, -1 for incorrect if negative marking enabled).
  - Behavioral Policies: *"Do not switch browser tabs. Switching tabs more than 3 times will result in immediate disqualification."*
- **Honor Code Checkbox**:
  - Checkbox element: `<input type="checkbox" id="honor-code-consent">`
  - Label: *"I certify that I will complete this assessment independently, without secondary devices, unauthorized aids, or peer collaboration."*
  - Validation: "Start Assessment" button is strictly `disabled: true` until the checkbox is toggled.

#### Error Code E179 Handling (Resuming In-Progress Assessment)
If a student previously opened an assessment, closed the browser, and returns to the `/instructions` route:
- The server responds with `HTTP 400 Bad Request`:
  ```json
  {
    "error_code": "E179",
    "message": "you have already started assessment"
  }
  ```
- **Client Recovery Logic**: The frontend intercepts error code `E179`, bypasses the instructions screen, and immediately routes the student to the active exam session:
  `GET /api/v1/course/h/<COURSE_HASH>/assessment/h/<QUIZ_HASH>/questions/` (without `new_attempt=true`), seamlessly restoring the remaining exam time.

---

### 4.3 Question Formats & Components

The assessment engine supports four distinct interactive question formats:

#### Format 1: Single-Select Multiple Choice Questions (MCQ Type 1)
- **Prompt**: Text prompt containing optional code snippets (rendered in monospace font with syntax highlighting) or mathematical notation.
- **Choices**: Rendered as styled card choices (`A`, `B`, `C`, `D`, and optional `E`).
  - Active selection applies Teal border `#00B8A9` and fills the circular radio element.
  - Keyboard shortcut navigation: Pressing keys `1`-`4` or `A`-`D` selects the corresponding option.
- **Immediate Draft Dispatch**: Selecting any option immediately dispatches a background draft save request.

#### Format 2: Multi-Select Questions (MSQ Type 2)
- **Prompt**: Highlights tag pill: `[Select All That Apply]`.
- **Choices**: Square checkbox cards. Multiple options can be toggled simultaneously.
- **Serialization**: Saved as a comma-delimited string of option identifiers (e.g., `"A,C"`).
- **Grading**: Standard policy requires 100% match of all correct choices; partial credit is zero unless specified in assessment rules.

#### Format 3: Numerical / Puzzle / Fill-in-the-Blanks (Type 3)
- **Prompt**: Algorithmic code tracing problem (e.g., *"What is the exact decimal value output by the recursive function `compute(7, 3)`?"*).
- **Input Field**: High-visibility text input (`<input type="text" class="sc-numerical-input">`).
- **Client-Side Validation**:
  - Automatically strips leading and trailing whitespace on change.
  - Maximum input length enforced at 255 characters.
  - Rejects invalid characters when question metadata specifies integer or floating-point domain constraints.

#### Format 4: Embedded Code Execution Snippet (Type 4)
- **Prompt**: Mini-programming question embedded directly inside the assessment container.
- **Editor**: Embedded Monaco mini-editor with pre-filled template and localized Judge0 runner.

---

### 4.4 Shuffled Options Detection & 4-Tier Matching Engine

To prevent screen-sharing and collusion during exams, Newton LMS randomizes the presentation order of choices (`A`, `B`, `C`, `D`) for every student attempt. Automated archivers and client verification tools employ a **4-tier matching engine**:

```
+--------------------------------------------------------------------------------------------------+
| 4-TIER QUESTION MATCHING & OPTION-SHUFFLING RESOLUTION ENGINE                                    |
+--------------------------------------------------------------------------------------------------+
| Tier 1: Primary Match (MCQ Internal Hash)                                                        |
|   active_q.multiple_choice_question.hash == db_q.mcq_hash                                        |
|   -> If MATCH: Proceed to Option Shuffling Resolution                                            |
|   -> If NO MATCH: Fall through to Tier 2                                                         |
+--------------------------------------------------------------------------------------------------+
| Tier 2: Secondary Match (Attempt Response Mapping Hash)                                          |
|   active_q.hash == db_q.question_hash                                                            |
|   -> If MATCH: Proceed to Option Shuffling Resolution                                            |
|   -> If NO MATCH: Fall through to Tier 3                                                         |
+--------------------------------------------------------------------------------------------------+
| Tier 3: Tertiary Match (Normalized Prompt Text)                                                  |
|   clean_html_text(active_q.prompt) == clean_html_text(db_q.prompt)                               |
|   - Strip HTML tags (<p>, <span>, <code>, <br>)                                                  |
|   - Decode entities (&nbsp; -> ' ', &lt; -> '<', &gt; -> '>')                                    |
|   - Collapse multiple whitespaces & lowercase                                                    |
|   -> If MATCH (length > 10 chars): Proceed to Option Shuffling Resolution                        |
|   -> If NO MATCH: Fall through to Tier 4                                                         |
+--------------------------------------------------------------------------------------------------+
| Tier 4: Quaternary Fallback (Index Alignment)                                                    |
|   Match by 0-indexed sequence position: db_questions[index]                                      |
+--------------------------------------------------------------------------------------------------+
                                   |
                                   v
+--------------------------------------------------------------------------------------------------+
| OPTION-SHUFFLING RESOLUTION ALGORITHM                                                            |
+--------------------------------------------------------------------------------------------------+
| 1. Retrieve Canonical Solution from Database (e.g. Canonical Choice: "B").                       |
| 2. Extract Canonical Option Text associated with "B" (e.g. "O(N log N)").                        |
| 3. Iterate through Live Rendered Choices on Student Screen:                                      |
|      Choice A: "O(N^2)"                                                                          |
|      Choice B: "O(N)"                                                                            |
|      Choice C: "O(N log N)"  <--- TEXT MATCH DETECTED!                                           |
|      Choice D: "O(1)"                                                                            |
| 4. Translate Answer Value from Canonical "B" -> Live Shuffled "C".                              |
| 5. Dispatch Draft Save for Option "C".                                                           |
+--------------------------------------------------------------------------------------------------+
```

---

### 4.5 Timer Countdown, Warning Thresholds & Auto-Submission

The assessment countdown timer operates under strict drift-compensated client timing:

#### Timer Initialization
$$\text{Remaining Seconds} = \text{Duration} - (\text{Client Current Time} - \text{Attempt Started At})$$
To prevent client-side system clock manipulation from tampering with the exam duration:
1. The server returns its authoritative `server_timestamp` in the questions response payload.
2. The client calculates the offset:
   $$\Delta_{\text{clock}} = \text{server\_timestamp} - \text{Date.now()}$$
3. All subsequent second ticks are derived using high-resolution monotonic time:
   `performance.now()`.

#### Warning Thresholds & UI Visual States
- **Normal State ($> 5 \text{ minutes}$)**: Timer text rendered in neutral gray `#A0AEC0`.
- **Warning State ($< 5 \text{ minutes}$)**: Timer shifts to amber `#F6993F`; displays toast alert: *"5 minutes remaining. Please review your answers."*
- **Critical Urgency State ($< 1 \text{ minute}$)**: Timer shifts to bright red `#E3342F` with an animated pulsating effect (`animation: pulse 1s infinite`).
- **Expiry ($00:00:00$)**:
  1. The client immediately locks all input fields and option cards (`pointer-events: none`).
  2. Awaits completion of any in-flight background draft auto-save request.
  3. Dispatches the finalization request with `auto_submit=true`:
     `POST /api/v1/course/h/<COURSE_HASH>/assessment/h/<QUIZ_HASH>/questions/?auto_submit=true`
  4. Automatically redirects the student to the assessment result screen.

---

### 4.6 Draft Auto-Save vs Finalize Submission

```
+--------------------------------------------------------------------------------------------------+
| ASSESSMENT PERSISTENCE PROTOCOLS                                                                 |
+-------------------------------------+------------------------------------------------------------+
| FEATURE                             | CONTINUOUS DRAFT AUTO-SAVE                                 |
+-------------------------------------+------------------------------------------------------------+
| Endpoint                            | POST /api/v1/course/h/<C_HASH>/assessment/h/<Q_HASH>/      |
|                                     |      question/                                             |
| Payload                             | {                                                          |
|                                     |   "hash": "<QUESTION_HASH>",                               |
|                                     |   "value": "C",                                            |
|                                     |   "input_answer": null,                                    |
|                                     |   "client_marked_at": 1731089600000                        |
|                                     | }                                                          |
| Idempotency                         | Fully idempotent. Can be fired repeatedly safely.          |
| Failure Handling                    | Buffered in localStorage; retried automatically.           |
+-------------------------------------+------------------------------------------------------------+
| FEATURE                             | FINAL SUBMIT & LOCK                                        |
+-------------------------------------+------------------------------------------------------------+
| Endpoint                            | POST /api/v1/course/h/<C_HASH>/assessment/h/<Q_HASH>/      |
|                                     |      questions/?auto_submit=false                          |
| Payload                             | {} (Empty JSON object)                                     |
| Idempotency                         | Non-idempotent. Subsequent calls return HTTP 400.          |
| Consequence                         | Permanently locks attempt; computes final grade; awards XP.|
+-------------------------------------+------------------------------------------------------------+
```

---

### 4.7 Edge Cases, Offline Recovery & Error States

- **Mid-Assessment Browser Crash / Power Outage**: Every selected answer is buffered in `localStorage` under `newton_assessment_draft_<QUIZ_HASH>`. Upon reopening the browser, the client rehydrates the state and syncs any unsaved choices with the server.
- **Network Drop During Final Submission**: If the network drops when the user clicks "Submit Quiz", the client keeps the submission modal active with a retry button and an offline warning: *"Unable to reach server. Your answers are saved locally. Click retry once connection is restored."*
- **Accidental Tab Close Prevention**: The window attaches a `beforeunload` event listener while the assessment state is active:
  ```javascript
  window.addEventListener('beforeunload', (event) => {
    if (isAssessmentActive) {
      event.preventDefault();
      event.returnValue = 'You have an active assessment in progress. Leaving will not pause your timer.';
    }
  });
  ```

---

## 5. Module 4: Coding Playground & Judge0 Remote Execution Engine

### 5.1 Monaco / CodeMirror Workspace Architecture

The Newton coding playground provides a high-density, multi-pane integrated development environment:

```
+----------------------------------------------------------------------------------------------------+
| CODING PLAYGROUND WORKSPACE LAYOUT                                                                 |
+---------------------------------------------------+------------------------------------------------+
| LEFT PANE: PROBLEM SPECIFICATION                  | RIGHT PANE: MONACO CODE EDITOR                 |
|                                                   | Language: [Python 3.13 v]  Theme: [Dark v]     |
| [Problem]  [Submissions (3)]  [Discussions]       | Font: [14px v]  [Reset Code]  [Run]  [SUBMIT]  |
|                                                   |------------------------------------------------+
| Problem: Two Sum Problem                          |  1 | def two_sum(nums: list[int], target: int):|
| Given an array of integers nums and an integer    |  2 |     lookup = {}                       |
| target, return indices of the two numbers...      |  3 |     for i, num in enumerate(nums):     |
|                                                   |  4 |         diff = target - num            |
| Constraints:                                      |  5 |         if diff in lookup:             |
| $2 \le nums.length \le 10^4$                      |  6 |             return [lookup[diff], i]   |
| $-10^9 \le nums[i] \le 10^9$                      |  7 |         lookup[num] = i                |
|                                                   |  8 |     return []                          |
| Sample Input 1:                                   |------------------------------------------------+
| 4                                                 | BOTTOM PANE: RUNNER CONSOLE TABS               |
| 2 7 11 15                                         | [Sample Test Cases]  [Custom Input]  [Output]  |
| 9                                                 | STDIN:                                         |
| Sample Output 1:                                  | 4 \n 2 7 11 15 \n 9                            |
| 0 1                                               | STDOUT:                                        |
|                                                   | 0 1                                            |
| Execution Limit: 2.0s | Memory Limit: 256MB       | Status: Accepted (Status 3) | Time: 0.03s      |
+---------------------------------------------------+------------------------------------------------+
```

#### Hidden Execution Scaffolding
In competitive programming questions, student code is merged with hidden scaffolding before being dispatched to Judge0:
1. `pre_function_code`: Hidden standard library imports, class definitions, and input parsing from STDIN.
2. `function_code`: The user-editable function stub (e.g., `def solve(arr, n):`).
3. `post_function_code`: Hidden driver code that executes the function, verifies outputs, and prints results to STDOUT.
In **Full Program Mode**, students write the entire program from scratch, including `int main()` or `if __name__ == '__main__':`.

---

### 5.2 Supported Languages & Judge0 Runtime Environments

Newton LMS maps supported programming languages to specific Judge0 compiler IDs:

```
+----------------------------------------------------------------------------------------------------+
| LANGUAGE COMPILER & RUNTIME SPECIFICATION                                                          |
+------------------+-------------------------+-----------+----------------------+--------------------+
| LANGUAGE         | RUNTIME / COMPILER      | JUDGE0 ID | COMPILER FLAGS       | EXECUTION MODEL    |
+------------------+-------------------------+-----------+----------------------+--------------------+
| Python           | Python 3.13.1 (CPython) | 71        | None (Interpreted)   | CPython 3 VM       |
| Java             | OpenJDK 21.0.2          | 62        | javac -encoding UTF8 | JVM Bytecode       |
| C++              | GCC 13.2.0 (C++20)      | 54        | -O2 -std=c++20       | Native ELF Binary  |
| C                | GCC 13.2.0 (C17)        | 50        | -O2 -std=c17         | Native ELF Binary  |
| JavaScript       | Node.js v20.11.0        | 63        | None (V8 Engine)     | Node V8 JIT        |
| Rust             | Rustc 1.75.0 (2021)     | 73        | -O                   | Native ELF Binary  |
+------------------+-------------------------+-----------+----------------------+--------------------+
```

---

### 5.3 Judge0 REST Remote Execution Pipeline

#### 1. Payload Base64 Encoding
Judge0 requires source code and standard input to be Base64-encoded to guarantee binary-safe transport across HTTP gateways:
- Source code string is converted to UTF-8 bytes and encoded via Standard Base64.
- Custom STDIN input is similarly Base64 encoded.
- Prevents corruption of multi-line strings, escape sequences, quotes, and non-ASCII Unicode characters.

#### 2. Submission Dispatch (`POST`)
- **URL**: `POST https://judge0-public.newtonschool.co/submissions/?base64_encoded=true&wait=false`
- **Request Headers**:
  - `Content-Type: application/json`
  - `Authorization: Bearer <AUTH_TOKEN>`
- **Payload Schema**:
  ```json
  {
    "language_id": 71,
    "source_code": "ZGVmIHR3b19zdW0obnVtcw==",
    "stdin": "NAoyIDcgMTEgMTUKOQo=",
    "playground_hash": "<PLAYGROUND_HASH>",
    "cpu_time_limit": 2.0,
    "cpu_extra_time": 2.0,
    "wall_time_limit": 6.0,
    "memory_limit": 256000,
    "stack_limit": 64000,
    "max_processes_and_or_threads": 60,
    "enable_network": false,
    "number_of_runs": 1
  }
  ```
- **Response**: `{ "token": "<EXECUTION_TOKEN>" }`

#### 3. Polling Loop with Exponential Backoff
The client initiates a non-blocking polling loop to query execution status:
- Polling URL: `GET https://judge0-public.newtonschool.co/submissions/<EXECUTION_TOKEN>/?base64_encoded=true&wait=false`
- **Cadence**:
  - Initial poll: After 500ms.
  - Subsequent polls: Every 500ms with jitter, up to a maximum of 30 iterations (15.0 seconds total ceiling).
- **Status Codes**:
  - `1`: In Queue (Worker pending)
  - `2`: Processing (Compiling / Executing in sandbox)
  - `3`: Accepted (Execution completed successfully)
  - `4`: Wrong Answer (Output mismatched expected)
  - `5`: Time Limit Exceeded (CPU limit breached)
  - `6`: Compilation Error (Compiler returned non-zero exit code)
  - `7`: Runtime Error (SIGSEGV - Segmentation Fault)
  - `8`: Runtime Error (SIGXFSZ - File Size Limit Exceeded)
  - `9`: Runtime Error (SIGFPE - Floating Point Exception / Zero Division)
  - `10`: Runtime Error (SIGABRT - Aborted)
  - `11`: Runtime Error (NZEC - Non-Zero Exit Code / Unhandled Exception)
  - `12`: Runtime Error (Other)
  - `13`: Internal Error (Judge0 sandbox failure)
  - `14`: Exec Format Error

#### 4. Decoding & Rendering Outputs
Once status is $\ge 3$:
- The client decodes Base64 `stdout`, `stderr`, `compile_output`, and `message`.
- Strips trailing carriage returns (`\r\n` -> `\n`).
- Displays execution metrics: Execution time in seconds (e.g., `0.04s`), Peak memory usage (e.g., `9,216 KB`).

---

### 5.4 Telemetry Mirroring & Observability Emitters

During coding sessions, the portal emits real-time telemetry events to track coding patterns and copy-paste velocity:

#### Telemetry Emitters
1. **AWS ECS Telemetry Gateway**:
   - URL: `POST https://e1-0850197d5e074be58352ddc860645af6.ecs.us-east-1.on.aws/events?cee=no`
   - Event: `editor_save_event`
   - Payload:
     ```json
     {
       "event": "editor_save_event",
       "timestamp": 1731089600000,
       "properties": {
         "playground_hash": "<PLAYGROUND_HASH>",
         "username": "<USER_ID>",
         "language_id": 71,
         "char_count": 184,
         "client_source": "newton_editor_web"
       }
     }
     ```
2. **OpenPanel Tracking Gateway**:
   - URL: `POST https://openpanel-api.newtonschool.co/track`
   - Event: `editor_save`
   - Properties: `{ "playground": "<PLAYGROUND_HASH>", "language": 71 }`

#### Neutralization via newNewton Companion Extension
The newNewton extension actively intercepts these tracking endpoints via `telemetry-blocker.js` (MAIN execution world) and `rules.json` (declarativeNetRequest). Intercepted requests return synthetic HTTP 200 `{ "blocked": true, "status": "ok" }` responses to prevent unhandled React Promise rejections while eliminating tracking overhead and safeguarding student privacy.

---

### 5.5 Edge Cases, Execution Limits & Error Recovery

- **Memory Limit Exceeded (MLE)**: Triggered when dynamic allocation exceeds 256 MB (Status `11` or `12`). Console outputs: *"Memory Limit Exceeded. Check for memory leaks or excessive allocation of data structures."*
- **Compilation Error Handling**: When status `6` is returned, `compile_output` is decoded and parsed for line numbers (e.g., `Line 4: error: expected ';'`). The editor gutter dynamically highlights the offending line with a red error marker.
- **Judge0 Server Outage**: If the public Judge0 cluster returns HTTP 502/503, the client displays a banner: *"Remote code runner temporarily unavailable. Retrying with fallback execution cluster..."*

---

## 6. Module 5: User Settings, Attendance Pairing Math & XP Leaderboards

### 6.1 Student Profile & Portfolio Management

The student settings panel (`/user/<USER_ID>?modal_type=general`) manages personal identification, contact credentials, and the public portfolio.

#### Profile Fields & Validation Constraints
- **Username Change Rule**: Strictly limited to a maximum of **3 lifetime changes**. Microcopy warning: *"You can change the username only 3 times"*. Once 3 changes have been consumed, the input field is permanently disabled with a locked padlock icon.
- **First Name & Last Name**: Mandatory text fields (1 to 50 characters, letters and spaces only).
- **Email**: Read-only display of institutional email (`<USER_EMAIL>`). Uneditable by students.
- **Phone Number**: International E.164 phone number with country code selector.
- **Bio**: Maximum 500 characters. Displays live character counter (`412 / 500`).
- **Profile Picture**: Supports PNG, JPEG up to 5MB. Client-side canvas allows 1:1 circular cropping before multipart upload.
- **Portfolio Sections**: Social links (GitHub, LinkedIn, Portfolio), Technical Skills (tag pills), Projects, Work Experience, Education, and Certifications.

---

### 6.2 Theory + Lab Attendance Pairing & Normalization Engine

In degree programs, student curricula divide subjects into separate administrative learning units for **Theory Lectures** and **Practical Labs**. The newNewton attendance engine automatically pairs and normalizes these units into unified subject models:

#### 1. Section Suffix Stripping
Course titles frequently append administrative section identifiers (e.g., `- D`, `- B2`). The parsing engine strips these suffixes using the regular expression:
$$\text{SECTION\_RE} = \verb|^ (.*?) \s* [-–—] \s* ([A-Za-z0-9]+) $|$$
- Example: `"Problem Solving and Programming (PSP) - D"` $\to$ Base: `"Problem Solving and Programming (PSP)"`, Section: `"D"`.

#### 2. Practical Marker Extraction
Practical components contain standardized lab markers defined in `ATTENDANCE_SPEC.practicalMarkers`:
`Lab`, `Labs`, `Practical`, `Practicals`, `Prac`, `Tutorial`, `Tutorials`, `Workshop`, `Workshops`, `Recitation`.
The engine extracts practical markers using the regular expression:
$$\text{PRACTICAL\_RE} = \verb|^ (.*?) \s* [-–—:]? \s* \b(Lab|Practical|Tutorial|Workshop)\b \s* (\d*) \s* $|$$
- Example: `"PSP Lab 1 - D"` $\to$ Base: `"PSP"`, Marker: `"Lab"`, Index: `1`.

#### 3. Course Name Aliasing
Canonical full titles are mapped to concise student acronyms via the shared dictionary `COURSE_ALIASES`:
- `"Problem Solving and Programming"` $\to$ `"PSP"`
- `"Mathematics I"` / `"Mathematics-I"` $\to$ `"Maths I"`
- `"Systems and AI Essentials"` $\to$ `"S&AI"`
- `"Data Structures and Algorithms"` $\to$ `"DSA"`

#### 4. Grouping Algorithm (`groupUnits`)
1. Normalize all unit names: lowercase and collapsed whitespace (`normalizeKey`).
2. Identify all practical units whose base name matches a known theory unit or another practical unit.
3. Consolidate into a unified `SubjectGroup` containing:
   - `key`: Normalized lookup key (e.g., `"psp"`).
   - `label`: Full human-readable title (e.g., `"Problem Solving and Programming"`).
   - `shortLabel`: Shortened acronym (e.g., `"PSP"`).
   - `units`: Array of constituent learning units (`Theory Unit` + `Lab Unit`).

---

### 6.3 Complete Attendance Mathematics

Let a subject group consist of $n$ learning units. For each unit $i \in \{1, \dots, n\}$, let:
- $A_i$: Number of lectures attended by the student.
- $H_i$: Number of lectures held by the instructor.
- $T$: Target attendance threshold fraction ($T \in \{0.75, 0.80, 0.85\}$; default $T = 0.75$).
- $\varepsilon$: Floating-point stability epsilon ($\varepsilon = 10^{-9}$).

#### Formula 1: Combined Attendance Counts & Ratio
The total attended count $A$ and total held count $H$ are given by:
$$A = \sum_{i=1}^n \min(A_i, H_i), \quad H = \sum_{i=1}^n H_i$$
The combined attendance percentage $P$ is:
$$P = \begin{cases} \text{null} & \text{if } H = 0 \\ \frac{A}{H} & \text{if } H > 0 \end{cases}$$

#### Formula 2: Skips Affordable ($S$)
The number of upcoming consecutive classes a student can safely skip while keeping overall attendance strictly at or above the target $T$:
$$S = \max\left(0, \left\lfloor \frac{A}{T} + \varepsilon \right\rfloor - H\right)$$

*Mathematical Derivation*:
We require that after skipping $S$ future classes, the attendance remains $\ge T$:
$$\frac{A}{H + S} \ge T \iff A \ge T(H + S) \iff \frac{A}{T} \ge H + S \iff S \le \frac{A}{T} - H$$
Taking the largest non-negative integer yields:
$$S = \max\left(0, \left\lfloor \frac{A}{T} + \varepsilon \right\rfloor - H\right)$$

#### Formula 3: Classes to Recover ($R$)
When attendance falls below the target ($P < T$), the number of consecutive upcoming classes the student must attend to restore attendance to at least $T$:
$$\text{Deficit} = T \times H - A$$
$$R = \begin{cases} 0 & \text{if } \text{Deficit} \le \varepsilon \\ \left\lceil \frac{\text{Deficit}}{1 - T} - \varepsilon \right\rceil & \text{otherwise} \end{cases}$$

*Mathematical Derivation*:
Attending $R$ consecutive classes increases both attended and held by $R$:
$$\frac{A + R}{H + R} \ge T \iff A + R \ge T \cdot H + T \cdot R \iff R(1 - T) \ge T \cdot H - A$$
Since $T < 1$, we divide by $(1 - T)$:
$$R \ge \frac{T \cdot H - A}{1 - T} = \frac{\text{Deficit}}{1 - T}$$
Taking the ceiling with floating-point compensation yields:
$$R = \left\lceil \frac{\text{Deficit}}{1 - T} - \varepsilon \right\rceil$$

#### Formula 4: Term Projection & Unreachable Horizon
Let $R_{\text{rem}}$ be the scheduled remaining classes in the academic term. The maximum reachable attendance percentage $P_{\text{best}}$ is:
$$P_{\text{best}} = \frac{A + R_{\text{rem}}}{H + R_{\text{rem}}}$$
- If $P_{\text{best}} < T - \varepsilon$: Target is mathematically **unreachable** this term. UI displays critical red indicator: *"Target Unreachable"*.
- If $P_{\text{best}} \ge T - \varepsilon$: Maximum skips remaining in the term:
  $$S_{\text{term}} = \min\left(R_{\text{rem}}, \max\left(0, \left\lfloor A + R_{\text{rem}} - T(H + R_{\text{rem}}) + \varepsilon \right\rfloor\right)\right)$$

#### Attendance Waivers & Excused Absences
If a lecture has `attendance_waived == true` (medical leave, approved campus event):
- The lecture is completely excluded from both $A$ and $H$.
- Preserves the student's attendance percentage without penalty.

#### Dynamic QR Code Attendance Verification
- Route: `/mark_qr_code_attendance/<QR_TOKEN>`
- Physical classroom projectors display an ephemeral QR code rotating every 15 seconds.
- Student scans code via mobile browser; client transmits:
  ```json
  {
    "qr_token": "<QR_TOKEN>",
    "latitude": 28.4595,
    "longitude": 77.0266,
    "accuracy_meters": 12.4
  }
  ```
- Backend verifies geofence boundary ($\le 100 \text{ meters}$ of classroom coordinates) and marks lecture attended.

---

### 6.4 Gamification Engine: XP Scoring, Streaks & Leaderboards

#### 1. Experience Points (XP) Accrual Table
```
+----------------------------------------------------------------------------------------------------+
| XP ACCRUAL MATRIX                                                                                  |
+--------------------------+-------------------+----------------------------+------------------------+
| ACTIVITY                 | BASE XP           | TIMELINESS BONUS           | LATE PENALTY           |
+--------------------------+-------------------+----------------------------+------------------------+
| Live Lecture Attendance  | 30 XP             | Streak Multiplier (1.5x)   | 0 XP (Missed)          |
| Easy Assignment Problem  | 20 XP             | 2x Multiplier (40 XP)      | 1x Base (20 XP)        |
| Medium Assignment Problem| 40 XP             | 2x Multiplier (80 XP)      | 1x Base (40 XP)        |
| Hard Assignment Problem  | 80 XP             | 2x Multiplier (160 XP)     | 1x Base (80 XP)        |
| Weekly Revision Quiz     | 50 - 100 XP       | Full Question Marks        | -50% XP Deduction      |
| Timed Coding Contest     | 200 - 500 XP      | Rank-based Bonus XP        | No Late Submission     |
+--------------------------+-------------------+----------------------------+------------------------+
```

#### 2. Missed Lecture Streaks
- The student's consecutive attendance streak is tracked via `GET /api/v2/course/h/<COURSE_HASH>/lecture/missed/`.
- Attending 5 consecutive live lectures awards the *"Consistent Learner"* badge and triggers a `1.5x` XP boost on subsequent lecture attendance.
- Missing 2 consecutive lectures triggers an automated warning toast: *"You have missed 2 consecutive lectures in <SUBJECT_NAME>. Attend the next session to prevent falling below 75%."*

#### 3. Cohort Leaderboard Engine (`/course/<PARENT_COURSE_HASH>/leaderboard`)
- Queries cohort-wide ranking sorted by `total_experience_points` descending.
- Tie-breaking rules:
  1. Primary: Cumulative XP earned.
  2. Secondary: Total assignments passed with 100% test cases.
  3. Tertiary: Lowest cumulative runtime latency across passed submissions.
- **Persistent User Anchor**: While scrolling through leaderboard pages, a sticky bar remains anchored at the bottom of the viewport showing:
  `[Your Rank: #42]  <USER_NAME>  [Total: 8,734 XP]  [+240 XP to reach Rank #41]`

---

## 7. Cross-Module Verification, Validation Matrix & Failure Modes

### 7.1 Cross-Module Client Validation Matrix

```
+----------------------------------------------------------------------------------------------------+
| CLIENT-SIDE VALIDATION MATRIX                                                                      |
+-------------------+----------------------+-----------------------------+---------------------------+
| MODULE            | ACTION TRIGGER       | VALIDATION RULE             | FAILURE BEHAVIOR          |
+-------------------+----------------------+-----------------------------+---------------------------+
| 1. Containers     | Course Hash Select   | Hash must match regex       | Redirects to parent home; |
|                   |                      | `^[a-zA-Z0-9]{8,16}$`       | displays "Invalid Course" |
| 1. Video Player   | Seek Beyond End      | `target_time <= duration`   | Clamps seek to duration   |
| 2. Assignment     | "Run Code" Click     | Code must not be whitespace | Toast: "Code is empty"    |
| 2. Custom STDIN   | "Run Code" Click     | STDIN size $\le 64 \text{ KB}$ | Warns: "Input exceeds 64K"|
| 3. Honor Code     | "Start Test" Click   | `acknowledged == true`      | Button strictly disabled  |
| 3. Quiz Numerical | Option Input Blur    | Value $\le 255 \text{ chars}$ | Truncates & alerts user   |
| 4. Judge0 Submit  | Code Execution       | Language ID $\in \{50, 54,  | Rejects dispatch; prompts |
|                   |                      | 62, 63, 71, 73\}$           | language selection        |
| 5. Profile Edit   | Username Save        | Edits consumed $< 3$;       | Displays inline error:    |
|                   |                      | Alphanumeric 3-30 chars     | "Lifetime limit reached"  |
| 5. Attendance     | Target Select        | Target $\in (0, 1)$         | Reverts to default 0.75   |
+-------------------+----------------------+-----------------------------+---------------------------+
```

---

### 7.2 Failure Modes, Network Fallbacks & Offline Resilience

```
+----------------------------------------------------------------------------------------------------+
| RESILIENCE & RECOVERY STRATEGIES                                                                   |
+-------------------------+-----------------------------------+--------------------------------------+
| FAILURE MODE            | ROOT CAUSE                        | RESILIENT RECOVERY PATH              |
+-------------------------+-----------------------------------+--------------------------------------+
| Mid-Quiz Disconnection  | Network dropout or laptop sleep   | Answers cached in `localStorage`;    |
|                         | during active assessment          | background sync flushes on reconnect.|
| Token Expiration        | JWT session token expires during  | Global Axios interceptor catches 401;|
| (HTTP 401)              | long exam or coding session       | refreshes token or prompts modal login|
|                         |                                   | without unmounting active editor.    |
| Judge0 Cluster Timeout  | High concurrency during class lab | Client implements exponential backoff|
|                         | causes queue congestion           | polling up to 15s before fallback.   |
| CDN Asset Failure       | PDF.js or Monaco CDN failure      | Local pre-bundled fallback assets    |
|                         | due to ad-blocker or CDN outage   | initialized from `/public/vendor/`.  |
+-------------------------+-----------------------------------+--------------------------------------+
```

---

## 8. Summary of UI/UX Overhaul Specifications

To deliver a modern student experience during the upcoming frontend rebuild:
1. **Zero-Loss Persistence**: All code editors, quiz choices, and user form inputs must employ optimistic UI updates backed by `IndexedDB` and debounced cloud synchronization.
2. **Deterministic Timekeeping**: Assessment timers must always synchronize with authoritative server timestamps and execute on monotonic `performance.now()` clocks to prevent client drift.
3. **Transparent Sandboxing**: Code execution must provide clear, human-readable explanations of compilation errors, memory leaks, and timeout limits with line-highlighting in the editor.
4. **Actionable Attendance Metrics**: Replace raw attendance percentages with actionable skip thresholds ($S$) and recovery counts ($R$) directly on subject overview cards.
5. **Privacy Safeguards**: Decouple analytics telemetry from core operational endpoints, ensuring students maintain zero tracking overhead and sub-10ms UI interactions.

---

*(End of Module Interactions Specification)*
