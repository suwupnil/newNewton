# newNewton

Everything you need while studying at [Newton School](https://my.newtonschool.co/), in one place — mess menu, attendance tracker, quiz solver, and assignment helper. Works as a browser extension, a phone/desktop widget, and a TUI dashboard (comes with an MCP server built in).

---

## Browser Extension

Install it in Chrome, Firefox, or Safari, then click the newNewton icon on `my.newtonschool.co`.

![newNewton popup: Mess Menu, Attendance, and Mystery Quizzes](public/screenshots/popup-grid.png)

- **Mess Menu** — today's food at a glance: what's being served right now, what's next, and the whole week ahead.
- **Attendance** — your percentage, how many classes you can still skip, and which ones you missed.
- **Mystery Quizzes** — see unsubmitted quizzes, watch answers get filled in, and let it submit for you at a human pace.

---

## Terminal App

The same tools in your terminal — mess menu, attendance, quizzes, and assignments — plus an MCP server that lets AI assistants (Claude, Cursor, etc.) use them too.
### Linux / macOS
  ```bash
  brew install suwupnil/tap/newnewton
  newnewton setup #Paste the auth-token to login
  ```

![Mess Menu in the terminal](public/screenshots/tui-mess.png)

---

## How Quiz Answers Work

```mermaid
flowchart LR
    subgraph LMS["Newton LMS"]
        Q["Quiz questions"]
        S["Save / submit answers"]
    end

    subgraph EXT["Browser Extension"]
        E["Scrapes quizzes & answers"]
    end

    subgraph DB["Supabase (newNewton DB)"]
        T[("quizzes table<br/>verified solutions")]
        F["sync-quizzes Edge Function<br/>checks answers against LMS"]
    end

    subgraph CLI["newnewton CLI / MCP / AI agents"]
        G["get_quiz_questions<br/>pre-fills verified answers"]
        H["submit_quiz_answers<br/>saves drafts or finalizes"]
    end

    Q --> E --> F
    F -->|verified| T
    T --> G
    G --> Q
    H --> S
```

**Storing answers:** the extension collects quiz questions and answers, and the `sync-quizzes` Edge Function double-checks them against the real LMS before saving verified solutions to the database.

**Getting correct answers:** when you open a quiz through the CLI or an AI agent, newnewton grabs the questions from the LMS *and* the verified solutions from the database at the same time — solved questions come back pre-filled, unsolved ones are left for the AI (or you) to figure out. Answers are saved as drafts first, and only submitted when you say so.

---

## Also included

- **macOS app & widgets** — mess menu and attendance widgets for your desktop and Notification Center
- **Safari & Firefox builds** — same extension, every browser
- **Privacy first** — blocks Newton's telemetry (Sentry, Clarity, Mixpanel) and nothing leaves your machine except what the features need

## Links

- [Newton School Dashboard](https://my.newtonschool.co/)
- [Releases](https://github.com/suwupnil/newNewton/releases/latest)
- [Contributing](CONTRIBUTING.md)
