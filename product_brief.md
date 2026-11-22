# Nerd — Product Brief

## Target User and Core Problem

**Target user:** The AI-assisted developer — a daily terminal user (zsh/bash/fish/PowerShell) who runs one or more coding agents (Claude Code, Codex, Gemini CLI, Aider, OpenCode) alongside their normal shell work and who values speed, privacy, and staying in control of their machine.

**Primary problem:** When working with multiple coding agents in a conventional terminal, this developer loses track of what each agent is doing and what has actually changed on disk — output is interleaved, diffs are buried in scrollback, and approving or rejecting consequential changes requires manual archaeology across panes, logs, and `git status` output. Existing terminals treat agent processes as opaque text streams, so the person who is supposed to be in charge has no reliable, at-a-glance way to answer "who changed what, and is it safe to approve?" without leaving the terminal or trusting the agent blindly. Nerd solves this by making agent intent, evidence (diffs and command outcomes), and explicit approval first-class parts of the terminal itself — while remaining a fast, fully functional terminal when no AI is involved.

---

*Single persona, single problem: the AI-assisted developer who cannot oversee and safely approve what their coding agents change.*
