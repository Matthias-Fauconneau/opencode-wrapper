# Sandboxed OpenCode Wrapper (`bwrap` + Fish)

A Bubblewrap (`bwrap`) wrapper for **OpenCode** (`opencode` CLI, headless web server, and `opencode-desktop`) designed for Linux systems (tested on Gentoo + OpenRC + Niri Wayland) that isolates your real `$HOME` while keeping persistent state and local GPU/Wayland access cleanly scoped.

## Features

- **Zero `$HOME` exposure:** Mounts an ephemeral `--tmpfs` over `$HOME` and symlinks/binds only allowed repositories under `/srv/code` (`~/code`).
- **Strict directory scoping:**
  - `opencode <project>` \u2014 mounts **only** `/srv/code/<project>` read-write (and recreates matching `/srv/code/*` symlinks inside the sandbox).
  - `opencode all` \u2014 mounts `/srv/code` read-only with every child Git repository bound read-write.
- **Instant detached web server (`~0.2s`):** `opencode <project>` or `opencode all` stops any lingering server, launches `opencode service` in the background (`setsid -f`) on port `4096`, runs `opencode pair`, and opens the pairing URL in your browser via `xdg-open`.
- **Persistent state outside `$HOME`:** Stores configuration, SQLite session database (`opencode.db`), logs, and a static `OPENCODE_SERVER_PASSWORD` under `/srv/opencode-sandbox`.
- **Persistent shared `/tmp` & writable `~/.local/bin`:** Binds `/srv/opencode-sandbox/tmp` over `/tmp` and `/srv/opencode-sandbox/local-bin` over `~/.local/bin` so scratch files and locally built binaries persist across restarts without exposing host `/tmp` or `~/.local/bin`.
- **Pure Wayland + NVIDIA support:** Exposes Wayland/D-Bus sockets and synthetic `/sys` + `/dev/nvidia*` nodes without X11/XWayland. Agents can launch interactive Wayland GUI viewers (e.g., `glbviewer`) in the background (`cmd &`) or serve rendered images via a temporary `localhost` HTTP server for inline web UI previews.

## Prerequisites

- `bubblewrap` (`bwrap`)
- `fish` shell
- `opencode` (`/usr/bin/opencode`) and optionally `opencode-desktop` (`~/.cargo/bin/opencode-desktop`)
- `sqlite3`, `openssl`, `iproute2` (`ss`), and `xdg-utils` (`xdg-open`)
- `openssh` (`ssh-agent`, `ssh-add`), `libnotify` (`notify-send`), and `mako` (for interactive Wayland `ssh-add -c` confirmation toasts)

## Installation

1. **Install the wrapper and Fish completions:**
   ```fish
   doas install -m 0755 opencode /usr/local/bin/opencode
   mkdir -p ~/.config/fish/completions
   cp opencode.completions.fish ~/.config/fish/completions/opencode.fish
   ```

2. **Install the default OpenCode configuration:**
   ```fish
   mkdir -p /srv/opencode-sandbox/config/opencode
   cp opencode.jsonc /srv/opencode-sandbox/config/opencode/opencode.jsonc
   ```

3. **Set your LM Studio (or provider) environment variables in Fish:**
   ```fish
   set -Ux LM_STUDIO_API_BASE "http://<your-lmstudio-host>:1234/v1"
   set -Ux LM_STUDIO_API_KEY "<your-api-key>"
   ```


4. **Install the Wayland SSH confirmation helper (for `ssh-add -c` inside the sandbox):**
   ```fish
   mkdir -p ~/.local/bin
   install -m 0755 wayland-askpass ~/.local/bin/wayland-askpass
   ```

## Usage

| Command | Action |
| :--- | :--- |
| `opencode` (outside `/srv/code`) | Start background server in multi-repo mode (`/srv/code`) on `:4096`, pair, and open browser |
| `opencode all` | Explicitly start background server in multi-repo mode (`/srv/code`) and open browser |
| `opencode <project>` | Auto-`cd` to `/srv/code/<project>`, start isolated single-repo server on `:4096`, pair, and open browser |
| `opencode <project> tui` | Launch the terminal TUI inside `/srv/code/<project>` |
| `opencode <project> opencode-desktop` | Launch the desktop GUI inside `/srv/code/<project>` |
| `opencode pair` | Generate a one-time pairing link for the running server |
| `opencode stop` | Gracefully stop the background server and sandbox |

## Sandboxed SSH Agent (`ssh-add -c`)

To let OpenCode run `git fetch` or `git push` over SSH without exposing your unconfirmed host `ssh-agent`:

1. **Install `mako` and `libnotify` (`notify-send`) with `layer=overlay` in `~/.config/mako/config`:**
   ```fish
   doas emerge -av gui-apps/mako x11-libs/libnotify
   mkdir -p ~/.config/mako
   printf "%s
" "layer=overlay" "[urgency=critical]" "default-timeout=0" > ~/.config/mako/config
   ```

2. **Keep your host `ssh-agent` unconfirmed** (so host terminal commands never prompt):
   ```fish
   eval (ssh-agent -c)
   set -Ux SSH_AUTH_SOCK "\$SSH_AUTH_SOCK"
   ssh-add ~/.ssh/id_ed25519
   ```

3. **Populate `~/.ssh/known_hosts` on the host** (mounted read-only into `bwrap` with `StrictHostKeyChecking=yes`):
   ```fish
   ssh-keyscan -t ed25519 github.com >> ~/.ssh/known_hosts
   ```

4. **Automatic sandbox agent:** On launch, `opencode` lazily starts a separate `ssh-agent` at `$XDG_RUNTIME_DIR/opencode-ssh.sock` with `SSH_ASKPASS=~/.local/bin/wayland-askpass`, loads `~/.ssh/id_ed25519` with `-c`, and sets `GIT_SSH_COMMAND="ssh -F /dev/null -o UserKnownHostsFile=$HOME/.ssh/known_hosts -o StrictHostKeyChecking=yes"` (leaving `/etc/ssh` unmounted).

5. **Reset the sandbox agent** (after changing keys or `wayland-askpass`):
   ```fish
   rm -f "\$XDG_RUNTIME_DIR/opencode-ssh.sock"
   ```

## Directory Layout

- `/srv/code/` \u2014 Allowed workspace root containing Git repositories
- `/srv/opencode-sandbox/` \u2014 Persistent sandbox storage (`config/`, `share/`, `state/`, `cache/`, `tmp/`, `local-bin/`, `gitconfig`, `server_password`)

## Inline Media Proxy (`opencode-proxy`)

OpenCode Web rewrites local Markdown image links (`![preview](/media/<file>.png)`) into `<img data-local-image="/media/<file>.png">` without setting `src`.

To render agent-generated images inline without spinning up ad-hoc HTTP servers:
1. Build and install the Rust reverse proxy:
   ```sh
   mkdir -p /srv/opencode-sandbox/bin
   cargo build --release --manifest-path opencode-proxy/Cargo.toml
   cp opencode-proxy/target/release/opencode-proxy /srv/opencode-sandbox/bin/opencode-proxy
   ```
2. `opencode-proxy` listens on `localhost:4097`, serves `/media/*` directly from `/srv/opencode-sandbox/share/opencode/media`, proxies all HTTP/WebSocket traffic to OpenCode on `127.0.0.1:4096`, and injects a small `MutationObserver` script to populate `src` on `img[data-local-image^="/media/"]`.
