# Nerd — Product Brief

## Target User and Core Problem

### Primary target user segment

**The AI-assisted developer** — a daily terminal user (zsh/bash/fish/PowerShell) who runs one or more coding agents (Claude Code, Codex, Gemini CLI, Aider, OpenCode) alongside their normal shell work and who values speed, privacy, and staying in control of their machine.

**Why this segment is the primary one:**

- **Large and growing:** 62% of developers already use AI tools in their development process (up from 44% a year prior), and 76% are using or planning to use them — professional developers skew even higher at 63.2% current usage (Stack Overflow Developer Survey 2024, n≈60,907). 69% of developers have tried ChatGPT for development work (JetBrains State of Developer Ecosystem 2024, n=23,262).
- **Agentic coding is moving into the terminal:** Warp — the closest competitor — has repositioned itself as an "agentic development environment, born out of the terminal" that explicitly supports bring-your-own CLI agents (Claude Code, Codex, Gemini CLI), validating demand for agent-aware terminals rather than replacing the terminal entirely (github.com/warpdotdev/Warp, accessed 2026-11-22).
- **Their trust gap is Nerd's opening:** Only ~43% of developers trust the accuracy of AI output, while 31% are skeptical or distrustful; 45% of professional developers say AI tools are bad or very bad at handling complex tasks (Stack Overflow Developer Survey 2024). This segment wants AI speed *with* human verification — exactly the job a conventional terminal cannot support.

**Secondary segments (not targeted first):** teams standardizing on AI workflows (need org controls Nerd defers) and non-technical users of AI (not terminal users at all).

### Core problem statement

> When working with multiple coding agents in a conventional terminal, the AI-assisted developer loses track of what each agent is doing and what has actually changed on disk — output is interleaved, diffs are buried in scrollback, and approving or rejecting consequential changes requires manual archaeology across panes, logs, and `git status` output. Existing terminals treat agent processes as opaque text streams, so the person who is supposed to be in charge has no reliable, at-a-glance way to answer "who changed what, and is it safe to approve?" without leaving the terminal or trusting the agent blindly.

Nerd solves this by making agent intent, evidence (diffs and command outcomes), and explicit approval first-class parts of the terminal itself — while remaining a fast, fully functional terminal when no AI is involved.

### Evidence base

| Source | Finding used | Accessed |
|---|---|---|
| Stack Overflow Developer Survey 2024 — AI (survey.stackoverflow.co/2024/ai/) | 62% use AI tools; 43% trust output vs 31% skeptical; 45% of pros say AI bad at complex tasks | 2026-11-22 |
| JetBrains State of Developer Ecosystem 2024 (jetbrains.com/lp/devecosystem-2024/) | 69% tried ChatGPT; ~80% of companies allow third-party AI tools | 2026-11-22 |
| Warp GitHub repo (github.com/warpdotdev/Warp) | Competitor repositioning: agentic dev environment supporting external CLI agents — validates agent-aware terminal demand | 2026-11-22 |
| Plan/Project.md §1.1–1.2 | Internal audience definition and jobs-to-be-done (kept consistent, not duplicated) | repo |

---

*Single persona, single problem: the AI-assisted developer who cannot oversee and safely approve what their coding agents change.*
