# AI assistants (MCP)

Rapport can be used from AI assistants that support the Model Context Protocol
(MCP): Claude Desktop, Claude Code, ChatGPT desktop and Codex, VS Code with
Copilot, Cursor, and others. You can say "Add Guy from Team X, he works on
project B and loves golf", and the assistant checks whether Guy already exists,
asks what it's missing (his role? how do you get along?) and saves it. Agents
working on a task can also ask Rapport who to talk to when they get stuck.

## Turning it on

1. Settings → AI assistants → **Allow AI assistants**.
2. Pick your assistant and copy the setup text. It contains the path of the
   Rapport program on this computer, for example
   `/Applications/Rapport.app/Contents/MacOS/rapport` on macOS:

   | Assistant | Where it goes |
   | --- | --- |
   | Claude Desktop | Settings → Developer → Edit Config (`claude_desktop_config.json`), `mcpServers` |
   | Cursor | `~/.cursor/mcp.json`, `mcpServers` |
   | VS Code (Copilot agent mode) | "MCP: Open User Configuration" (`mcp.json`), `servers` with `"type": "stdio"` |
   | ChatGPT desktop, Codex | Settings → MCP servers → Add server → STDIO, or `~/.codex/config.toml` |
   | Claude Code | `claude mcp add rapport -- "<path>" --mcp` |

3. Restart the assistant. It now sees nine Rapport tools.

The assistant can only reach Rapport while the app is open and unlocked, and
while the switch is on. Otherwise every call answers "Rapport isn't open, or AI
access is off" (or "Rapport is locked"), so the assistant can ask you to open it.

## Tools

| Tool | What it does |
| --- | --- |
| `overview` | Who "me" is (with your current units, roles and projects), every unit path, project, role, topic and interest, and everyone's name with their headline role. Lets the assistant reuse exact names. |
| `get_unit` | Everyone in a unit and its sub-units with their roles, never truncated, plus the unit's details and projects. |
| `find` | Full-text search over people, units, projects, topics, roles and interests, with a total when it shows only the first 25 people. |
| `get_people` | Everything about some people, in the `rapport/1` format, with their relationships. |
| `save` | Adds or updates people, units, projects and relationships, and empties fields sent as `null`. Takes a partial `rapport/1` document. |
| `remove` | Deletes people, units, projects, topics, memberships, project roles, relationships, skills, log entries and personal details, or empties a single field. All or nothing. |
| `rename` | Renames a person, unit, project, role, topic or interest everywhere, or moves a unit under another one. |
| `who_to_ask` | Ranks everyone relevant to a topic, project or team named in a short question, with reasons and your friendliest intro path to each, plus people whose notes mention it. |
| `intro_path` | The shortest chain of friendly relationships or shared teams from you (or someone else) to a person, with how each pair knows each other. |

`save` is the same merge as Settings → Data → Import: people, units and
projects are matched by name; new ones are added and blank fields filled in.
A value that differs from what's stored is reported as a conflict and kept; the
assistant should ask you and only then save again with `replace_conflicting`.

To empty a field ("remove Guy's phone number"), the assistant sends it as
`null`: `{"people": [{"name": "Guy", "phone": null}]}`. A field that is left
out, or sent as `""`, stays as it is. The same works with `remove` and
`"what": "field"`. These fields can be emptied:

| Whose | Fields |
| --- | --- |
| Person | `title`, `email`, `phone`, `location`, `notes` |
| Unit | `short_name`, `description`, `location`, `link`, `color`, `notes` |
| Project | `description` |
| A person's unit or project | `role`, `since`, `until` (emptying `until` makes them a current member again) |
| Relationship | `notes` |
| Skill | `note` |

Deleting can't be undone, so `remove` tells the assistant to list what will go
and get your yes first (most assistants also ask you before running a tool
marked destructive). Someone leaving a team is better recorded with an
`until` date, which keeps their history. When an
assistant changes something, Rapport shows a note ("AI assistant added 1
person, 2 relationships") and refreshes the screen.

## How it works, and what it protects

- The program the assistant starts is Rapport itself, run as `rapport --mcp`.
  In that mode it opens no window and never touches the vault file or the
  master password: it speaks MCP over stdin/stdout and relays each tool call
  to the running app.
- The app listens on a local socket only after the switch has been turned on:
  a Unix socket in the app-data folder that only your user account can open
  (macOS, Linux), or a named pipe (Windows). There is no network port.
- Each request must carry a random token that the app writes, at start-up, to
  `mcp.token` in the same folder, readable only by your account.
- Turning the switch off makes the app refuse every request at once.
- What the assistant reads from Rapport goes to its AI service like anything
  else you show it. Use an assistant your company allows for this data.

The tools live in `crates/rapport-core/src/assistant.rs` (tested without the
app); the socket and the MCP server are in `src-tauri/src/ai.rs`. The server
supports MCP `2026-07-28` (stateless, `server/discover`) and the older
`initialize` handshake (`2024-11-05` to `2025-11-25`).

Answers are compact JSON with empty fields left out, and nothing is cut off
silently: a list that is shortened always says how many there are in total.
