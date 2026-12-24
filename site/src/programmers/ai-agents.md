# Making games with an AI agent

An AI agent, such as Claude Code, Claude Desktop, or the agents in VS Code and Cursor, can
make and change a studio game for you. It can't use the editor's window. Instead it uses the
studio's headless mode: `gcs` commands that do what the editor does, and a player that runs
the game with no window so the agent can check its work. You can keep the same game open in
the editor while the agent works, and watch each change arrive.

## Connecting an agent

The simplest way is the studio's MCP server, `gcs mcp`. MCP is the standard way agents are
given tools. Give your agent this command, using the full path to `gcs.exe` in the studio's
folder. With Claude Code:

```text
claude mcp add gcstudio -- "C:\Games\GC COMplete Studio\gcs.exe" mcp
```

Other agents take the same command in their MCP settings, usually as JSON like this:

```json
{ "mcpServers": { "gcstudio": { "command": "C:\\Games\\GC COMplete Studio\\gcs.exe", "args": ["mcp"] } } }
```

The agent then has tools for most changes the editor can make (add a scene, a door, a
character, a script...), tools to check and play the game, and a guide that tells it how to
use them. It has none for drawing pixels, animations, songs and sounds or background layers:
make those in the editor. Ask it for what you want, for example: "Make a two-room game in
`C:\Games\quest`: a garden through a door on the right, with a gardener who says it's a
lovely day."

An agent that can run commands but doesn't use MCP can use the same things from the shell.
Point it at `gcs guide`, which prints the guide:

| Command | What |
|---|---|
| `gcs project new DIR` | a new game, from New game's starters (`--starter top-down`, `platformer`, `shmup`, `point-click`) |
| `gcs project show DIR` | the scenes, actors, doors, sprites, variables and scripts, by id and name |
| `gcs project do DIR OPERATION NAME=VALUE...` | one change, as the editor makes it (`gcs project ops` lists them) |
| `gcs check DIR` | whether the game builds, what's wrong and how to fix it, and the budget |
| `gcs play DIR --input STEPS` | play it with no window: hold buttons, wait for something to happen, take screenshots |
| `gcs library list` / `gcs library show KEY` | the library's sprites, backgrounds and scenes |
| `gcs guide` | the guide for agents |

Each command takes `--json`, which gives answers a program can read.
[The command line](command-line.md#making-and-changing-games-without-the-editor) describes
them all, with the steps `gcs play` takes.

## How the agent checks its work

After each change the agent is told whether the game still builds, and if it doesn't, what
to fix. To check that the game works, it plays it: it holds Right until the player is
through the door, presses A beside a character, and waits until a variable changes. It can
take screenshots and look at them. This runs in the studio's own emulator at many times the
console's speed, using the open BIOS, or your BIOS dumps if you ask it to. Try your game
under the dumps before you release it, if you have them.

## Working together

The agent changes the game's files and the editor shows its changes:

- **Each change appears in the editor** as soon as it's made. A note says what the agent
  did, and **Undo** takes the change back in one step.
- **Your unsaved work is safe.** If the game is open in the editor with changes you haven't
  saved, the agent's changes are refused. It's told to ask you to save first. (An agent can
  insist with `--force`. The editor then shows its change, and Undo brings your work back.)
- **Every change can be undone from the command line too.** Each one is numbered and kept,
  the last 50 of them, in the game's `.gcstudio` folder:

```text
gcs project log C:\Games\quest          every change, numbered
gcs project undo C:\Games\quest         take the latest back
gcs project restore C:\Games\quest 4    go back to before change 4
```

  The undo won't run over a file you've changed since the agent's change, unless you give
  `--force`.

The `.gcstudio` folder is plain files: the journal of changes and their snapshots. The
build and the editor ignore it. Delete it once you no longer need to undo the agent's work.
