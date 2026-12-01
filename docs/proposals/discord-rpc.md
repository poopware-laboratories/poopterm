# Proposal: Discord Rich Presence

Show what Poopterm is doing on the user's Discord profile, such as
**Poopterm**, *running vim*, *in ~/project*, through Vesktop (or another
arRPC-based client) or the official Discord client. The user needs no bot
token and no application ID. Nothing is shown until they turn it on, and
then only the fields they choose.

The short version: Discord's local RPC socket is the only supported way for
a program to set a user's activity, and every client tested here requires a
**registered application ID** in the handshake. "No application ID" can
therefore only mean that the user never has to supply one. Poopterm ships
its own public ID, the way every game with Rich Presence does. Section 1
shows why no transport works without one.

Claims are marked **[verified]** (checked on this machine on 2026-12-01, or
read in Discord's own documentation) or **[assumed]** (from community
descriptions or reasoning, still to be checked). Per AGENTS.md's clean-room
rule, this plan used specifications, READMEs, issue threads and observed
socket behavior, never another implementation's source.

## 1. How presence reaches Discord

### Discord's local RPC (IPC)

From Discord's RPC documentation **[verified, docs]**:

- **Socket.** A Unix socket named `discord-ipc-N` (N from 0 to 9; clients
  try each and keep the first that connects) in the first set variable of
  `XDG_RUNTIME_DIR`, `TMPDIR`, `TMP`, `TEMP`, falling back to `/tmp`. On
  Windows it is the named pipe `\\?\pipe\discord-ipc-N`.
- **Frames.** A 4-byte opcode and a 4-byte payload length, then that many
  bytes of UTF-8 JSON. Opcodes: 0 `HANDSHAKE`, 1 `FRAME`, 2 `CLOSE`,
  3 `PING`, 4 `PONG`. The documentation's example bytes are little-endian;
  the probe below confirms it **[verified, observed]**.
- **Handshake.** `{"v":1,"client_id":"<application id>"}`. On success the
  server answers with a `FRAME` carrying the `READY` event.
- **Commands.** Later frames carry `{"cmd":…,"args":…,"nonce":…}`. Most
  commands need `AUTHORIZE`/`AUTHENTICATE` (OAuth2), and unapproved
  applications are limited to a small number of testers.
  `SET_ACTIVITY` with `{"pid":…,"activity":{…}}` is the exception: it
  needs no OAuth2 **[assumed: the behavior every Rich Presence game relies
  on; the documentation page was too long to read in full, so the exact
  wording on `SET_ACTIVITY` still has to be checked]**.

**Why the client ID matters.** The activity's title is the application's
**name** as registered in the Developer Portal, and its images are that
application's uploaded **art assets**, named by key **[assumed: widely
described; Discord's documentation of the activity object still has to be
checked line by line]**. The ID is how the client knows which name and art
to show. It is public (every game ships its own) and is not a secret or a
credential. A bot **token** is a different thing and is never needed.

### What Vesktop, and arRPC inside it, exposes

- **arRPC** is an MIT-licensed, open implementation of Discord's local RPC
  servers. It speaks IPC, the local WebSocket and HTTP, and scans processes.
  Its README lists `SET_ACTIVITY` among the few commands it supports, and
  says it relays what it receives over a "bridge" WebSocket to a web client
  **[verified, README]**. Vesktop has arRPC built in, enabled in Vesktop's
  settings ("Enable Rich Presence via arRPC") **[verified, Vesktop issue
  #481 and the arRPC README; the exact setting name may have changed]**.
- **Observed on this machine [verified, observed].** Vesktop itself is not
  installed here. **Equibop 3.3.4**, the Equicord fork of Vesktop, is.
  While it runs:
  - it owns `$TMPDIR/discord-ipc-0`
    (`/var/folders/…/T/discord-ipc-0`) and listens on TCP
    `127.0.0.1:6463`. Nothing listens on 1337, so the standalone arRPC
    bridge port is not exposed;
  - a handshake with client ID `0`, `1`, `abc`, `100000000000000000`,
    `100000000000000001`, `1234567890123456780` or
    `1234567890123456789` is answered with a `CLOSE` frame (opcode 2),
    `{"code":4000,"message":"Invalid Client ID"}`, and the connection
    closes;
  - an empty `client_id` gets `{"code":4000,"message":"No Client ID
    Specified"}`.

  Well-formed but unregistered snowflakes are rejected, so the server does
  more than check the format: it looks the ID up, or checks it against
  something **[assumed: an application lookup; not observed directly]**.
  The probe only performed handshakes. It never sent `SET_ACTIVITY` with a
  valid ID, because that would change the account's visible presence.
- **Equibop is not Vesktop.** Vesktop's behavior is **[assumed]** to match,
  since both embed arRPC. Step 1 below re-checks it on a machine with
  Vesktop.

### Routes considered and rejected

| Route | Why not |
|---|---|
| Any or fake client ID over IPC | Rejected at the handshake (observed above). The official client also rejects unknown IDs **[assumed]**. |
| Passing a name and image URLs directly, without an application | The local RPC's activity takes its title from the application. arRPC adds nothing documented for this. |
| A Vencord/Equicord plugin (CustomRPC-style) that Poopterm feeds over a local socket | The user would have to build their client mod with a third-party plugin. CustomRPC's own guide still asks for an application ID. Setting activity from inside a modified client is client modification, a less defensible ToS position than the official RPC. It also works on neither the official client nor stock Vesktop. |
| arRPC's bridge WebSocket (1337) | It flows from arRPC to a web client, not from producers. Vesktop does not expose it (observed). |
| Discord's gateway or REST API with the user's token | That is a self-bot. Never (see Risks). |

### The design: our own IPC client and a project application ID

- **One application, owned by the project.** A maintainer registers
  "Poopterm" in Discord's Developer Portal once, uploads the logo as the
  art asset `poopterm`, and creates **no bot user**. Its public ID is a
  constant in the source. Users register nothing.
- **Our own client, no new crates** (AGENTS.md). A module `src/discord/`
  beside `src/dbus`:
  - `frame.rs`: encoding and decoding frames, pure. It refuses a length
    over 64 KiB, an unknown opcode or invalid UTF-8.
  - `json.rs`: a small JSON writer for the few objects we send (string
    escaping per RFC 8259), and a bounded reader that extracts only `cmd`,
    `evt`, `code` and `message` from replies. Payloads are tiny; no general
    JSON library is needed.
  - `locate.rs`: candidate socket paths from the environment (section 3),
    pure and tested with fake environments.
  - `activity.rs`: from tab state and settings to the activity's fields,
    pure. This is where the privacy rules live, and where most of the tests
    go.
  - `client.rs`: a worker thread with `std::os::unix::net::UnixStream`.
    It connects, handshakes, sends `SET_ACTIVITY`, answers `PING` with
    `PONG`, and reconnects with backoff. It uses no `unsafe` and does not
    touch the UI thread. The app sends it the latest activity over a
    channel, and only the newest one is kept.
  - Unix only (Linux, the BSDs, macOS), the platforms Poopterm runs on.
    The Windows named pipe is out of scope.
- **Updates are coalesced.** The worker sends at most one update per 15
  seconds, the limit commonly given for `SET_ACTIVITY` **[assumed]**, and
  always sends the latest state after a change. Unchanged activities are not
  re-sent.
- **Clearing.** Pausing, turning the feature off, closing the last window
  or quitting sends `SET_ACTIVITY` with `activity: null` **[assumed: the
  usual way to clear]**, then closes the socket.

## 2. What is shown, and privacy

Off by default, with each field opt-in. The activity describes the
**focused tab of the focused window**.

| Field | Source | Default | Notes |
|---|---|---|---|
| Title | The application's name: "Poopterm" | shown when on | Discord shows it as "Playing Poopterm" **[assumed]**; "Using" cannot be chosen through the local RPC. |
| Large image | Art asset `poopterm` | shown when on | |
| `details`: "running vim" | Foreground job (`tcgetpgrp`, `src/pty/running.rs`), name only | off | Never arguments: `vim secret.txt` shows as `vim`. Optional allow-list: other programs show as "a program". The shell itself shows as nothing (idle). |
| `state`: "in ~/project" | Working directory from OSC 7 (`src/shell_integration`), home shortened to `~` (as `ui::status_bar::cwd_label`) | off | `name` shows only the last component ("in project"); `path` shows the home-relative path. Remote directories (an OSC 7 host that is not this machine) are never shown. |
| Elapsed time | `timestamps.start` when the window opened | off | |

Rules:

- **Nothing about the session leaves unless allowed.** Command arguments,
  hostnames, user names, window titles (OSC 0/2, which programs set
  freely), environment variables and SSH targets are never sent, whatever
  the settings. `ssh` shows as `ssh`.
- **Escape sequences cannot inject text.** Only the program name (from the
  operating system) and the directory are used, and the user enables each
  one. Both are cut to 128 bytes at a character boundary **[assumed
  limit]**, and control characters are removed.
- **Pause shortcut.** A `ShortcutAction::ToggleDiscordPresence` (unbound by
  default, assignable in Settings) clears the
  presence at once and keeps it clear until pressed again or Poopterm
  restarts. The status bar shows a small indicator while presence is live,
  so users see when they are sharing.
- **Optional:** clear while no Poopterm window has focus
  (`discord_hide_when_unfocused`).

## 3. Configuration

Flat keys in `config.toml`, like the existing ones (`config::value`).
Unknown keys keep being preserved on save.

```toml
discord_presence = false           # master switch
discord_show_program = false       # "running vim"
discord_programs = []              # if non-empty, only these names are shown; others show as "a program"
discord_show_directory = "off"     # "off" | "name" | "path" (home-relative)
discord_show_elapsed = false
discord_hide_when_unfocused = false
discord_client_id = ""             # empty = Poopterm's own application; set to use your own name and art
```

Settings gets a "Discord" section with the same switches and a line
saying what is sent.

## 4. Where the socket is

The same search order applies everywhere (section 1): `XDG_RUNTIME_DIR`,
`TMPDIR`, `TMP`, `TEMP`, `/tmp`, names 0 to 9. On top of that:

| Platform | Client | Path | Status |
|---|---|---|---|
| macOS | Discord, Vesktop, Equibop | `$TMPDIR/discord-ipc-N` (`/var/folders/…/T/`) | **[verified, observed]** for Equibop |
| Linux | Discord, Vesktop (native packages) | `$XDG_RUNTIME_DIR/discord-ipc-N` | **[verified, docs]** |
| Linux | Vesktop, Flatpak (`dev.vencord.Vesktop`) | `$XDG_RUNTIME_DIR/.flatpak/dev.vencord.Vesktop/xdg-run/discord-ipc-N` | **[assumed]**. The sandbox's runtime directory; issue #481 reports Flatpak setups needing workarounds. |
| Linux | Discord, Flatpak (`com.discordapp.Discord`) | `$XDG_RUNTIME_DIR/app/com.discordapp.Discord/discord-ipc-N` | **[assumed]** |
| Linux | Discord, Snap | `$XDG_RUNTIME_DIR/snap.discord/discord-ipc-N` | **[assumed]** |
| FreeBSD, OpenBSD, NetBSD | No official client; Vesktop or arRPC where packaged | Same search order | **[assumed]**. Untested. |

If Poopterm itself runs in a Flatpak, it needs
`--filesystem=xdg-run/discord-ipc-*` (or the Flatpak Vesktop paths)
**[assumed]**.

`locate.rs` returns every candidate in order and the worker tries them in
turn. A missing socket is normal (Discord not running) and is not an error.

## 5. Degrading gracefully

| Situation | Behavior |
|---|---|
| No socket | Silent. Retry with backoff (5 s, doubling to 5 min), and at once when the user turns the feature on. |
| Handshake answered with `CLOSE` 4000 (bad ID) | Logged once, shown in Settings ("Discord rejected the application ID"). No retry until the ID changes. |
| Socket closes mid-session (client quit or updated) | Reconnect with backoff; send the latest activity again. |
| Official Discord client | The same protocol, and the reference behavior. |
| arRPC or Vesktop with Rich Presence turned off in its settings | No socket: as "no socket". |
| Reply larger than 64 KiB, or malformed | Drop the connection; back off. |

The worker never blocks the UI thread and never delays the PTY. With the
feature off, no thread starts and nothing is touched.

## 6. Risks

- **Discord's Terms and self-bots.** Self-bots automate a *user account*
  through its token on Discord's gateway or API. This design does neither.
  Poopterm never sees, stores or asks for a token, makes no network
  connections to Discord, and only talks to the local socket the client
  offers to third-party programs, with a registered application's public
  ID, exactly as games do. It reads nothing from the account (no messages,
  friends or guilds). It sends `SET_ACTIVITY` and nothing else, never the
  OAuth2 commands. Keep it that way: any feature that would need
  `AUTHORIZE` or a token is out of scope.
- **The project's application.** Someone must own it in the Developer
  Portal (an account with 2FA, ideally a team). If it is deleted or
  suspended, every handshake fails with 4000, and users can set
  `discord_client_id` to their own.
- **arRPC, Vesktop or Equibop changes.** arRPC calls itself experimental,
  and clients are free to change validation, ports or socket names. The
  observed behavior here is one version of one fork (Equibop 3.3.4). Tests
  pin our framing to the documented protocol, not to a client's quirks.
- **Discord changes.** Discord could restrict local RPC further (it already
  limits most commands to approved applications). Presence is a nicety:
  failures stay silent.
- **Privacy mistakes.** The defaults send nothing. The pure
  `activity.rs` has tests for every rule in section 2 (arguments never
  appear, remote directories never appear, the allow-list, truncation and
  control characters).

## 7. Steps

1. **Confirm the assumptions.** With a registered test application:
   handshake and `SET_ACTIVITY` against Vesktop (stock, and Flatpak on
   Linux), Equibop and the official client. Record which fields show, the
   activity types accepted, the clear behavior, the rate limit and the
   field length limits. Update this document's **[assumed]** marks.
2. **Register the Poopterm application** (maintainers), upload the art
   asset, and put the ID in the source.
3. `src/discord/frame.rs`, `json.rs`, `locate.rs`: pure, with tests,
   including frames split across reads and oversized lengths.
4. `activity.rs`: from tab state and settings to an activity, with the
   privacy rules and their tests.
5. `client.rs`: the worker thread, backoff and coalescing, tested against a
   fake server on a socket pair (like `src/dbus/test_bus.rs`).
6. Wiring in `src/app`: focus, foreground job and OSC 7 changes feed the
   worker. Add the config keys, the Settings section, the pause shortcut
   and the status-bar indicator.
7. Documentation: the README's feature list and a note in the Settings
   help on what is shared.
