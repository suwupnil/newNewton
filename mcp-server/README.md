# newNewton — Unified CLI, TUI & MCP Server

A high-performance, low-memory toolkit written in **Rust** for Newton School of Technology (`my.newtonschool.co`). One binary gives you:

- An **interactive terminal dashboard (TUI)** for mess menu, attendance, quizzes, and assignments
- A **scriptable CLI** with JSON output for every feature
- A **Model Context Protocol (MCP) server** over stdio JSON-RPC that exposes coding assignments, remote Judge0 execution, curriculum scope analysis, student coding style emulation, automated grading, and Supabase-powered quiz solving to LLM agents

---

## 1. Capabilities & Feature Highlights

1. **Guaranteed Context Auto-Injection (`get_problem_details`)**:
   - **The Problem**: LLM agents inherently seek the shortest execution path to solve coding questions. When tasked to *"solve assignment X"*, standard agents bypass preparatory research tools (`get_course_scope` and `get_user_coding_style`) and jump directly into code writing and submission.
   - **The Solution**: `get_problem_details` automatically performs parallel asynchronous lookups (`tokio::join!`) and embeds both **Curriculum Scope Boundaries** and **Student Authentic Coding Style Guidelines** directly inside the problem response payload.
   - **Outcome**: The LLM agent receives syllabus boundaries, forbidden constructs, indentation rules, variable naming conventions, and sample accepted snippets on its very first tool call—making it impossible for the model to bypass your curriculum or style guidelines.

2. **Strict Course Scope & Syllabus Adherence (`get_course_scope`)**:
   - Discovers all enrolled subjects and lectures under the active parent admin course.
   - Extracts all taught topics, keywords, and curriculum boundaries.
   - Instructs LLM coding assistants to strictly adhere to what has been taught, preventing out-of-syllabus libraries or un-introduced constructs (e.g. Trees, Bit Manipulation, itertools).

3. **Student Coding Style Emulation (`get_user_coding_style`)**:
   - Inspects past solved assignments to extract the student's authentic coding habits.
   - Statically analyzes indentation (`4 spaces` vs `2 spaces` vs `Tabs`), variable naming conventions (`snake_case` vs `camelCase` vs concise single-letters), function structuring, comment density, and I/O patterns (`sys.stdin.read().split()` vs `input().split()`).
   - Ensures newly generated code blends indistinguishably with the student's past submissions to prevent AI heuristics and plagiarism flags.

4. **Pre-Submission Test Execution with Custom Input (`run_playground_code`)**:
   - Compiles and runs code against Newton School's Judge0 cluster.
   - Accepts custom `stdin` input before submitting to test custom edge cases.
   - Returns decoded `stdout`, `stderr`, compilation logs, memory usage (KB), and execution time (seconds).

5. **Automated Submission & Full Test-Case Grading (`submit_assignment_solution`)**:
   - Submits solution code to Newton LMS against all public and hidden test cases.
   - Prevents stale polling race conditions with submission hash pinning.
   - If any test cases fail, returns detailed per-test diagnostics (Time Limit Exceeded, Wrong Answer, Runtime Error) along with targeted re-analysis guidance for the agent to fix the code.

6. **Pending Assignment Discovery (`get_pending_assignments`)**:
   - Retrieves course-specific assignments filtered by status: Not Attempted (1) and In Progress (2).
   - Provides assignment hashes, problem titles, difficulty levels, point values, and deadlines.
   - Supports shorthand subject filtering (`"PSP"`, `"Maths"`, `"S&AI"`).

7. **Language Decision Engine via TypeSafe Jev (`decide_strategy_and_language`)**:
   - If `TYPESAFE_API_KEY` is configured, uses TypeSafe Jev System One (`POST https://api.typesafe.ai/v1/systemone`) to evaluate problem constraints (e.g. $N \le 10^5$ favoring C++ or Java over Python) and select the optimal language.
   - If `TYPESAFE_API_KEY` is not present, gracefully reports that Jev is inactive, presents the constraints and allowed languages, and lets the MCP client make the decision before solving.

8. **Browser Telemetry Mirroring vs. Minimal REST (`save_editor_code`, `configure_telemetry`)**:
   - Supports toggling between strictly minimal REST (zero tracking) or mirroring browser editor save events (`editor_save_event` to AWS ECS and OpenPanel).

9. **newNewton's Solutions Quiz & Assessment Solving Hierarchy (`get_pending_quizzes`, `get_quiz_questions`, `save_quiz_answer`, `clear_selection`, `submit_quiz_answers`, `get_user_info`)**:
   - **Hierarchy Tier 1 (Verified newNewton Solutions Lookups)**: Automatically queries newNewton's verified assessment database with a 4-tier matching engine (`mcqHash` -> `questionHash` -> clean prompt text -> index fallback) and option-shuffling compensation.
   - **Hierarchy Tier 2 (MCP Client Fallback)**: Any question not in newNewton's solutions is clearly flagged (`MCP_CLIENT_SOLVE`) with clean prompt and options for the LLM agent to think and answer.
   - **Safe Draft & Finalize Control**: `save_quiz_answer` saves individual question drafts without finalizing. `clear_selection` clears/unsets chosen options. `submit_quiz_answers` supports saving questions individually or in batches, with `finalize: false` (default) for saving drafts or `finalize: true` to finalize and submit.
   - **User Profile Discovery**: `get_user_info` allows the MCP client to inspect the authenticated student's profile (name, username, UID, email, phone, role, batch).

---

## 2. Auto-Injected Problem Details Schema

When an agent calls `get_problem_details`, the response automatically includes:

```json
{
  "playground_hash": "2f4e3c...7a",
  "question_title": "Sum of Array Elements",
  "question_description_clean": "Given an array of integers, calculate the sum of its elements...",
  "input_format": "The first line contains an integer N...",
  "output_format": "Print the sum...",
  "example_clean": "Input:\n5\n1 2 3 4 5\nOutput:\n15",
  "constraints": "1 <= N <= 10^5",
  "boilerplate_and_starter_templates": [ ... ],
  "sample_test_cases": [ ... ],

  "course_scope_guidance": {
    "parent_course_title": "B.Tech Computer Science & AI (Year 1)",
    "total_lectures_conducted": 26,
    "all_taught_topics": [
      "Basics & Flowcharts", "Conditionals", "Loops", "1D Arrays", "Functions", "Basic Math"
    ],
    "syllabus_directive": "CRITICAL SYLLABUS DIRECTIVE: When generating code for this course, you MUST strictly confine your implementation to the taught topics above. Do NOT use non-standard third-party packages, advanced language abstractions, or data structures not yet introduced in the curriculum.",
    "forbidden_constructs_advice": "CRITICAL SYLLABUS DIRECTIVE: Only use programming constructs, data structures, and algorithms taught so far in the curriculum lectures listed in all_taught_topics. Do NOT use constructs not yet taught (e.g. Trees, Graphs, Bitwise hacks, advanced itertools) even if they provide a faster or shorter solution."
  },

  "student_style_guidelines": {
    "primary_language": "Python (3.13.1)",
    "indentation": "4 spaces",
    "variable_naming": "snake_case identifiers",
    "function_style": "Entry point pattern using def solve(): under if __name__ == '__main__':",
    "comment_frequency": "Sparse/Minimal comments (only what was in template)",
    "io_pattern": "Fast I/O via sys.stdin.read().split()",
    "sample_snippet": "import sys\n\ndef solve():\n    data = sys.stdin.read().split()\n    n = int(data[0])\n    arr = [int(x) for x in data[1:n+1]]\n    print(sum(arr))\n\nif __name__ == '__main__':\n    solve()\n",
    "emulation_instructions": "Emulate the student's authentic coding habits: adopt their indentation spacing, matching comments density, variable naming concise style, and I/O patterns shown in the past submission samples."
  }
}
```

---

## 3. Environment Configuration

| Variable | Description | Default / Fallback |
| :--- | :--- | :--- |
| `NEWTON_AUTH_TOKEN` | Bearer token for Newton LMS API | Loaded automatically from `.env/auth.key`, `~/.config/newton/auth.key`, or relative to binary |
| `NEWTON_PARENT_COURSE_HASH` | Target parent admin course hash | Auto-detected from user's enrolled courses |
| `SUPABASE_URL` | Endpoint for newNewton's verified assessment database | `https://wwxqskccvcpimcgctskm.supabase.co` |
| `SUPABASE_ANON_KEY` | Public anon key for newNewton solutions database queries | Canonical public anon key |
| `TYPESAFE_API_KEY` | Optional API key for TypeSafe Jev System One | If unset, MCP client decides language |
| `NEWTON_LMS_URL` | Base LMS URL | `https://my.newtonschool.co` (or your Cloudflare Worker URL) |
| `NEWTON_JUDGE0_URL` | Base Judge0 cluster URL | `https://judge0-public.newtonschool.co` (or your Cloudflare Worker URL) |
| `NEWTON_PROXY_SECRET` | Optional proxy authorization secret passed in `x-proxy-secret` | None (Optional) |
| `NEWTON_USER_AGENT` | Custom User-Agent header for HTTP requests | Desktop Chrome browser user agent |

> **Bypassing Cloud VM & Oracle Cloud Blocks**: If running the MCP server in Oracle Cloud, AWS, GCP, or a VPS where Newton blocks cloud datacenter IPs, deploy the included 0-dependency Cloudflare Worker reverse proxy in [`mcp-server/proxy/`](proxy/README.md). It routes LMS and Judge0 requests through Cloudflare's trusted CDN network.

---

## 4. Tool Surface & Aliases

The server exposes 15 primary tools (plus short aliases for LLM compatibility):

```json
[
  {
    "name": "get_problem_details",
    "aliases": ["get_problem"],
    "description": "Fetches problem statement, starter boilerplate, clean plain-text examples, commented instructions (# TODO:), saved code, AND auto-injects curriculum syllabus boundaries and student style guidelines directly into the payload."
  },
  {
    "name": "get_course_scope",
    "description": "Fetches curriculum syllabus, lectures, and taught topics to keep code strictly in-scope."
  },
  {
    "name": "get_user_coding_style",
    "description": "Analyzes past solved assignments to emulate the student's authentic coding habits (indentation, naming, I/O, modularity)."
  },
  {
    "name": "get_pending_assignments",
    "aliases": ["list_assignments"],
    "description": "Lists unattempted and in-progress assignments, with optional filtering by course subject ('PSP', 'Maths', 'S&AI', or hash)."
  },
  {
    "name": "decide_strategy_and_language",
    "aliases": ["decide_strategy"],
    "description": "Selects optimal language via TypeSafe Jev System One or provides options for client decision."
  },
  {
    "name": "run_playground_code",
    "description": "Executes code on Judge0 with custom stdin input before submitting."
  },
  {
    "name": "submit_assignment_solution",
    "description": "Submits code, grades against hidden test cases, prevents stale-polling races, and provides re-analysis triage on failures."
  },
  {
    "name": "save_editor_code",
    "description": "Saves code into cloud editor and optionally emits matching browser telemetry."
  },
  {
    "name": "configure_telemetry",
    "description": "Toggles between minimal REST mode and browser telemetry mirroring."
  },
  {
    "name": "get_pending_quizzes",
    "aliases": ["list_quizzes"],
    "description": "Retrieves unsubmitted quizzes/assessments with deadline calculation, earnable XP, attempt status, and newNewton's solutions availability."
  },
  {
    "name": "get_quiz_questions",
    "aliases": ["get_assessment_questions"],
    "description": "Opens/resumes quiz session, matches against newNewton's solutions database with option shuffling compensation, and marks unsolved questions for client LLM reasoning."
  },
  {
    "name": "save_quiz_answer",
    "aliases": ["save_assessment_answer"],
    "description": "Saves a draft answer for an individual quiz question on Newton LMS without completing the quiz."
  },
  {
    "name": "clear_selection",
    "aliases": ["clear_quiz_selection", "clear_answer"],
    "description": "Clears or unselects the previously chosen option or fill-in-blanks answer for a specific quiz question."
  },
  {
    "name": "submit_quiz_answers",
    "aliases": ["save_quiz_answers"],
    "description": "Saves answers on LMS in individual or batch mode. Supports saving drafts without completing (finalize: false) and final submission (finalize: true)."
  },
  {
    "name": "get_user_info",
    "aliases": ["get_user_profile", "user_info"],
    "description": "Retrieves student profile details (username, UID, full name, email, phone, role, batch) from Newton LMS."
  }
]
```

---

### AI Agent Installation Prompt

Give this one-line prompt to Claude Code, Cursor Agent, Windsurf, or any AI coding agent to install and configure this MCP server automatically:

> "Install the newNewton MCP server: run `brew install suwupnil/tap/newnewton`, then run `newnewton setup <AUTH_TOKEN>` using my token from the newNewton browser extension."

---

## 5. End-User Installation

### Homebrew (Recommended for macOS & Linux)

Install the newNewton MCP server directly from Homebrew:

```bash
brew install suwupnil/tap/newnewton
```

### First-Time Setup & Interactive Authentication

Run `newnewton` in your terminal:

```bash
newnewton
```

On first launch, if an auth-token is not already configured, `newnewton` will guide you through setup:
1. **Prompts you to enter your Newton LMS auth-token** (which can be found in the newNewton browser extension popup under Settings or Attendance).
2. **Verifies the token** by sending an authenticated dummy request to Newton LMS (`/api/v1/user/me/`).
3. **Saves the verified token into your MCP server's environment block** (`~/.cursor/mcp.json`, `claude_desktop_config.json`, etc.) and `~/.config/newton/auth.key`.
4. Browser telemetry mirroring is always permanently enabled by default.

You can also run non-interactive setup directly:

```bash
newnewton setup <AUTH_TOKEN>
```

To upgrade in the future:

```bash
brew upgrade newnewton
```

### Terminal Dashboard (TUI) & CLI Commands

After setup, the same binary works as your everyday campus companion:

```bash
newnewton            # opens the interactive TUI dashboard (mess, attendance, quizzes, assignments, settings)
newnewton tui        # same, explicit
newnewton mcp        # start the MCP stdio server (used by AI clients)
```

One-shot commands (all support `--json` for machine-readable output and `--token` to override auth):

| Command | What it does |
| --- | --- |
| `newnewton mess [--day today\|monday…] [--meal lunch…] [--refresh]` | Campus mess menu with live "serving now" status |
| `newnewton attendance` | Subject attendance %, skip budgets, recovery targets |
| `newnewton quizzes` | Discover, inspect, archive, sync, or submit quizzes |
| `newnewton assignments` | Browse, scope-check, run, or submit coding assignments |
| `newnewton whoami` | Show authenticated student profile |
| `newnewton status` | Auth, proxy, telemetry, and update status |
| `newnewton config` / `newnewton cache` | View settings / inspect local cache |

The TUI supports mouse input, scroll/drag text selection, per-day mess browsing, clickable attendance targets (75/80/85%), and lazy-submit controls for quizzes.

### Windows (winget — Recommended)

Windows 10/11 ships with `winget`. Install the MCP server with:

```powershell
winget install suwupnil.newnewton
```

Upgrade later with `winget upgrade newnewton`. The binary lands on your user PATH as `newnewton` (aliases `newnewton-mcp` / `newton-mcp-server` are also included for compatibility).

If winget is unavailable, download the Windows binary from the latest
[GitHub Release](https://github.com/suwupnil/newNewton/releases/latest):

| Platform | Archive |
| --- | --- |
| Windows x86_64 | `newnewton-mcp-vVERSION-windows-x86_64.zip` |

Extract the `.zip` file, then add the directory containing `newnewton.exe` to your system PATH. You can do this via:
- **Settings** → **System** → **About** → **Advanced system settings** → **Environment Variables**
- Add the directory to the `Path` variable under **System variables**

### Manual Download

Download the archive for your operating system from the latest
[GitHub Release](https://github.com/suwupnil/newNewton/releases/latest):

| Platform | Archive |
| --- | --- |
| Linux x86_64 | `newnewton-mcp-vVERSION-linux-x86_64.tar.gz` |
| Linux ARM64 | `newnewton-mcp-vVERSION-linux-arm64.tar.gz` |
| macOS Intel (x86_64) | `newnewton-mcp-vVERSION-macos-x86_64.tar.gz` |
| macOS Apple Silicon (arm64) | `newnewton-mcp-vVERSION-macos-arm64.tar.gz` |
| Windows x86_64 | `newnewton-mcp-vVERSION-windows-x86_64.zip` |

Extract the archive and configure your MCP client with the absolute path to
the included `newnewton-mcp` executable. Set `NEWTON_AUTH_TOKEN` in the
client configuration to the user's Newton LMS token. The server communicates
with the client over stdio; no port or background service is required.

### Claude Desktop

```json
{
  "mcpServers": {
    "newnewton": {
      "command": "newnewton"
    }
  }
}
```

### Cursor

```json
{
  "mcpServers": {
    "newnewton": {
      "command": "newnewton"
    }
  }
}
```

Restart the MCP client after saving its configuration. It will launch the
server automatically and expose the tools listed below. Keep the executable
in a stable location; moving or deleting it requires updating the client
configuration.

## 6. Building & Running

### Build Binary
```bash
cargo build --release
```
The compiled binary is placed at `target/release/newnewton` (~5-10 MB, sub-millisecond startup, ~8 MB RSS). When packaged for release, it is renamed to `newnewton-mcp` (or `newnewton-mcp.exe` on Windows).

### Run Test Suite
```bash
cargo test
```

### Stdio JSON-RPC Execution
```bash
./target/release/newnewton
```

---

## 7. Client Configuration Examples

After installing via Homebrew (`brew install suwupnil/tap/newnewton`) and running `newnewton setup`, the binary is on your `PATH`. The same config works for every user on every platform:

### Claude Desktop (`claude_desktop_config.json`)
```json
{
  "mcpServers": {
    "newnewton": {
      "command": "newnewton"
    }
  }
}
```

### Cursor (`.cursor/mcp.json`)
```json
{
  "mcpServers": {
    "newnewton": {
      "command": "newnewton"
    }
  }
}
```

### Antigravity (`~/.gemini/config/mcp_config.json`)
```json
{
  "mcpServers": {
    "newnewton": {
      "command": "newnewton"
    }
  }
}
```

> **Note**: If your MCP client launches processes with a restricted `PATH` (some versions of Claude Desktop on macOS do not include `/opt/homebrew/bin`), use the absolute path to the Homebrew binary instead — still identical across all Apple Silicon users:
> ```json
> "command": "/opt/homebrew/bin/newnewton"
> ```
> (Intel Macs: `/usr/local/bin/newnewton`, Linuxbrew: `~/.linuxbrew/.linuxbrew/bin/newnewton`, Windows: full path to `newnewton-mcp.exe`)

> **Local development builds**: If you built from source instead of using Homebrew, point `command` at the dev binary — replace `<PATH_TO_REPO>` with the absolute path to your local `newNewton` repository clone:
> ```json
> "command": "<PATH_TO_REPO>/mcp-server/target/release/newnewton"
> ```

> **Note**: If `NEWTON_AUTH_TOKEN` is not explicitly set in the client's `env` block, the server automatically discovers it from:
> 1. `NEWTON_AUTH_TOKEN` environment variable
> 2. `.env/auth.key` located in the repository root or current directory
> 3. `~/.config/newton/auth.key` or `~/.newton/auth.key` (written by `newnewton setup`)
> 4. Relative to the binary's directory (`../../.env/auth.key`)
> 5. `NEWTON_AUTH_TOKEN` inside existing MCP client config files
