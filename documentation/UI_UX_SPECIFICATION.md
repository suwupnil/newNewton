# Newton LMS Portal — Comprehensive UI/UX Overhaul Specification

> **Document Status**: Production-Ready UI/UX Blueprint & Engineering Design System  
> **Target Platform**: Newton LMS (`https://my.newtonschool.co`)  
> **Privacy Classification**: Strictly Anonymized & Sanitized (Zero sensitive student/auth data)  
> **Design System**: Grauity Design Tokens (Dark / Light)  

---

## 1. Document Overview & Overhaul Scope

This specification provides the exhaustive frontend engineering and user experience (UI/UX) blueprint for modernizing the Newton School of Technology (NST) LMS portal (`https://my.newtonschool.co`). It specifies every screen, global layout shell component, design token, data display grid, coding IDE pane, assessment runner, and interactive modal state machine across all student touchpoints.

### Key Objectives of the Overhaul
1. **Zero Runtime Style Overhead**: Replace Emotion/Styled-Components runtime style injection with Tailwind CSS v4 design tokens and accessible Radix UI primitives.
2. **Unified Navigation Shell**: Establish an unambiguous dual-mode sidebar (Root Dashboard vs Subject Course Context) with persistent breadcrumbs and zero navigation dead-ends.
3. **Consolidated Workspaces**: Eliminate jarring popup windows (`window.open`) for coding assignments and quizzes; integrate the Monaco Editor and assessment runners into cohesive, full-screen in-app workspaces.
4. **Instantaneous Client Interactions**: Leverage TanStack Query for optimistic updates and client-side problem caching, delivering sub-10ms table filtering, search, and choice selection.
5. **Integrated Academic Health**: Embed the `newNewton` combined Lecture + Lab attendance rollup directly into subject views, providing students with immediate, transparent skip/recovery projections.

---

## 2. Global Layout Shell Architecture

The user interface implements a 3-region responsive desktop layout shell consisting of:
1. **Top Header Bar**: Persistent across all portal views; hosts identity, global XP, notifications, and navigation drawers.
2. **Left Sidebar Navigation**: Operates in two distinct modes: **Root Dashboard Mode** and **Subject Course Context Mode**.
3. **Main Content Canvas & Right Rail**: High-density dynamic viewport with an optional right-hand calendar schedule rail.

```
+------------------------------------------------------------------------------------------------------------------+
| TOP HEADER: [Batch Selector v] [Gift]             [Total XP: 8,734 | Rank ^]   [Feed] [Bell (3)] [Avatar v]     |
+-------------------+--------------------------------------------------------------------------+-------------------+
| SIDEBAR           | BREADCRUMBS: Dashboard > Course Name > Subject Name > SubTab             | SCHEDULE RAIL     |
| (Dual-Mode)       +--------------------------------------------------------------------------+ (Upcoming Classes,|
|                   | MAIN CONTENT CANVAS                                                      |  Deadlines, &     |
| [Cohort Badge]    |                                                                          |  Calendar Cards)  |
| [Collapse Arrow]  | [Completion Status Banner / Urgency Carousel]                            |                   |
|                   |                                                                          | Today: 0 events   |
| * Home            | [Performance Radial Meters: Lectures | Assignments | Contests | Quizzes] |                   |
| * Subjects (Tree) |                                                                          | 10 TUE            |
| * Scorecard       | [Filter Toolbar: Search | Status v | Difficulty v | Topic v | Bookmarks]   | PSP - D           |
| * My Timeline     |                                                                          | Lecture           |
| * Calendar        | [Data Table / Problem Grid / Media Player]                               | 2:00 PM - 3:30 PM |
| * My Requests     |                                                                          | [View Details]    |
| * Leaderboard     |                                                                          |                   |
|                   |                                                                          | 11 WED            |
| ----------------- |                                                                          | Maths I - D       |
| * Share Concern   |                                                                          | Lab               |
| * Help & Support  |                                                      [Neo AI Assistant]  | 9:00 AM - 10:30 AM|
+-------------------+--------------------------------------------------------------------------+-------------------+
| FOOTER: Copyright © 2026 Incanus Technologies | Legal | Support | Terms | Privacy | Social Portfolio Handles       |
+------------------------------------------------------------------------------------------------------------------+
```

### 2.1 Top Header Bar Components

```
+------------------------------------------------------------------------------------------------------------------+
| [NST'26 CS+AI RU v]  [Gift Refer]      [XP: 8,734 | Leaderboard Unlocked ^]  [Feed Icon] [Bell (3)] [Avatar v]   |
+------------------------------------------------------------------------------------------------------------------+
```

- **Batch / Course Selector Button** (`sc-2588984a-0`):
  - Displays the active parent cohort name (e.g., `NST'26 CS+AI RU`).
  - *Click Action*: Opens the **Batch Switcher Popover** displaying:
    - Heading: *"Your Courses — Find your recently opened courses here"*.
    - "Show All" link navigating to `/my-tracks`.
    - List of enrolled programs with status pills (`Enrolled`, `Screening Passed`, `Waitlisted`).
    - Practice Hub Promotion Card: *"Improve your tech skills and excel in coding"* with direct action button.
- **Referral Rewards Button** (`.animated-refer-button`):
  - Displays a gift box icon with subtle pulse animation.
  - *Click Action*: Opens the campus ambassador and student referral modal.
- **Gamification & XP Widget** (`sc-12a0cb5c-1`):
  - Cumulative Experience Points display: Golden coin icon with numeric value (e.g., `8,734 XP`).
  - Gamification Badges:
    - `Leaderboard Unlocked`: Unlocked padlock icon indicating milestone eligibility.
    - `Rank Increased`: Dynamic green directional upward arrow indicating recent positive rank movement.
  - *Click Action*: Direct client-side transition to `/course/<COURSE_HASH>/leaderboard`.
- **Feed Icon Link** (`sc-50463acf-3`):
  - Direct link button to the campus social feed (`/feed`).
- **Notifications Bell Button** (`button[aria-label="Notifications"]`):
  - Bell icon with unread count badge overlay (e.g., `3`).
  - *Click Action*: Opens the **Notifications Drawer Popover** (`sc-9a1e7033-3`).
- **User Profile Dropdown** (`sc-d6ac4dda-6`):
  - Circular avatar thumbnail showing user photo or initials with a chevron.
  - *Click Action*: Opens the **User Profile Drawer** containing identity header, "Update Profile" CTA, track switcher, theme toggle, and sign-out button.

### 2.2 Dual-Mode Sidebar Navigation

The sidebar maintains state across two operational modes:

#### Mode A: Root Dashboard Mode (Default)
Active when the student is at the parent course level (`/course/<COURSE_HASH>/details`):
- **Header**: Enrolled Semester Cohort Badge (e.g., `S1'26 CS+AI RU • Enrolled`).
- **Collapse Toggle**: Arrow icon toggling sidebar between full width (`240px`) and icon-only collapsed mode (`64px`), stored in `localStorage: newton_sidebars_hidden`.
- **Navigation Tree**:
  1. `Home`: Dashboard overview with urgency carousels and health meters.
  2. `Subjects`: Collapsible accordion tree revealing all enrolled child learning units:
     - `Maths I - D`
     - `Maths I Lab 1 - D`
     - `PSP - D` (Problem Solving & Programming)
     - `PSP Lab 1 - D`
     - `S&AI - D` (Systems & AI Essentials)
     - `S&AI Lab 1 - D`
  3. `Scorecard`: Navigates to `?tab=scorecard`.
  4. `My Timeline`: Navigates to `/course/<COURSE_HASH>/timeline`.
  5. `Calendar`: Activates timetable schedule view (`?tab=calendar`).
  6. `My Requests`: Navigates to attendance/contest request hub (`?tab=my-requests`).
  7. `Leaderboard`: Navigates to `/course/<COURSE_HASH>/leaderboard`.
- **Sidebar Footer Actions**:
  - `Share a Concern`: Green icon button opening the confidential incident reporting modal.
  - `Help & Support`: Opens the student feedback drawer.

#### Mode B: Subject Course Context Mode
Activated whenever the student selects a specific child subject:
- **Top Navigation Bar**:
  - `Back To Home` button (`sc-2974f9d9-15`): Returns to root dashboard view (`?tab=course`).
  - **Subject Switcher Dropdown**: Displays active subject title with chevron; clicking opens quick-switcher to other semester subjects.
- **Subject Subtabs Menu**:
  1. `Overview`: Syllabus outline, announcements, instructor contact.
  2. `Lectures`: Recorded classroom videos, attendance indicators, notes.
  3. `Assignments`: Auto-graded programming problem sets and algorithm tags.
  4. `Quiz`: Revision tests and conceptual multiple-choice assessments.
  5. `Contest`: Semester exam coding papers and timed competitions.
  6. `Mock Interviews`: AI-proctored technical interview simulations.

### 2.3 Right-Hand Calendar Schedule Rail

Renders a 320px column alongside the main canvas on the dashboard:
- **Mini Date Card**: Header displaying *"Your schedule for the next days"*.
- **Event Summary Counter**: *"You have 0 events today"* (or active event count).
- **Upcoming Class Schedule Cards**:
  - Date & Day pill: e.g., `10 TUE`, `11 WED`.
  - Subject Code: e.g., `PSP - D`, `Maths I - D`.
  - Event Type Tag: `Lecture` (theory) vs `Lab` (practical).
  - Time Interval: `2:00 PM - 3:30 PM`.
  - CTA Action: `View` button opening classroom video room or details.

---

## 3. Grauity Design System Tokens

The visual foundation uses Newton School's proprietary **Grauity** design token library, supporting seamless runtime switching between Dark and Light modes.

### 3.1 Color Palette & Semantic Tokens

```
+-------------------+-----------------------+-----------------------+------------------------------------------+
| Token Name        | Dark Mode (Default)   | Light Mode            | Semantic Usage                           |
+-------------------+-----------------------+-----------------------+------------------------------------------+
| bgPrimary         | #16191D (RGB: 22,25,29) | #FFFFFF (RGB: 255...) | App shell canvas & primary background    |
| bgSecondary       | #0B0C0E (RGB: 11,12,14) | #F8F9FA (RGB: 248...) | Sidebar, navigation headers, rails       |
| bgCard            | #23282F (RGB: 35,40,47) | #FFFFFF (RGB: 255...) | Problem cards, metric containers, modals |
| bgCardSubtle      | #1C2026 (RGB: 28,32,38) | #F1F3F5 (RGB: 241...) | Table alternate rows, nested code boxes  |
| bgHover           | #30363D (RGB: 48,54,61) | #E9ECEF (RGB: 233...) | Interactive row hover, button hover      |
| border            | #30363D (RGB: 48,54,61) | #DEE2E6 (RGB: 222...) | Component boundaries, split pane gutters |
| textPrimary       | #FFFFFF (RGB: 255...) | #212529 (RGB: 33,37,41)| Primary headings, problem statements     |
| textSecondary     | #B2B9C7 (RGB: 178...) | #495057 (RGB: 73,80,87)| Subtitles, metadata, table headers       |
| textMuted         | #8C95A6 (RGB: 140...) | #6C757D (RGB: 108...)| Timestamps, placeholder text, hints      |
| brandPrimary      | #2989FF (RGB: 41,137) | #0066CC (RGB: 0,102)  | Primary CTAs, active tab underlines      |
| brandHover        | #61A8FF (RGB: 97,168) | #0052A3 (RGB: 0,82)   | Primary CTA hover, link focus            |
| success           | #20C997 (RGB: 32,201) | #28A745 (RGB: 40,167) | Solved checkmarks, attendance > cutoff   |
| warning           | #FBBF24 (RGB: 251...) | #FFC107 (RGB: 255...) | In-progress attempts, attendance warning |
| danger            | #FF6B6B (RGB: 255...) | #DC3545 (RGB: 220...) | Hard difficulty tag, attendance deficit  |
| orange            | #FB923C (RGB: 251...) | #FD7E14 (RGB: 253...) | Medium difficulty tag, deadline alerts   |
| purple            | #A78BFA (RGB: 167...) | #6F42C1 (RGB: 111...) | XP multiplier tags, special milestones   |
+-------------------+-----------------------+-----------------------+------------------------------------------+
```

### 3.2 Typography Scales

Primary font family for UI copy is **Inter, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif**.  
Code editor, terminal outputs, and numerical puzzles use **"JetBrains Mono", "Fira Code", monospace**.

| Token Scale | Font Size | Line Height | Font Weight | Usage Context |
| :--- | :--- | :--- | :--- | :--- |
| `display-1` | 32px (2.00rem) | 40px (1.25) | Bold (700) | Welcome banners, course title headings |
| `heading-1` | 24px (1.50rem) | 32px (1.33) | SemiBold (600) | Section titles, modal titles, scorecard header |
| `heading-2` | 20px (1.25rem) | 28px (1.40) | SemiBold (600) | Problem titles in playground, card titles |
| `heading-3` | 16px (1.00rem) | 24px (1.50) | Medium (500) | Subtab labels, table column headers |
| `body-1` | 14px (0.875rem)| 20px (1.43) | Regular (400) | Primary body text, table cells, form labels |
| `body-2` | 13px (0.8125rem)| 18px (1.38)| Regular (400) | Secondary metadata, filter chips, explanations |
| `caption` | 11px (0.6875rem)| 16px (1.45)| Medium (500) | XP multiplier badges, timestamps, tags |
| `code-mono`| 13px (0.8125rem)| 20px (1.54)| Regular (400) | Monaco code lines, STDIN/STDOUT consoles |

### 3.3 Border Radius, Elevations & Shadows

- `radius-sm`: `4px` — Used for filter chips, tag pills, small buttons.
- `radius-md`: `8px` — Used for problem table rows, input fields, dropdown menus.
- `radius-lg`: `12px` — Used for dashboard cards, code editor containers, modals.
- `radius-full`: `9999px` — Used for circular avatars, radial indicators, XP pills.
- `elevation-card`: `0 1px 3px rgba(0,0,0,0.12), 0 1px 2px rgba(0,0,0,0.24)`
- `elevation-modal`: `0 10px 25px -5px rgba(0,0,0,0.5), 0 8px 10px -6px rgba(0,0,0,0.5)`

### 3.4 Badge Styles & Indicators

- **Difficulty Pills**:
  - `Easy`: Green `#20C997` background at 15% opacity, solid `#20C997` text, font size 12px.
  - `Medium`: Orange `#FB923C` background at 15% opacity, solid `#FB923C` text.
  - `Hard`: Red `#FF6B6B` background at 15% opacity, solid `#FF6B6B` text.
- **XP Multiplier Badges**:
  - `2x Multiplier`: Purple `#A78BFA` gradient badge with coin icon, indicates submissions completed before deadline.
- **Status Icons**:
  - `Solved`: Green checkmark inside solid circle (`file-verified-status-icon.svg`).
  - `In Progress`: Amber clock icon (`0a568d419997457f9a3630c3cd98fdf7.svg`).
  - `Unattempted`: Neutral outline circle.

---

## 4. Screen-by-Screen UI/UX Specifications

### 4.1 Dashboard View (`/course/<COURSE_HASH>/details`)

The Dashboard is the student's central academic cockpit, aggregating urgent actions and performance health.

```
+------------------------------------------------------------------------------------------------------------------+
| DASHBOARD OVERVIEW                                                                                               |
|                                                                                                                  |
| +--------------------------------------------------------------------------------------------------------------+ |
| | ALMOST THERE!                                                                                   [2 / 5 Tasks]| |
| | "Just a couple more tasks and you'll be on track, Let's lock in!"                                            | |
| |                                                                                                              | |
| | +---------------------------+  +---------------------------+  +---------------------------+                  | |
| | | PSP - D • In Class        |  | S&AI - D • AI Mock        |  | PSP - D • Contest         |                  | |
| | | Recursion - In Class      |  | Python DSA Mock Interview |  | PSP Midsem Prep Contest   |                  | |
| | | Due: Nov 10, 2:01 PM      |  | Due: Nov 12, 11:59 PM     |  | Due: Nov 15, 6:00 PM      |                  | |
| | | [2x] [XP 40/40]           |  | [1x] [XP 100/100]         |  | [2x] [XP 160/160]         |                  | |
| | | [Solve Question ->]       |  | [Attempt Interview ->]    |  | [Solve Contest ->]        |                  | |
| | +---------------------------+  +---------------------------+  +---------------------------+                  | |
| +--------------------------------------------------------------------------------------------------------------+ |
|                                                                                                                  |
| +--------------------------------------------------------------------------------------------------------------+ |
| | YOUR PERFORMANCE                                        "X pending assignments, solve them to boost score"   | |
| |                                                                                                              | |
| |   (( 79% ))                 (( 33% ))                 (( 80% ))                 (( 66% ))                    | |
| |   89 / 112                  106 / 312                  41 / 51                   24 / 36                     | |
| |   LECTURES                  ASSIGNMENTS               CONTESTS                  QUIZZES                      | |
| +--------------------------------------------------------------------------------------------------------------+ |
|                                                                                                                  |
| +--------------------------------------------------------------------------------------------------------------+ |
| | YOUR LECTURES                       "Watch lectures till you get a good grip on topics"           [VIEW ALL] | |
| |                                                                                                              | |
| | +--------------------------------+  +--------------------------------+  +----------------------------------+ | |
| | | Maths I - D                    |  | PSP - D                        |  | S&AI - D                         | | |
| | | Circles & Tangents             |  | Dynamic Memory in C            |  | Architecture of Modern LLMs      | | |
| | | Duration: 01:20:00             |  | Duration: 01:20:00             |  | Duration: 01:20:00               | | |
| | | Date: Nov 5, 2026 • 30/30 XP   |  | Date: Nov 6, 2026 • 30/30 XP   |  | Date: Nov 7, 2026 • 30/30 XP     | | |
| | +--------------------------------+  +--------------------------------+  +----------------------------------+ | |
| +--------------------------------------------------------------------------------------------------------------+ |
+------------------------------------------------------------------------------------------------------------------+
```

#### Detailed Component Specifications:
1. **Urgency Banner ("Almost There! / A Few More!")**:
   - Dynamic motivational message: *"Just a couple more tasks and you'll be on track, Let's lock in!"*.
   - Task completion ratio meter (e.g., `2 / 5 Tasks Solved`).
   - Horizontal task carousel supporting smooth trackpad scroll.
   - Each card displays:
     - Subject tag (`PSP - D`, `Maths I - D`).
     - Task category (`In Class`, `Post Class`, `Contest`, `AI Mock Interview`).
     - Problem title.
     - Formatted deadline: `Nov 10th 2026, 2:01 pm`.
     - XP Status: Multiplier tag (`2x`), gold coin icon, earnable points fraction (`40/40`).
     - Action CTA: `Solve` (opens playground) or `Attempt` (opens quiz/interview).
2. **Performance Metrics Panel**:
   - Placement booster banner: *"X pending assignment questions, solve them to boost your placement score."*
   - Four radial completion meters:
     - `Lectures`: Attended sessions vs. held sessions (e.g., `79% (89/112)`).
     - `My Assignments`: Solved problems vs. total assigned (e.g., `33% (106/312)`).
     - `Contests`: Submitted contests vs. held (e.g., `80% (41/51)`).
     - `Quizzes`: Completed quizzes vs. assigned (e.g., `66% (24/36)`).
3. **Lecture Watchlist Section**:
   - Subhead: *"Watch the lectures till you get a good grip on all the topics"*.
   - `VIEW ALL` link switching directly to `?subTab=Lectures`.
   - Cards display video duration, syllabus topic tags, XP points earned (`30/30 XP`), and lecture broadcast date.

---

### 4.2 Subject Lectures View (`?subTab=Lectures`) & Media Player

Provides complete lecture archives, video playback, and attendance auditing.

```
+------------------------------------------------------------------------------------------------------------------+
| LECTURES • 18 Lectures                                                                [Attendance: 61% (11/18)]  |
| [Search lecture...] [Filter: Attended] [Filter: Watched] [Filter: Module v] [Filter: Topic v] [Filter: Bookmarked]|
+------------------------------------------------------------------------------------------------------------------+
| LECTURE                                          | ATTENDANCE               | XP EARNED                          |
+--------------------------------------------------+--------------------------+------------------------------------+
| 18 - Standard & General Form of Circle           | [✓ Attended]             | [XP Coin] 30/30                    |
| Maths I - D • Nov 5, 2026 • 01:20:00             | Live in classroom        | Full attendance XP                 |
|                                                  |                          |                                    |
| 17 - System of Circles and Radical Axis          | [Eye Watched]            | [XP Coin] 30/30                    |
| Maths I - D • Nov 3, 2026 • 01:20:00             | Watched recording        | Watched retroactively              |
|                                                  |                          |                                    |
| 16 - Introduction to Conic Sections              | [- Not Attended]         | [XP Coin] 0/30                     |
| Maths I - D • Oct 31, 2026 • 01:20:00            | Absent                   | Missed session                     |
+--------------------------------------------------+--------------------------+------------------------------------+
```

#### Lecture Media Player Workspace (`/course/<COURSE_HASH>/lecture/<LECTURE_HASH>`):
- **Responsive Split-Pane Layout**:
  - Left Player Pane (70% width):
    - Video.js custom player wrapper with play/pause, seek thumbnails, playback speed (`0.5x` to `2.0x`), captions, PiP, and fullscreen.
    - Title bar: Lecture number, topic narrative, delivery date, earned XP.
    - Subtabs below player:
      - `Assignments`: In-class quick coding problems tied directly to the lecture.
      - `Lecture Notes`: Downloadable instructor blackboard PDF exports and embedded document viewer.
  - Right Course Content Sidebar (30% width):
    - Chronological syllabus accordion of all 18 lectures.
    - Direct "Play" quick-switch buttons for continuous playback.

---

### 4.3 Subject Assignments View (`?subTab=Assignments`)

Aggregates all auto-graded algorithm problem sets for a specific subject.

```
+------------------------------------------------------------------------------------------------------------------+
| My Assignments — Finish pending assignments to boost placement score                 [23% | 51 / 222 Solved]     |
| [Search assignment...] [Status v] [Difficulty v] [Topic v] [Bookmarked]                                          |
+------------------------------------------------------------------------------------------------------------------+
| STATUS | QUESTIONS                | DIFFICULTY | XP EARNED | TOPICS             | SOLVED BY    | ACTIONS         |
+--------+--------------------------+------------+-----------+--------------------+--------------+-----------------+
|  [✓]   | Multiplication Table     | Easy       | [2x] 20/20| For Loop, Loops    | 3843 (98%)   | [Bookmark]      |
|  [✓]   | Sum in Range L to R      | Easy       | [2x] 20/20| Range(), Recursion | 3210 (95%)   | [Bookmark]      |
|  [ ]   | Hollow Square Pattern    | Medium     | 0/40      | Nested Loops       | 2514 (92%)   | [Bookmark]      |
|  [ ]   | N-Queens Backtracking    | Hard       | 0/60      | Recursion, Bitmask | 1102 (78%)   | [Bookmark]      |
+--------+--------------------------+------------+-----------+--------------------+--------------+-----------------+
```

#### Component & Field Specifications:
- **Completion Gauge Header**: Displays exact percentage and fraction (`23% | 51 / 222 Solved`).
- **Filter Toolbar**:
  - Full-text search input with instantaneous client-side debouncing (`150ms`).
  - Status popover: `All`, `Not Attempted`, `Attempted`, `Completed`.
  - Difficulty popover: `Easy`, `Medium`, `Hard`.
  - Topic popover: Syllabus tags (`Recursion`, `Bit Manipulation`, `Dynamic Programming`).
  - Bookmarked toggle: Single-click star filter.
- **Table Columns**:
  1. `STATUS`: Green verified badge (`file-verified-status-icon.svg`), amber in-progress clock, or blank unattempted.
  2. `QUESTIONS`: Clickable problem title. Clicking opens the Coding Playground.
  3. `DIFFICULTY`: Color-coded pill (`Easy` in green, `Medium` in orange, `Hard` in red).
  4. `XP EARNED`: Multiplier badge (`2x`), gold coin icon, earned/total score.
  5. `TOPICS`: Algorithmic concept tag pills.
  6. `SOLVED BY`: Social proof metric showing cohort student solves and pass rate (`3843 (98%)`).
  7. `ACTIONS`: Bookmark icon toggle (`far fa-bookmark` vs `fas fa-bookmark`).

---

### 4.4 Coding Playground IDE (`/playground/code/<PLAYGROUND_HASH>`)

A high-density developer environment featuring Monaco Editor, Judge0 runner, and testcase triage.

```
+------------------------------------------------------------------------------------------------------------------+
| [< Back]  Problem: Multiplication Table of N          [Python 3.13.1 v] [Editor Settings] [Run] [SUBMIT CODE]     |
| Easy • 2x Multiplier • 20/20 XP • Time: 2.0s • Mem: 256MB • Language: Python                                    |
+------------------------------------------------------------------+-----------------------------------------------+
| LEFT PANE: PROBLEM SPECIFICATION & SUBMISSIONS                   | RIGHT PANE: MONACO CODE EDITOR                |
|                                                                  |                                               |
| [QUESTION SPECIFICATION]  [SUBMISSION HISTORY (3)]               | 1  def print_table(n: int, i: int = 1) -> None|
|                                                                  | 2      """Recursively print multiplication""" |
| Problem Statement:                                               | 3      if i > 10:                             |
| Given a positive integer N, print its multiplication table from  | 4          return                             |
| 1 to 10. Each line should follow format: N x i = result          | 5      print(f"{n} x {i} = {n * i}")          |
|                                                                  | 6      print_table(n, i + 1)                  |
| Input Format:                                                    | 7                                             |
| A single integer N on the first line.                            | 8  if __name__ == '__main__':                 |
|                                                                  | 9      n = int(input().strip())               |
| Output Format:                                                   | 10     print_table(n)                         |
| Print 10 lines containing the formatted equations.               |                                               |
|                                                                  |-----------------------------------------------|
| Constraints (KaTeX):                                             | BOTTOM PANE: RUNNER CONSOLE                   |
| 1 <= N <= 10^4                                                   | [INPUT (STDIN)]  [OUTPUT]  [ERROR / COMPILER] |
|                                                                  |                                               |
| Sample 1:                                                        | Custom Input:                                 |
| Input: 5                                                         | 5                                             |
| Output:                                                          |                                               |
| 5 x 1 = 5                                                        | Standard Output:                              |
| 5 x 2 = 10 ...                                                   | 5 x 1 = 5                                     |
|                                                                  | 5 x 2 = 10 ...                                |
| [Insert Custom Input]  [Generate Expected Output]                | Status: SUCCESS (0.02s) | Memory: 8,420 KB    |
+------------------------------------------------------------------+-----------------------------------------------+
```

#### Detailed Submissions Tab & Test Case Triage:
When the student switches to the **SUBMISSIONS** tab or clicks **Submit Code**:
- Evaluates both **Sample / Public Cases** and **Hidden / System Test Cases**.
- **Public Cases**: Full input, student stdout, expected stdout, and line-by-line diff.
- **Hidden Cases**: Input/output redacted; outcome badges only:
  - `Passed` (Green checkmark, execution latency, memory peak).
  - `Wrong Answer` (Red alert, mismatch detected).
  - `Time Limit Exceeded (TLE)` (Exceeded 2.0s execution threshold).
  - `Runtime Error` (Non-zero exit code, stack trace decoded in Error console).
- Displays earned XP with `2x` multiplier if completed prior to the deadline.

---

### 4.5 Assessment & Quiz Runner (`/course/<COURSE_HASH>/assessment/<ASSESSMENT_HASH>`)

The timed evaluation interface for multiple-choice, multi-select, and numerical puzzle assessments.

```
+------------------------------------------------------------------------------------------------------------------+
| QUIZ: While Loop in Python (Quiz)                               [Timer: 00:24:18]  [Review (1)]  [SUBMIT QUIZ]   |
+------------------------------------------------------------------+-----------------------------------------------+
| QUESTION PALETTE (20 Questions)                                  | ACTIVE QUESTION 4 OF 20                       |
|                                                                  |                                               |
| [ 1✓] [ 2✓] [ 3✓] [ 4*] [ 5 ] [ 6 ] [ 7 ] [ 8 ] [ 9 ] [ 10]     | [ ] Mark for Review      [Clear Selection]    |
| [ 11] [ 12] [ 13] [ 14] [ 15] [ 16] [ 17] [ 18] [ 19] [ 20]     |                                               |
|                                                                  | What will be the output of the following code |
| Legend:                                                          | snippet?                                      |
| [✓] Answered (Green)   [*] Active (Blue Outline)                 |                                               |
| [ ] Unanswered (Gray)  [!] Flagged Review (Amber)                | ```python                                     |
|                                                                  | i = 1                                         |
|                                                                  | while i < 6:                                  |
|                                                                  |     if i == 3:                                |
|                                                                  |         break                                 |
|                                                                  |     print(i, end=" ")                         |
|                                                                  |     i += 1                                    |
|                                                                  | ```                                           |
|                                                                  |                                               |
|                                                                  | ( ) A. 1 2 3 4 5                              |
|                                                                  | (*) B. 1 2                                    |
|                                                                  | ( ) C. 1 2 3                                  |
|                                                                  | ( ) D. Infinite loop                          |
|                                                                  |                                               |
|                                                                  | [< Previous Question]   [Next Question >]     |
+------------------------------------------------------------------+-----------------------------------------------+
```

#### Detailed Assessment Lifecycle:
1. **Pre-Assessment Instructions & Honor Code** (`/instructions`):
   - Displays rules: Total questions, duration (e.g. 45 mins), negative marking policy.
   - Mandatory Checkbox: *"I agree to abide by the Newton School Code of Conduct and confirm all work will be my own."*
   - Start Test button is `disabled: true` until checked. Dispatches `POST .../honor_code/`.
2. **Active Runner State & Auto-Save**:
   - Every radio click or input change fires an immediate debounced `POST .../question/` draft save.
   - Answers are mirrored in `localStorage` under `session_assessment_<QUIZ_HASH>`.
3. **Question Formats**:
   - Single-select MCQ: Radio option cards with instant selection border.
   - Multi-select MSQ: Square checkbox cards.
   - Numerical/Puzzle Input: Monospace text field with automatic trimming.
4. **Final Submission Flow**:
   - Clicking `Submit Quiz` opens the confirmation dialog.
   - On confirmation, dispatches `POST .../questions/?auto_submit=false`, locks session, and redirects to `/result`.

---

### 4.6 Academic Scorecard View (`?tab=scorecard`)

Official academic marks, component weightages, and institutional attendance thresholds.

```
+------------------------------------------------------------------------------------------------------------------+
| SCORECARD • 3 Enrolled Degree Subjects                                                                           |
| "Marks Obtained, Total Marks, Weightages and Percentages are provisional and subject to change."                 |
+------------------------------------------------------------------------------------------------------------------+
| SUBJECT: Problem Solving and Programming (PSP - D)               Credits: 4.0 | GPA: - | Updated: 29 Sept, 3:25 PM |
|                                                                                                                  |
| COMPONENT ASSESSMENT TABLE:                                                                                      |
| COMPONENT                  | MARKS OBTAINED | TOTAL MARKS | PERCENTAGE (%) | CURRENT WEIGHT | FINAL WEIGHT       |
| Contest 1                  | 71.00          | 100.00      | 71.00%         | 10             | 10                 |
| Mid Semester Exam          | 85.00          | 100.00      | 85.00%         | 20             | 20                 |
| Contest 2                  | 90.00          | 100.00      | 90.00%         | 10             | 10                 |
| Class Participation        | 95.00          | 100.00      | 95.00%         | 20             | 20                 |
| Semester Final Exam        | -              | 100.00      | -              | -              | 40                 |
|                                                                                                                  |
| COMPONENT ATTENDANCE AUDIT:                                                                                      |
| COMPONENT                  | ATTENDED       | TOTAL HELD  | ATTENDANCE (%) | REQUIRED CUTOFF| STATUS             |
| PSP Lecture & Lab Combined | 24             | 30          | 80.00%         | 75.00%         | [✓ On Track (+2)]  |
+------------------------------------------------------------------------------------------------------------------+
```

---

### 4.7 Student Requests Center (`?tab=my-requests`)

Self-service center for official leave applications and attendance waivers.

- **Header**: Title `My Requests`, subhead *"Manage and track all your submitted user requests in one place"*.
- **Primary CTA**: `Raise a request` button.
- **Empty State**: Graphic illustration with copy: *"No requests raised yet"*.
- **Request Creation Modal**:
  - Selection Radios:
    1. `Attendance waiver`: Excused medical, sports, or university approved absence.
    2. `Missed Contest Request`: Official rescheduling or waiver for a missed competition.
  - Advisory Notice: *"Separate requests are required for attendance and contests, even for the same date."*
  - Form Steps: Request type -> Date range selection -> Reason narrative -> Proof document attachment (PDF/Image) -> Submit.

---

### 4.8 Milestone Timeline & My Tracks Catalog

#### Timeline (`/course/<COURSE_HASH>/timeline`):
Vertical sequential milestone progression tracker:
- `Step 1`: Application Form Filled [Completed ✓]
- `Step 2`: Preliminary Steps Cleared [Completed ✓]
- `Step 3`: Pre-course Training Completed [Completed ✓]
- `Step 4`: Course Fee Payment Verified [Completed ✓]
- `Step 5`: The Course (Active) -> Link CTA: `Take me to dashboard` (`/course/<COURSE_HASH>/details`).

#### Course Catalog (`/my-tracks`):
- Top Tabs: `Current Course` vs `Past Courses`.
- Program Cards: Cohort banner, student avatar, program title (e.g. `Newton School of Technology'26 (CS+AI) (RU)`), start date (`17 Aug 2026`), status pill (`Enrolled`), and `Continue Learning` button.

---

### 4.9 Cohort Leaderboard & Campus Community Feed

#### Leaderboard (`/course/<COURSE_HASH>/leaderboard`):
- Header: Program Title Cohort Leaderboard, Total participants count.
- Columns: `Rank`, `User` (avatar thumbnail + student name linked to `/user/<USERNAME>`), `Points` (XP).
- Pagination: 15 rows per page, numbered pagination buttons (`1`, `2`, `3` ... `29`, `Next`).
- Sticky Self-Rank Bar: Fixed bottom bar displaying logged-in student's current rank, total XP, and points required to overtake the preceding rank.

#### Community Feed (`/feed`):
- Two-Column Layout:
  - Left Feed Column:
    - Filter dropdown: `All Activity`, `Announcements`, `Following`.
    - Activity Cards: Author avatar (institutional logo or student), timestamp, rich-text markdown post, embedded HTML5 video player, like counter with heart toggle, share button.
  - Right Recommendation Column:
    - Promo banner: *"Know what your friends are up to! Follow them to stay updated"*.
    - "People you may know" recommendation cards with avatars, cohort tags, and `Follow` buttons.

---

### 4.10 User Profile & Public Portfolio (`/user/<USERNAME>`)

The student's professional resume builder and public coding portfolio:

```
+------------------------------------------------------------------------------------------------------------------+
| USER PROFILE & PORTFOLIO                                                                                         |
|                                                                                                                  |
| [Avatar]  <USER_NAME>                                                                [Edit Profile Button]       |
|           @<USER_ID> • 2 Followers • 2 Following • India [Flag]                                                  |
|                                                                                                                  |
| Cohort: NST'26 CS+AI Semester 1 | All Time Rank: #333 | Total Points: 8,734 XP                                   |
+------------------------------------------------------------------------------------------------------------------+
| PORTFOLIO SECTIONS:                                                                                              |
|                                                                                                                  |
| [1] Social & Coding Handles   | GitHub: @<USER_ID> | LeetCode: @<USER_ID> | Codeforces: @<USER_ID>               |
| [2] Contest History Graph     | Interactive rating progression chart across campus competitions                  |
| [3] Project Portfolio         | Title, tech tags (React, Rust), GitHub link, live demo URL                       |
| [4] Professional Experience   | Software Internships, freelance work, company name, dates                        |
| [5] Education History         | Newton School of Technology, B.Tech CS & AI, GPA                                 |
| [6] Verified Certificates     | Course completion certificates with verifiable credential URLs                   |
| [7] Technical Skills          | Tag pills: Python 3, Java, C++, PostgreSQL, Data Structures, Algorithms          |
| [8] Co-curricular & POR       | Club lead, hackathon organizer, positions of responsibility                      |
+------------------------------------------------------------------------------------------------------------------+
```

---

## 5. Modal & Drawer State Machines

Below is the state transition diagram for all 9 interactive modal dialogs and slide-over drawers across the portal:

```
+------------------------------------------------------------------------------------------------------------------+
|                                    MODAL & DRAWER STATE TRANSITIONS                                              |
|                                                                                                                  |
|  [Trigger Action]                  [Intermediate State]                   [Terminal State]                       |
|                                                                                                                  |
|  1. Click Batch Selector   ----->  Open Batch Switcher Popover   ----->  Select Track / Navigate / Dismiss       |
|  2. Click Bell Icon        ----->  Open Notifications Drawer     ----->  Click Item / Mark Read / Dismiss        |
|  3. Click User Avatar      ----->  Open Profile Drawer           ----->  Toggle Theme / Sign Out / Dismiss       |
|  4. Click "Edit Profile"   ----->  Open 8-Tab Modal (?modal_type)----->  Form Validation -> Save -> Update View  |
|  5. Click "Share Concern"  ----->  Open "Your Voice Matters"     ----->  Field Check -> Confidentially Submit    |
|  6. Click "Help & Support" ----->  Open "We're Listening" Drawer ----->  Draft Feedback -> Submit -> Toast       |
|  7. Click "Attempt Quiz"   ----->  Open Instructions & Honor Code----->  Check Agreement -> Launch Fullscreen    |
|  8. Click "Submit Quiz"    ----->  Open Submission Confirmation  ----->  "No" (Resume Exam) / "Yes" (Finalize)   |
|  9. Click Table Filter     ----->  Open Filter Popover Checklist ----->  Toggle Chips -> Apply / Clear All       |
+------------------------------------------------------------------------------------------------------------------+
```

### 5.1 Batch / Course Selector Popover
- **Trigger**: Click `#batch-selector-btn` in the top header.
- **State Machine**:
  - `IDLE` -> Click -> `OPEN`: Popover anchors beneath the header button.
  - Renders enrolled track cards with status badges (`Enrolled`, `Screening Passed`, `Waitlisted`).
  - Action 1: Click track -> Dispatches parent course switch, updates URL to `/course/<NEW_COURSE_HASH>/details`, closes popover.
  - Action 2: Click "Show All" -> Navigates to `/my-tracks`, closes popover.
  - Action 3: Click outside popover (backdrop) -> Transitions back to `IDLE`.

### 5.2 Notifications Drawer Popover
- **Trigger**: Click `button[aria-label="Notifications"]`.
- **State Machine**:
  - `IDLE` -> Click -> `OPEN`: Anchored dropdown drawer (`sc-9a1e7033-3`).
  - Fetches latest notification items from `/api/v1/user/notifications/`.
  - Empty State: Renders calm bell graphic with copy *"No new notifications"*.
  - Populated State: Renders notification items with category icon, timestamp, and unread dot.
  - Click on notification item -> Navigates to target resource, marks notification as read, closes drawer.

### 5.3 User Profile Drawer & Theme Switcher
- **Trigger**: Click User Avatar thumbnail in the top header.
- **State Machine**:
  - `IDLE` -> Click -> `OPEN`: Slide-down profile panel.
  - Displays: Student name, institutional email (`<USER_EMAIL>`), and avatar.
  - Action 1 ("Update Profile"): Navigates to `/user/<USERNAME>`, closes drawer.
  - Action 2 ("Theme Toggle"): Round button toggling between `sun-filled` and `moon-filled` icons:
    - Instant DOM mutation: `document.body.className = "grauity-theme-dark"` <-> `"grauity-theme-light"`.
    - Persists to `localStorage` under `theme-preference` and `app_theme_enabled`.
  - Action 3 ("Sign out"): Clears `auth-token` and `refresh-token` from cookies and local storage, redirects to `/login`.

### 5.4 8-Tab Edit Profile Modal
- **Trigger**: Click `Edit Profile` on `/user/<USERNAME>`.
- **URL Parameter Binding**: Appends `?modal_type=<TAB>` to the URL.
- **Tabs**:
  1. `general`: First Name*, Last Name, Username* (enforces strict rule: *"You can change the username only 3 times"*), Bio, Nationality, Gender, Date of Birth (`DD/MM/YYYY`), Phone (`+91`).
  2. `social_links`: GitHub, LinkedIn, Twitter, LeetCode, Codeforces URLs.
  3. `education`: Institution, degree, start/end year, CGPA.
  4. `experience`: Title, company, dates, description.
  5. `certificates`: Certificate title, issuing body, credential URL.
  6. `projects`: Project title, GitHub repo, live URL, tech stack tags.
  7. `skills`: Algorithmic and software skill tag picker.
  8. `co-curricular`: Leadership roles, clubs, achievements.
- **Validation Rules**: Mandatory fields cannot be empty; `Save` button is disabled until valid; successful save dispatches `PUT /api/v1/user/me/info/` and displays a success toast.

### 5.5 "Your Voice Matters" Incident Reporting Modal
- **Trigger**: Click green `Share a Concern` button in the sidebar footer.
- **State Machine**:
  - `IDLE` -> Click -> `OPEN_MODAL`: Center dialog overlay with dimmed backdrop.
  - Form Inputs:
    1. `Category of Concern*` (Dropdown: Academics, Facilities, Code of Conduct, Evaluation).
    2. `Where did this incident occur?*` (Text input).
    3. `When did this incident occur?*` (Date and time picker).
    4. `Name of Individuals Involved` (Optional text input).
    5. `Please tell us more*` (Multiline text narrative).
    6. `Acknowledgement Checkbox*`: *"By submitting this form, you agree that the information provided will be handled confidentially and in accordance with our policies."*
  - Validation: Submit button remains disabled until all 5 required fields and the checkbox are satisfied.
  - Submission: Dispatches confidential ticket to student welfare; transitions to `SUCCESS_STATE` displaying checkmark confirmation and auto-closes in 3 seconds.

### 5.6 "We're Listening" Feedback Drawer
- **Trigger**: Click `Help & Support` in the sidebar footer.
- **State Machine**:
  - `IDLE` -> Click -> `OPEN_DRAWER`: Right slide-over sheet.
  - Displays illustration `eb383293c69f42569e2be3e20cc51fde.png` and prompt: *"Please share any feedback you have about Newton School, Instructors, Mentors, the NS Platform or your studies or anything."*
  - Multiline text input with character counter.
  - Submit click -> Dispatches feedback to product team, shows toast *"Thank you for your feedback!"*, closes drawer.

### 5.7 Honor Code Acknowledgement Modal
- **Trigger**: Click `Attempt` on a timed quiz or contest.
- **State Machine**:
  - Opens instructions briefing with time limit and integrity guidelines.
  - Checkbox: *"I agree to abide by the Newton School Code of Conduct and confirm that all work submitted will be my own."*
  - Start Test CTA is strictly disabled until checkbox is checked.
  - Click dispatches `POST /api/v1/integrated_assessments/<COURSE_HASH>/h/<QUIZ_HASH>/honor_code/` and launches the full-screen exam runner.

### 5.8 Quiz Submission Confirmation Dialog
- **Trigger**: Click `Submit Quiz` inside the assessment runner.
- **State Machine**:
  - `ACTIVE_EXAM` -> Click `Submit Quiz` -> `CONFIRMATION_DIALOG`.
  - Heading: *"Confirm to Submit"*.
  - Warning Copy: *"Are you sure you want to submit the quiz? Once you click yes, you won't be able to edit your answers."*
  - Option 1 (`No`): Closes dialog, returns to active exam runner at the current question.
  - Option 2 (`Yes`): Dispatches `POST .../questions/?auto_submit=false`, transitions to `EVALUATING` spinner, locks attempt, and redirects to `/result`.

### 5.9 Table Filter Popovers
- **Trigger**: Click `Status`, `Difficulty`, or `Topic` filter chips above problem tables.
- **State Machine**:
  - Opens floating checklist popover with search filter within the popover.
  - Checkboxes toggle filter criteria.
  - Includes `Clear All` reset link and `Apply Filter` CTA.
  - Optimistically filters cached problem catalog in memory without triggering network latency.

---

## 6. Overhaul Component Hierarchy & State Management Architecture

```
+------------------------------------------------------------------------------------------------------------------+
|                                  STATE & DATA FLOW ARCHITECTURE                                                  |
|                                                                                                                  |
|      +-----------------------------------------------------------------------------------+                       |
|      | Next.js App Router Layout (`app/layout.tsx`)                                      |                       |
|      | - ThemeProvider (Grauity Dark / Light)                                            |                       |
|      | - QueryClientProvider (TanStack Query Cache)                                      |                       |
|      +-----------------------------------------+-----------------------------------------+                       |
|                                                |                                                                 |
|                 +------------------------------+------------------------------+                                  |
|                 |                                                             |                                  |
|                 v                                                             v                                  |
|  +------------------------------+                           +----------------------------------+                 |
|  | Persistent AppShell Layout   |                           | Global Zustand Client Stores     |                 |
|  | - TopHeader                  |                           | - useUserStore (Auth & Profile)  |                 |
|  | - DualModeSidebar            |                           | - useCourseStore (Active Subject)|                 |
|  | - ScheduleRail               |                           | - useEditorStore (Monaco State)  |                 |
|  | - ToastContainer             |                           | - useQuizStore (Auto-Save Queue) |                 |
|  +--------------+---------------+                           +-----------------+----------------+                 |
|                 |                                                             |                                  |
|                 v                                                             v                                  |
|  +---------------------------------------------------------------------------------------------+                 |
|  | Viewport Canvas (React Server Components + Hydrated Interactive Client Islands)             |                 |
|  | - DashboardView / SubjectLecturesView / CodingPlayground / AssessmentRunner / ScorecardView |                 |
|  +---------------------------------------------------------------------------------------------+                 |
+------------------------------------------------------------------------------------------------------------------+
```

### 6.1 State Management Strategy
1. **Server Cache (TanStack Query)**:
   - Manages all remote API entities: curriculum topics, assignment problem lists, quiz metadata, attendance rollups, and leaderboards.
   - `staleTime: 5 * 60 * 1000` (5 minutes) for static course topics.
   - `staleTime: 0` with background revalidation for active submission scores and notifications.
2. **Local Client Stores (Zustand)**:
   - `useEditorStore`: Tracks Monaco editor contents, selected language runtime (`Python 3.13`, `Java 21`), custom STDIN input, and console tab selection.
   - `useQuizStore`: Manages the active question index, choice selections, flagged review list, countdown timer ticks, and the debounced auto-save queue.
3. **Optimistic UI Updates**:
   - Marking a quiz radio button updates the question palette and radio card immediately before network acknowledgement.
   - Bookmarking an assignment immediately updates the table star icon while the `PATCH /bookmark/` request completes in the background.

---

## 7. Strict Privacy & Anonymization Audit Invariant

Every layout, mock screen, code snippet, and state machine in this specification complies with the strict anonymization mandate:
- All personal student usernames are sanitized to `<USER_ID>` or `<USERNAME>`.
- All student emails are sanitized to `<USER_EMAIL>`.
- All course identifiers are sanitized to `<COURSE_HASH>`, `<PARENT_COURSE_HASH>`, or `<SUBJECT_ID>`.
- All assessment, lecture, and coding playground tokens are sanitized to `<ASSESSMENT_HASH>`, `<LECTURE_HASH>`, `<PLAYGROUND_HASH>`, and `<AUTH_TOKEN>`.
- Zero credentials from `.env/auth.key` or real student accounts appear anywhere within this document.
