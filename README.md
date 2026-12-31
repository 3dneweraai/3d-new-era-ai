<!-- markdownlint-disable-file MD041 -->
<p align="center">
  <img src="docs/images/readme-banner.jpg" alt="3D New Era AI: design your home by talking to an AI, and watch it come to life on screen. Free and open source for Windows, macOS, Linux and the browser.">
</p>

<p align="center">
  <a href="https://apps.microsoft.com/detail/9MT55M4M7B76"><img src="docs/images/badges/ms-en.png" alt="Get it from Microsoft" height="56"></a>
  &nbsp;
  <a href="https://snapcraft.io/newera"><img src="docs/images/badges/snap-en.png" alt="Get it from the Snap Store" height="56"></a>
</p>

<p align="center">
  <a href="https://3dneweraai.com/app/"><b>Try it in the browser</b></a> · <a href="https://3dneweraai.com/?lang=en">Website</a> · <a href="README.pt-BR.md">Português (Brasil)</a>
</p>

<p align="center">
  <a href="https://github.com/3dneweraai/3d-new-era-ai/releases/latest"><img src="https://img.shields.io/github/v/release/3dneweraai/3d-new-era-ai?style=flat-square" alt="Latest release"></a>
  <a href="#license"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue?style=flat-square" alt="License: MIT OR Apache-2.0"></a>
  <a href="https://github.com/3dneweraai/3d-new-era-ai/discussions"><img src="https://img.shields.io/badge/chat-Discussions-8957e5?style=flat-square&logo=github" alt="GitHub Discussions"></a>
  <a href="https://github.com/sponsors/leandrodaf"><img src="https://img.shields.io/badge/sponsor-GitHub%20Sponsors-ea4aaa?style=flat-square&logo=githubsponsors&logoColor=white" alt="Sponsor on GitHub"></a>
</p>

![The editor with a furnished 105 m² apartment: catalog, rendered floor plan and live 3D view](docs/images/editor.png)

## Just ask

Open the editor, connect the AI you already use (Claude, ChatGPT, Gemini, Cursor, Codex
or any other) and describe what you want:

> *"Draw a 4 × 5 m bedroom with a door and a window, furnish it and render a photo."*

The AI draws the walls, places the furniture, builds the cabinets, checks the lighting and
the room to move around, and renders the picture. Every change appears on your screen as
it happens, and any of them goes back with Ctrl+Z. You can keep drawing by hand at the same
time: you and the AI edit the same project.

No account, no ads, no watermark. It speaks English, Portuguese, Spanish, French,
German, Ukrainian, Russian, Chinese and Arabic.

## Made with it

A real 105 m² apartment, traced from a floor plan and then furnished, lit and photographed
by an AI agent. Every image below came out of the editor.
**[See how it was built →](docs/SHOWCASE.md)**

| | |
|---|---|
| ![Living room with a slatted TV wall](docs/images/showcase/01-living-window.jpg) | ![Dining table under the pendant at dusk](docs/images/showcase/09-dining-night.jpg) |
| ![L-shaped kitchen with terrazzo floor](docs/images/showcase/04-kitchen.jpg) | ![Aerial cutaway of the apartment](docs/images/showcase/12-aerial.jpg) |
| ![Slatted TV wall with the TV embedded](docs/images/showcase/03-tv-wall.jpg) | ![Master bedroom at night](docs/images/showcase/11-master-bedroom-night.jpg) |

## What you can do

- 🏠 **Draw a home from scratch, or from a picture of a plan.** Walls, rooms, doors,
  windows, stairs, roofs and several storeys. Drop in a scanned plan and it finds the
  walls for you. Sweet Home 3D projects open as they are.
- 🛋️ **Furnish it at true size.** A bed of 158 × 208 cm is exactly that in the plan and
  in 3D, so what fits on screen fits in the room.
- 🪚 **Design made-to-measure furniture.** Kitchens, wardrobes, TV walls and countertops,
  with the cut list a workshop needs to build them.
- 📸 **Get pictures worth showing.** Realistic photos with the sun and the lamps you
  placed, rendered floor plans, cutaways, elevations and walk-through videos.
- ✅ **Check it works for the people living there.** Room to walk, kitchen layout,
  wheelchair access and the light in each room, measured against real building
  standards, each problem with its fix ready to apply.
- 🧾 **Know what to buy.** Paint, tiles, wallpaper, flooring trim, curtains, bricks and
  concrete, counted room by room into one shopping list.
- 🔌 **Plan the wiring and plumbing** over the same floor plan.
- 🔀 **Try ideas without fear.** Copy the plan into a new tab, change it, compare versions
  side by side and come back to any saved point.
- 🧩 **Work together and extend it.** Several people on one project with named cursors,
  and plugins in any language over the HTTP API.
- 📤 **Take it anywhere.** PDF, SVG, PNG, DXF for CAD, GLB and OBJ for other 3D tools.

## Get started

There are three ways to use it, all free:

| | What you get | Account |
|---|---|---|
| **[Desktop app](#install)** | The full editor on your computer. Nothing leaves your machine. | none |
| **[In the browser](https://3dneweraai.com/app/)** | The same editor in a tab, nothing to install. | none |
| **[In your AI chat](https://3dneweraai.com/connector/)** | Add `https://mcp.3dneweraai.com/mcp` to Claude or ChatGPT and design right from the chat. | email sign-in |

### Install

**Windows:** get it from the [Microsoft Store](https://apps.microsoft.com/detail/9MT55M4M7B76),
or run this in PowerShell:

```powershell
irm https://raw.githubusercontent.com/3dneweraai/3d-new-era-ai/main/scripts/install-windows.ps1 | iex
```

**macOS** (Apple Silicon and Intel): run this in Terminal,

```sh
curl -fsSL https://raw.githubusercontent.com/3dneweraai/3d-new-era-ai/main/scripts/install-macos.sh | bash
```

or use Homebrew: `brew install --cask leandrodaf/tap/3d-new-era-ai`.

**Linux:** get it from the [Snap Store](https://snapcraft.io/newera) (it is in Ubuntu's
App Center too), or in a terminal:

```sh
sudo snap install newera
```

The installers need no administrator password (except `snap`), add the app to your menu,
put `newera` on your `PATH` and connect it to Claude Code and Codex if you have them.
Running the same command again updates it. Uninstall with `install-macos.sh --uninstall`,
from *Settings → Apps* on Windows, or with `sudo snap remove newera`.

<details>
<summary>Prefer a plain download?</summary>

| [Windows (x64)](https://github.com/3dneweraai/3d-new-era-ai/releases/latest/download/newera-windows-x64.zip) | [macOS Apple Silicon](https://github.com/3dneweraai/3d-new-era-ai/releases/latest/download/newera-macos-apple-silicon.zip) | [macOS Intel](https://github.com/3dneweraai/3d-new-era-ai/releases/latest/download/newera-macos-intel.zip) | [Linux (x64)](https://github.com/3dneweraai/3d-new-era-ai/releases/latest/download/newera-linux-x64.tar.gz) |
|:---:|:---:|:---:|:---:|

The builds are not signed with a paid Apple or Microsoft certificate, so the system asks
once:

- **Windows:** unzip and open `newera-gui.exe`; if SmartScreen appears, click
  *More info* → *Run anyway*.
- **macOS:** unzip and move *3D New Era AI* to Applications, then right-click it →
  *Open* → *Open*. On macOS 15 and later, open it once, then go to *System Settings* →
  *Privacy & Security* → *Open Anyway*, or run
  `xattr -dr com.apple.quarantine "/Applications/3D New Era AI.app"`.
- **Linux:** `tar xzf newera-linux-x64.tar.gz && ./newera/newera`. Run
  `./newera/install-desktop.sh` to add the menu entry, the icon and the `.newera` file
  type (`--uninstall` undoes it). It needs glibc 2.35 or newer: Ubuntu 22.04, Debian 12,
  Fedora 36 or any later release.

The one-line installers and the stores skip these prompts.
</details>

<details>
<summary>If the window does not open</summary>

The editor draws with the GPU. When a graphics backend fails at launch it tries the
next one by itself (Direct3D 12, Vulkan, OpenGL on Windows; OpenGL, then OpenGL through
X11, on Linux), and when none works it says so in a dialog. To choose one by hand:

- `WGPU_BACKEND=vulkan`, `dx12`, `metal` or `gl` picks the backend.
- `WGPU_DX12_COMPILER=dxc` uses a `dxcompiler.dll` you provide instead of the
  built-in FXC compiler.
- On Linux without a GPU driver, Mesa's software renderer draws the window:
  `LIBGL_ALWAYS_SOFTWARE=1 WGPU_BACKEND=gl newera`.

A virtual machine with no GPU support can use the [browser editor](https://3dneweraai.com/app/).
</details>

### Connect your AI

The editor has a [Model Context Protocol](https://modelcontextprotocol.io) server inside:
the open standard AI apps use to work with other programs. While the editor is open, your
AI reaches it at `http://127.0.0.1:7878/mcp`. The **AI** menu shows the exact setup for
your client and can register it for you.

One click, with the app installed:

[![Install in Cursor](https://cursor.com/deeplink/mcp-install-dark.svg)](https://cursor.com/en/install-mcp?name=newera&config=eyJjb21tYW5kIjoibmV3ZXJhIiwiYXJncyI6WyJtY3AiXX0%3D)
[![Install in VS Code](https://img.shields.io/badge/VS_Code-Install_newera-0098FF?logo=visualstudiocode&logoColor=white)](https://insiders.vscode.dev/redirect/mcp/install?name=newera&config=%7B%22type%22%3A%22stdio%22%2C%22command%22%3A%22newera%22%2C%22args%22%3A%5B%22mcp%22%5D%7D)
[![Install in VS Code Insiders](https://img.shields.io/badge/VS_Code_Insiders-Install_newera-24bfa5?logo=visualstudiocode&logoColor=white)](https://insiders.vscode.dev/redirect/mcp/install?name=newera&config=%7B%22type%22%3A%22stdio%22%2C%22command%22%3A%22newera%22%2C%22args%22%3A%5B%22mcp%22%5D%7D&quality=insiders)

- **Claude or ChatGPT, nothing to install:** add a custom connector with the address
  `https://mcp.3dneweraai.com/mcp` and sign in with your email
  ([step by step](https://3dneweraai.com/connector/)).
- **Claude Desktop:** download `newera-mcp.mcpb` from the
  [latest release](https://github.com/3dneweraai/3d-new-era-ai/releases/latest) and open it.
- **Claude Code:** `/plugin marketplace add 3dneweraai/3d-new-era-ai`, then
  `/plugin install 3d-new-era-ai-desktop@3d-new-era-ai` (the app on your screen) or
  `/plugin install 3d-new-era-ai@3d-new-era-ai` (hosted).
- **Codex:** `codex plugin marketplace add 3dneweraai/3d-new-era-ai`.
- **Gemini CLI:** `gemini extensions install https://github.com/3dneweraai/3d-new-era-ai`.
- **In the browser editor:** switch the MCP on in the **AI** panel (Ctrl+Shift+M). The tab
  gets an address your AI can reach through a small relay, because a tab cannot listen on
  a port. The relay passes messages and stores nothing; the project stays in the tab, and
  the address stops answering when you switch it off or close the tab. Treat that address
  like a password. Video rendering is not offered there, since it would hold the tab for
  minutes.

<details>
<summary>Manual setup for each client</summary>

**Claude Code** (already set up inside a clone of this repository by `.mcp.json`)

```sh
claude mcp add --transport http newera http://127.0.0.1:7878/mcp
```

**Codex CLI**

```sh
codex mcp add newera --url http://127.0.0.1:7878/mcp
```

**Gemini CLI**

```sh
gemini mcp add --transport http newera http://127.0.0.1:7878/mcp
```

**VS Code (Copilot agent mode)**

```sh
code --add-mcp '{"name":"newera","type":"http","url":"http://127.0.0.1:7878/mcp"}'
```

**Cursor** — `~/.cursor/mcp.json`

```json
{ "mcpServers": { "newera": { "url": "http://127.0.0.1:7878/mcp" } } }
```

**Windsurf** — `~/.codeium/windsurf/mcp_config.json`

```json
{ "mcpServers": { "newera": { "serverUrl": "http://127.0.0.1:7878/mcp" } } }
```

**Claude Desktop without the bundle** — *Settings → Developer → Edit Config* (needs
[Node.js](https://nodejs.org) for the `mcp-remote` bridge)

```json
{ "mcpServers": { "newera": { "command": "npx", "args": ["-y", "mcp-remote", "http://127.0.0.1:7878/mcp"] } } }
```

**DeepSeek, Qwen, Llama and other models** — the model does not matter, the app you chat
in does. Use one that speaks MCP: [Cline](https://cline.bot) or
[Roo Code](https://roocode.com) in VS Code, [Cherry Studio](https://cherry-ai.com),
[LM Studio](https://lmstudio.ai) or [opencode](https://opencode.ai) (`opencode.json`):

```json
{ "mcp": { "newera": { "type": "remote", "url": "http://127.0.0.1:7878/mcp" } } }
```

**Any other client** — Streamable HTTP at `http://127.0.0.1:7878/mcp`, or stdio for
clients that start a process:

```json
{ "mcpServers": { "newera": { "command": "newera", "args": ["mcp"] } } }
```

Over stdio, with the editor open the agent edits the plan in that window; with no window
(or `newera mcp --standalone`) it works on a project of its own.
</details>

### The built-in assistant

No AI app? The editor has an assistant of its own, in the panel that opens with it (the
wand on the toolbar opens and closes it). Ask in words and it draws, furnishes and renders
in the open project, and each request undoes with one Ctrl+Z.

- **On credits (default).** Sign in with your 3D New Era account: new accounts get 20 free
  cloud photos. The assistant runs on prepaid credits, from Pro (US$ 15 a month or US$ 150
  a year) or credit packs (1,000 credits for US$ 10, 2,100 for US$ 20), bought through Buy
  Me a Coffee. Paying with another email? Paste your account's link code (`NE-…`, shown in
  the panel) in the payment's note.
- **Free, with your own key or a local model.** In *Edit → Preferences → Advanced: use your
  own key*, pick Anthropic, OpenAI, OpenRouter, TrustedRouter or, in the desktop app, AI API
  (aiapi.network), paste your API key and click *Done* to save it (the key goes straight to the
  provider and is billed by it), or pick Ollama and run a model on your machine for nothing. The
  key stays in the system keychain. Where there is no keychain (a Linux without
  a desktop session, say), it goes in a file only you can read, `assistant/<provider>.key`
  in the app's settings folder (`$XDG_CONFIG_HOME/3d-new-era-ai` when that is set, otherwise
  `~/.config/3d-new-era-ai` on Linux, `~/Library/Application
  Support/3d-new-era-ai` on macOS, `%APPDATA%\3d-new-era-ai` on Windows); *Forget the key*
  removes it. In the browser, it stays in the page's storage.

## Join in

3D New Era AI is built in the open by people who care about good homes and good tools,
and there is room for you, whether you write code or not.

- 🐛 **Found something off?** [Open an issue](https://github.com/3dneweraai/3d-new-era-ai/issues/new/choose).
  A screenshot and the steps to get there are worth gold.
- 💬 **Have an idea or a question?** Bring it to
  [Discussions](https://github.com/3dneweraai/3d-new-era-ai/discussions).
- 🌍 **Speak another language?** The editor is translated by people who use it: German,
  Ukrainian and Russian all came from the community.
- 📐 **Know your country's building code?** The reviews check rooms against real
  standards, and [JURISDICTIONS.md](docs/JURISDICTIONS.md) shows how to add a country's.
- 🖼️ **Made something nice with it?** Share the pictures in Discussions; the best ones
  can join the showcase.
- 🦀 **Want to write code?** Start with an issue labeled
  [good first issue](https://github.com/3dneweraai/3d-new-era-ai/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22)
  or [help wanted](https://github.com/3dneweraai/3d-new-era-ai/issues?q=is%3Aissue+is%3Aopen+label%3A%22help+wanted%22),
  and read [CONTRIBUTING.md](CONTRIBUTING.md).

Getting it running takes three commands, with Rust 1.95 or newer
([rustup](https://rustup.rs)). On Linux, also
`libxkbcommon-dev libwayland-dev libx11-dev libxcursor-dev libxrandr-dev libxi-dev`.

```sh
git clone https://github.com/3dneweraai/3d-new-era-ai
cd 3d-new-era-ai
make run          # the editor with a sample house
```

`make release` builds the optimized binary in `target/release/newera`, `make web-serve`
serves the browser editor at <http://127.0.0.1:8790>, `make check` runs the same checks
as CI, and `make` lists every command. The [architecture guide](docs/ARCHITECTURE.md)
explains how the pieces fit.

### Thank you

3D New Era AI is better because these people gave it their time:

- [Eugene Vereshchagin](https://github.com/eugene-vereshchagin): quantity take-offs (wallpaper,
  stretch ceilings, tiles, skirting, door trim, curtains, paint, screed and concrete, masonry),
  parametric stairs, roofs generated from the walls, DXF export, printing, autosave, the
  furniture list, the cut list on the workshop's sheets, the model library and the Russian
  editor.
- [Rafael Franco](https://github.com/rfoel): axes in the 3D view, walls brought down to show
  the rooms, and toolbar fixes.
- [Illia Kusik](https://github.com/IKQR): the Ukrainian editor.
- [Mcgee1704](https://github.com/Mcgee1704): the German editor.
- [Winston](https://github.com/vingchung): opt-in Metal acceleration for photos and videos.
- [Kadon Dev](https://github.com/kadon-dev): the docked camera control panel and the ideas
  behind it.
- [Emile Silvis](https://github.com/emilesilvis): version tabs that no longer cover the plan
  controls.

And to everyone who opens an issue, tries a release or tells a friend: thank you too.

## Support the project

Everything here is free and stays free. The one paid thing is the
[built-in assistant](#the-built-in-assistant) on the project's credits, and it also runs
free with your own key or a local model. Support unlocks nothing extra: it pays for the
server, the code-signing certificates and the store fees, and buys the time that turns into
new features.

- **[Sponsor on GitHub](https://github.com/sponsors/leandrodaf)**, monthly from **$1**, or
  once. Sponsors from $15 a month get their name in this README, sponsors from $50 a month
  get priority on their feature requests, and companies from $200 a month get their logo
  here and on the website.
- **[Buy me a coffee](https://buymeacoffee.com/leandrodaf)** with a one-time donation, no
  GitHub account needed.

A ⭐ on the repository and a word to a friend help just as much. See
[support](https://3dneweraai.com/pricing/).

### Sponsors

Thank you to everyone who keeps 3D New Era AI free. Your name or logo can be the first one
here: [become a sponsor](https://github.com/sponsors/leandrodaf).

## Under the hood

For developers and the curious: what the AI can call, how to run it from a terminal, how
the code is organized and what the app sends.

<details>
<summary>MCP tools</summary>

Reads and changes are separate tools: a read never changes the plan, so an AI client can
run it without asking, and asks before each change.

| Tool | What it does |
|------|--------------|
| `home` | Compact state (`detail=summary` for counts, bounds and room areas) |
| `create` | Walls (polylines, arcs, sloping), rooms (polygon or detected from walls), dimensions, labels, roofs (hip, gable or shed over the walls or any outline) with skylights and solids, in one atomic call |
| `update` / `move` / `delete` | Edit any element by id |
| `arrange` | Copies in a row, rotate, mirror, group/ungroup, drawing order |
| `edit_walls` | Split a wall in two, or join walls on one line |
| `edit_home` | Project name, compass (north), the city whose building code applies and who lives there |
| `background` / `edit_background` | Scanned plan at real scale (calibration, X/Y scale, rotation); find the walls in it, and create them |
| `catalog` / `place` | Search the parametric catalog; place furniture, doors and windows (snapped into walls), beams, finishes and glass |
| `joinery` | Parametric cabinets, slatted panels, countertops with cutouts, plaster coves, shadow gaps and modular sofas |
| `cabinet_run` | Fill a wall with cabinets sized for it: even modules around corners, doors, windows, fridge and stove |
| `embed` | Set a sink or cooktop into a countertop (exact cutout) or an oven into a cabinet niche |
| `fit_roof` | Walls, glass and panels take the shape of the roof above and keep following it |
| `cut_list` | Boards, edge banding and hardware of the joinery, as CSV or DXF/SVG sheets |
| `quantities` | Wallpaper rolls (strips, pieces over doors and windows from offcuts, pattern match) stretch ceilings (film panels, seams, profile bars, light platforms) tiles (whole and cut, adhesive, grout, waterproofing) skirting (boards, corners, joints, end caps) door trim (casings, jamb extensions) curtains (rods, fabric, blinds) paint (walls, ceilings, primer, cans), screed and concrete (bags, cement, sand, gravel, steel) and masonry (bricks, blocks, mortar, lintels) for rooms and the home |
| `layout` | Overlaps, pieces in walls, blocked doors, pieces outside rooms, areas against references |
| `ergonomics` | Review for the people living there: circulation, occupancy, kitchen, doors, ceiling heights, windows, wheelchair use |
| `lighting` / `edit_lighting` | Lux per room by photometry against NBR ISO/CIE 8995-1; place the fixtures a room needs |
| `electrical` / `plumbing` | Electrical and plumbing projects over the plan, changed through `edit_electrical` / `edit_plumbing` |
| `measure` | Free floor around a piece, the gap between two, what a straight probe runs into, how far a piece can grow |
| `model` | What an imported OBJ/glTF/GLB became: unit taken, size, triangles, materials, named parts, and what is not drawn; `check=clashes` finds parts passing through one another |
| `edit_model` | Swap the file of placed pieces in one undo step (keeping ids, size, finishes and links), change a material or a part by name, or give a lighter file for distant views |
| `library` / `edit_library` | A library of approved model versions, with their photos, measurements and source, placed in any project as `library:<name>@<v>` and listed in the desktop catalog to place by hand |
| `accept` | Mark findings of any review as seen, with the reason |
| `rules` | What a review checks against: the standards' tables, what each layout problem means, how ergonomics scores |
| `materials` / `disciplines` / `annotations` | Finishes, visible projects and layers, dimension chains and schedules; `stale` finds notes that no longer match the drawing |
| `levels` / `cameras` / `variants` / `video` | Storeys, points of view, plan versions and camera-path videos, each changed through its `edit_*` tool |
| `render_plan` / `show_plan` | PNG of the plan as the user sees it; the plan inside the chat as an interactive viewer (MCP Apps) |
| `render_3d` / `render_photo` | Software 3D views (aerial, visitor, cameras, elevations, sections); path-traced photos with sun and lamps |
| `export` | PDF, SVG, PNG or DXF (CAD layers) plan; GLB or OBJ model; the cut list as CSV or DXF/SVG sheets |
| `file` | New, open and save: projects (`.newera`) and Sweet Home 3D import (`.sh3d`) |
| `edit_history` / `history` | Undo and redo, shared with the user, and named checkpoints to come back to |
| `plugins` / `run_plugin` / `sessions` | External plugins and the people working on the project |
| `feedback` | A note to the developers about what a tool could do better (desktop only) |

The hosted connector adds `projects`, to list and switch between the projects in your
account, and leaves out `feedback`, the plugin tools and `library` / `edit_library` (the
library is a folder on your machine), which only make sense on your own machine; the
browser tab leaves out the library tools too.
</details>

<details>
<summary>Command line</summary>

```sh
newera [FILE]           # desktop editor with the embedded HTTP + MCP server
newera --demo           # start with a sample house
newera gui --no-server  # editor only
newera serve [FILE]     # headless HTTP + MCP server
newera mcp              # MCP over stdio (attaches to the open window, if any)
```

Options: `--addr 127.0.0.1:7878` (or `NEWERA_ADDR`); `--token` (or `NEWERA_TOKEN`),
required to listen beyond loopback; `NEWERA_LOG` for the log filter;
`NEWERA_RENDER_THREADS` for photo renders (half the cores by default, up to every core). The server binds to
loopback by default and validates the `Host` header. On Windows, `newera-gui.exe` opens
the editor without a console window.
</details>

<details>
<summary>Project layout</summary>

```text
crates/
  newera-core        domain model, commands, undo/redo, geometry, standards — no UI, no I/O
  newera-catalog     parametric furniture and fixtures at exact sizes; OBJ/glTF import
  newera-joinery     parametric joinery and interiors, workshop rules, cut lists
  newera-ergonomics  habitability review: clearances, occupancy, kitchens, accessibility
  newera-draw        plan scene shared by the editor, PNG renders and SVG/PDF export
  newera-render      3D meshes, software renderer, path-traced photos, videos
  newera-sh3d        Sweet Home 3D (.sh3d) import
  newera-mcp         the MCP tools, over stdio and Streamable HTTP
  newera-server      REST API + MCP endpoint, sessions (axum)
  newera-plugins     external programs that edit the home over the HTTP API
  newera-app         desktop editor (egui + wgpu)
  newera-editor-web  the editor in the browser (WebGPU or WebGL)
  newera-web         lightweight WebAssembly viewer
  newera-relay       lets an AI reach the editor in a browser tab
  newera-cloud       the hosted service: accounts, OAuth, cloud projects
  newera-telemetry   crash reports and usage notes
  newera             the binary that wires everything together
```

To host the browser editor yourself, serve `web/` as static files, with `.wasm` sent as
`application/wasm` and compressed (about 15 MB raw, a quarter of that gzipped). No backend
or special headers are needed. The public site is built by `scripts/site-build.sh` and
deployed on every push to `main`. Chrome, Edge and Safari 26 use WebGPU; where it is missing
(Firefox today) the editor falls back to WebGL 2 and still draws everything, and a browser
with neither gets a message pointing at the download.
</details>

<details>
<summary>Privacy and telemetry: crash reports are on by default, and one click turns them off</summary>

The app sends crash reports through Sentry, along with the notes agents leave with the MCP
`feedback` tool: panics, and minidumps of native crashes (a graphics driver taking the process
down), with the log lines before them; one session per run, for each release's crash-free
rate; the app's logs; and how long each MCP tool took, by name only. It is **on by default** and off with one click in
**Help → Send error reports** (also in **Edit → Preferences…**), or `newera telemetry off`; `NEWERA_TELEMETRY=0` turns it off
for a single run. Nothing of the project is sent — except what a minidump's stack memory may
hold at the moment of a native crash, and what an agent writes in a `feedback` note (its goal,
the call it made with its arguments and the answer, which can name rooms and other details of
the plan) — nor the IP address or the machine's name. Log lines may
name files, with the home folder replaced by `~`, and the MCP token is removed from every
report (a minidump's stack memory aside, which is sent as it was). The site and the browser editor report their errors,
load times and session replays the same way, the editor's drawing area included, with form fields masked (see the [privacy policy](https://3dneweraai.com/privacy/)). Notes are always kept locally in the config
folder (`notes.jsonl`).

Under the same switch, opening the app counts one `app_open` — a random installation id, the
version, the operating system, the architecture and the mode — the request for support counts a
`support_prompt` when it shows and which button closed it, and the installers count one
install and one uninstall, saying which system and whether the app came from a release or was
compiled on the machine. Both go to `3dneweraai.com/ping`, an endpoint of the site that holds
the Google Analytics secret and forwards the count without passing the IP address on: the
country Cloudflare already knows goes instead.

Also under that switch, the app sends Sentry **usage metrics** — numbers with a few fixed labels,
no installation id: how often each tool is called (by MCP or by the assistant), how long it
took and how it ended, which menu items are chosen (by their Portuguese label), and for each
assistant session how it ended, how many steps, tokens and dollars it took — and a **trace of
each request to the assistant** for Sentry's AI agent monitoring: one span per call to the
model with its model, tokens and estimated cost, and one per tool it ran, by name. Never the
request, the model's words, the system prompt or what the tools were given and answered; a model name you typed yourself goes as `custom`, and a tool name the model made up as `unknown`. A
run sends at most 20,000 metrics, and a quarter of the MCP tool calls are kept as traces (all
of them are counted); see [`newera-telemetry`](crates/newera-telemetry/src/usage.rs). A build made without the project's keys reports
through the same endpoint, so installing from source counts like any other install;
`cargo build` on a clone and CI count nothing. The hosted service keeps only what it needs:
your email, your projects and usage, never the conversation. See the
[privacy policy](https://3dneweraai.com/privacy/).

Apart from that switch, the desktop app asks GitHub's public API for the latest release when it
opens, sending nothing about the installation, and says in its status bar when a newer one is
out.
</details>

**More reading:** [architecture](docs/ARCHITECTURE.md) ·
[standards and sources](docs/STANDARDS.md) · [showcase](docs/SHOWCASE.md) ·
[distribution](docs/DISTRIBUTION.md) · [roadmap](docs/ROADMAP.md) ·
[changelog](CHANGELOG.md)

## License

Licensed under either of [Apache License 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT), at your option.
