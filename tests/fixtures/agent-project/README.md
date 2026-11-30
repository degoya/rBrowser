# The agent project

The project a coding agent's own rBrowser opens for an acceptance over MCP (RB-099-33,
`.claude/skills/mcp-acceptance/SKILL.md`): `scripts/agent-instance.sh start` opens it in the dev
copy with `--dev-mcp`, which switches MCP on only for a project below `tests/fixtures/`.

The acceptance runner (`tests/e2e/acceptance/run.ts`) serves it on two origins:

| Origin | Environment | What |
| --- | --- | --- |
| `http://127.0.0.1:18770/` | `local` | `www/`, plus `tests/fixtures/lazy-images/` under `/lazy-images/` |
| `http://127.0.0.1:18771/` | `protected` | the same, every request behind HTTP Basic auth (`basicAuth.environments`) |

Pages: `index.html` (the start), `invalid.html` (HTML errors for the HTML check, RB-099-25),
`media/mp4.html` (an H.264 MP4 source the build cannot play, RB-099-29) and `media/webm.html`
(WebM only: no notice). Screenshots and check runs land in `.rbrowser/out/`, which git ignores.
