//! The riff daemon (#716, 01M4Z60B7FCREZDCTVR73WWRY1): it owns the
//! sessions of riff on this machine. A systemd user unit runs it
//! ([`crate::service`]).
//!
//! # Design
//!
//! The daemon starts and stops each session through a [`Runtime`]: on
//! Linux, rootless podman. It gives each session a Unix socket of its
//! own (01M4Z60B7W6F3CC5XJE0VS7Y86). `riff` talks to the daemon on the
//! control socket. In each container, `riff relay` talks to the daemon
//! on the socket of its session ([`crate::session_relay`]).
//!
//! ```mermaid
//! flowchart LR
//!     R["riff run issue-12"] -- "control socket" --> D["riff daemon<br/>systemd user unit"]
//!     D -- "Runtime: podman" --> C1
//!     D -- "Runtime: podman" --> C2
//!     subgraph C1["container riff-issue-12-ID8"]
//!         L1["riff relay"] --> K1["claude -p"]
//!         S1["/run/riff/riff.sock"]
//!     end
//!     subgraph C2["container riff-issue-9-ID8"]
//!         L2["riff relay"] --> K2["claude -p"]
//!         S2["/run/riff/riff.sock"]
//!     end
//!     L1 -- "its own socket" --> D
//!     L2 -- "its own socket" --> D
//! ```
//!
//! # The folder of the daemon
//!
//! The daemon keeps its sockets in [`dir`]: `daemon` in the data folder
//! of riff ([`crate::run::data_dir`]), with mode 0700
//! (01M4ZDTVQEHD87WD5TSN93XFSS).
//!
//! `RIFF_DATA` ([`crate::run::DATA_VAR`]) moves the data folder
//! (01M53YP97S9BDMFBN0X5G444MY). The daemon of the real-session test runs
//! there, beside the daemon of the machine: with its own socket and its
//! own session folders. It never acts as the daemon of the unit
//! ([`crate::run::machine_data`], 01M53YP9AHPZ9YPNQFJ1SYZGWF).
//!
//! | Path | Holds |
//! |---|---|
//! | `riff.sock` | The control socket: `riff run`, `riff daemon status`. |
//! | `sessions/NAME/` | The folder of the socket of the session `NAME`, with mode 0700. |
//! | `sessions/NAME/riff.sock` | The socket of that session. |
//! | `live/NAME.json` | The [`Record`] of the session `NAME`, with no secret. |
//! | `limit.json` | The limit of the host ([`crate::room`]), when `riff daemon limit` set it. |
//! | `waves.json` | The waves that the daemon runs ([`crate::wave`]). |
//! | `watches.json` | The async operations that the daemon watches ([`crate::watches`]). |
//!
//! The old riff of peers kept its state in this folder too: `state/`,
//! each `state.lost-MS/`, `invites.json` and `forges.json`. The daemon
//! does not read, change or delete them (01M53NGWFBWR1WMJWC2DHVHJ3T).
//!
//! The daemon binds the folder of a session at [`IN_SESSION`] in its
//! container, and sets [`SOCKET_VAR`] (01M4ZDTVSP0T1YENKAWGKA114D). The
//! bind has no write: a connect to a socket needs no write of its folder,
//! and no process of the container can rename the socket or put another
//! in its place (01M7GJBEG0S8N30EXD7DWYTKK8). Its listener tells the
//! daemon which session asks: one listener for each session. No other
//! session has that bind. The daemon refuses a spec that binds its
//! folder, a folder above it, or a path in it ([`Daemon::check`]). So a
//! session cannot reach the socket of another session, or the control
//! socket. The folder of a session goes at the end of the session.
//!
//! A path of a socket can be longer than the address of a Unix socket
//! takes (108 bytes). On Linux, riff binds and connects through a
//! descriptor of the folder ([`crate::platform::Socket`]).
//!
//! # The daemon and riff-server
//!
//! The daemon keeps no state of the riff and has no key of its own
//! (01M53NGW3FR555TWP8Z8HHRVDJ). riff-server holds the claims, the
//! messages and the wakes. The daemon makes the claim of each item on
//! riff-server as the worker session of the item, with the sign-in of
//! the person on this machine (01M53NGWTNC3655ZZJ76M1R5R7). The riff
//! tools of each session act on riff-server through the daemon
//! ([`Daemon::tools_of`]).
//!
//! # The token of a session on GitHub
//!
//! Before the start of each container, the daemon asks riff-server for
//! the token of the session on GitHub, as the person, and gives the
//! container a folder with the token ([`gh_token`],
//! 01M6WPMNXN1BSBEH74TG5DDRTF). It renews the token 10 minutes before its
//! end, and revokes it at the end of the session. A new daemon takes up
//! the token of a session that runs. No container gets the token of the
//! person (01M6Z87A04EXTT1FFJSJ1EM6TB): with no token of an App, no
//! worker and no verify starts, and the lead starts with no token on
//! GitHub. `riff daemon status` names each such repository, with the fix
//! and a prompt for `claude` on the host (01M6Z87JTXW0Y99X08VHA2SSSR).
//!
//! # The relay
//!
//! The daemon binds its own binary at [`RELAY_BIN`] in each container,
//! with no write, and runs `RELAY_BIN relay -- COMMAND`: `riff relay` is
//! the entrypoint (01M4Z60B7KEV0H161RBZ1SDRY2, 01M4ZHSZZDH0C01A5EVD0KFY14).
//! On a Mac, its own binary is a Mach-O file, so it binds the Linux riff
//! beside it ([`crate::release::session_riff`], 01M6Z8FM5F0Y7BQYNF8XS1B0T2).
//! The relay gives `claude` each input, and sends the daemon each event
//! ([`crate::session_relay`]).
//!
//! A session image can have an older libc than the host. So before each
//! start, the daemon reads the ELF of that binary ([`Daemon::check_relay`]).
//! When it is not static, for example a riff of `cargo install`, the
//! daemon starts no container, and the error names `riff update`
//! (01M510NW8YEVMQKD6RWJPW38N3). It reads the file at each start: after
//! `riff update`, the path holds the static riff, and the next start
//! works with no restart of the daemon.
//!
//! # The protocol
//!
//! JSON, one message on each line (01M4ZDTVVV56X964S28GS6K2Z2). The
//! first line of each connection on the control socket is a [`Hello`]:
//! the version [`PROTOCOL`] and one [`Ask`]. The daemon refuses another
//! version, and says to start it again with this riff. The daemon
//! answers with [`Say`] lines. [`Say`] is a tagged enum, so serde reads a
//! map in a line through buffered content: a map with number keys, for
//! example [`WaveShown::waits`], reads its keys with
//! [`riff_core::number_keys`] (01M74BVSFDAE67FA1PRYK7E2PN).
//!
//! | Ask | The daemon says |
//! |---|---|
//! | [`Ask::Status`] | [`Say::Status`] |
//! | [`Ask::Ps`] | [`Say::Ps`]: the riff processes of the host and of each container ([`Daemon::ps`], [`crate::ps`]) |
//! | [`Ask::Image`] | [`Say::Line`] for a pull, then [`Say::Done`] or [`Say::Failed`] |
//! | [`Ask::Start`] | [`Say::Started`], each [`Say::Event`] and [`Say::Stderr`], and a [`Say::Line`] for each kept note of the relay ([`SessionAsk::Note`]), then [`Say::Ended`] or [`Say::Failed`] |
//! | [`Ask::Follow`] | each [`Say::Event`] after a number, and each [`Say::Line`] of the daemon about the session in its place, then as [`Ask::Start`]. For a session that ended in the last [`KEEP_END`]: then [`Say::Ended`] |
//! | [`Ask::Join`] | [`Say::Done`] when the daemon runs the wave and serves the repository, or [`Say::Failed`] |
//! | [`Ask::Leave`] | [`Say::Line`] for each step, then [`Say::Done`] when the host had the part workers or a session to end, or [`Say::Failed`] ([`Daemon::leave_repo`]) |
//! | [`Ask::StopLead`] | [`Say::Line`] for each step, then [`Say::Done`] when the lead of the repository ended, or [`Say::Failed`] ([`Daemon::stop_lead`]) |
//! | [`Ask::Takeover`] | [`Say::Line`] while the turn stops or ends, [`Say::Held`], then [`Say::Done`] after the go on, or [`Say::Failed`] |
//! | [`Ask::Sweep`] | [`Say::Line`] for each folder that the daemon removed, and for each folder whose work is over that it kept, or one line that it removed none, then [`Say::Done`] ([`sweep`]) |
//! | [`Ask::End`] | [`Say::Line`] for the free item and the stop, then [`Say::Done`], or [`Say::Failed`] ([`Daemon::end_session`]) |
//! | [`Ask::Restart`] | [`Say::Line`] with the decision, then [`Say::Done`] ([`Daemon::restart_now`]) |
//! | [`Ask::Restarting`] | [`Say::Line`] for each lead on the host that got the note of the new start, then [`Say::Done`] ([`Daemon::tell_leads_restart`]) |
//!
//! After [`Ask::Start`] or [`Ask::Follow`], `riff` can send
//! [`Then::Stop`]: the daemon stops the container. When `riff` closes the
//! connection, the session goes on: the daemon owns it. After
//! [`Say::Held`], `riff takeover` sends [`Then::GoOn`].
//!
//! `riff run` asks [`Ask::Follow`] after a new start of the daemon, with
//! the number of the last event that it showed
//! (01M4ZKX0F25S284R0N7KZVTHNA). `riff daemon events NAME` asks it with
//! the number 0 ([`show_events`]).
//!
//! On the socket of a session, the first line is a [`SessionAsk`]. The
//! daemon takes a version of the protocol from [`PROTOCOL`] - 1 to
//! [`PROTOCOL`] + 1 there ([`compatible`], 01M4ZHSZPRYK42C20ETXM3HJZ2):
//!
//! | Ask | The daemon |
//! |---|---|
//! | [`SessionAsk::Hello`] | says [`Say::Session`]: the session ID, the item and the name of the container |
//! | [`SessionAsk::Relay`] | relays the session ([`crate::session_relay`]) |
//! | [`SessionAsk::Mcp`] | serves the riff tools of the session that only talk, on its riff-server ([`Daemon::tools_of`]) |
//! | [`SessionAsk::Watch`] | says [`Say::Line`] at the next wake of the session, from riff-server ([`World::wake`]) |
//! | [`SessionAsk::Follow`] | says [`Say::Line`] at each wake of the session, until the relay leaves ([`World::wakes`]) |
//! | [`SessionAsk::Denied`] | posts the refusals of auto mode of the session, and says [`Say::Posted`] ([`Daemon::post_denials`]) |
//! | [`SessionAsk::Prompt`] | ends the block of the lead on riff-server, and says [`Say::Done`] ([`Daemon::prompted`]) |
//! | [`SessionAsk::Idle`] | keeps the end of the turn of the lead, looks at an old lead again soon, and says [`Say::Done`] ([`Daemon::turn_ended`]) |
//! | [`SessionAsk::GhCalls`] | adds the calls of `gh` of the session to the tally of the calls, and says [`Say::Done`] ([`Daemon::tally_calls`], [`crate::ghcalls`]) |
//! | [`SessionAsk::Note`] | keeps the note of the relay as a line of the session, at most [`NOTES`] of them, each cut to [`NOTE_MAX`] characters with no control character and no secret ([`kept_note`]), writes it to its log, and says [`Say::Done`] (01M7G824SYKB3BN2MN9A9JKAG0) |
//! | [`SessionAsk::NoteKey`] | takes the key of the notes of the relay as the first ask of the container, keeps its seal in the record on disk, and says [`Say::Done`] ([`NoteKey`]) |
//!
//! Each ask of a container other than [`SessionAsk::NoteKey`] that comes
//! before the key shuts the key: the daemon takes no key of that
//! container from then on.
//!
//! # A session
//!
//! Each start waits for room in the limit of the host ([`crate::room`]).
//! While a start of `riff run` waits, the daemon says why with
//! [`Say::Line`]. A [`Then::Stop`], or the end of the connection, before
//! the start starts nothing (01M4ZV3B6VS0RAR0P7MRHKE8CQ). The waves of
//! the daemon start their sessions in the same line ([`crate::wave`]).
//!
//! The daemon takes each event of the relay in order, takes each secret
//! out of it ([`Scrub`]), writes it to `events.jsonl` in the folder of
//! the session, and sends it to each `riff` that follows the session.
//! The event with the sequence number N is line N of `events.jsonl`. At
//! the `result` of the turn, it closes the input: `claude` ends. When
//! the daemon cannot keep an event, it closes the connection of the
//! relay with no ack. The relay connects again and sends the event
//! again. The daemon acks the exit of `claude` only when it has each
//! event before it (01M4ZHSZMH4Y8CB41FYGE3C3R2).
//!
//! A session ends when the daemon has the exit of the relay, or when its
//! container ends (01M4ZHT03MAH0B5Q4S6GZC5JRP). A [`Then::Stop`] stops
//! the container: the relay gives `claude` the SIGTERM.
//!
//! At the end of each session but the lead, the daemon sums the tokens
//! of its claim from the transcripts in its Claude folder, and puts the
//! sum on the issue of its item in the background
//! ([`crate::usage::Meter::session_ended`], 01M588N85Z94PX1ZP0BDXTPX83).
//! The marks and the `gh` come from [`World::meter`].
//!
//! The daemon keeps each line that it says about a session, for example
//! why it stops the container. A new follower gets each one in its place
//! among the events (01M57GCZXZZRPGGWC5HZS49DGM). After the end, the
//! daemon keeps the end of the session for [`KEEP_END`]: the log of its
//! events, its lines and how it ended (01M57GCZVJAHAMPEYY1T6GA48P). A
//! follow in that time gets them, as a follower that stayed. So `riff
//! daemon events --host` gets the end of a session that ended between
//! two pages ([`remote`]).
//!
//! `claude -p` does not end while one of its background tasks runs. The
//! end of each task starts a new turn. So a session can stay up after
//! the close. When no event comes for the quiet limit after the close
//! ([`QUIET_LIMIT`]), the daemon stops the container, and tells each
//! `riff` that follows the session why (01M4ZSZX77AJDGWNQMGBPV2QXG). Each
//! event moves the end of the quiet.
//!
//! A session of a wave has the shorter [`EXIT_GRACE`] in place of the
//! quiet limit, but only while `claude` runs no background task. The
//! last `background_tasks_changed` event says it ([`background_tasks`]).
//! While it lists one task or more, the session of a wave has the quiet
//! limit too (01M5P26VPJA73WCPVZY6CPG9HD, 01M5R0QFM265CCKTADK4T5XREQ).
//!
//! ```mermaid
//! sequenceDiagram
//!     participant D as riff daemon
//!     participant C as riff relay and claude -p
//!     C->>D: result
//!     D->>C: close the input
//!     C->>D: background_tasks_changed: one task runs
//!     Note over D,C: a wave session: the quiet limit, not the grace
//!     Note over C: the task ends: a new turn
//!     C->>D: background_tasks_changed: no task
//!     Note over D,C: a wave session: the grace counts now
//!     C->>D: init, ..., result
//!     Note over D,C: no event for the quiet limit
//!     D->>C: stop the container
//! ```
//!
//! # The watches
//!
//! A riff command that starts an async operation of the release cycle
//! registers a watch in [`FILE`](crate::watches::FILE): on the host, the
//! command writes the file; in a container, the lead asks the daemon on
//! its socket ([`ServerCall::Watch`]). [`Daemon::watch_every`] looks at
//! each watch, and posts one message to the lead of the repository when
//! the operation ends (01M5RGCW5NCKQYA61RM63914TX,
//! 01M5RGD0RTXYA7FF5K1TH72MGX). See [`crate::watches`] for the design.
//!
//! ```mermaid
//! sequenceDiagram
//!     participant C as riff release cut
//!     participant D as riff daemon
//!     participant G as GitHub
//!     participant L as the lead
//!     C->>D: ServerCall::Watch (or the file, on the host)
//!     loop each minute
//!         D->>G: the state of the CI run
//!     end
//!     D->>L: one message at the end, then the watch goes
//! ```
//!
//! # The note before a new start
//!
//! A new start of the daemon on a new riff cuts the riff tools of the
//! lead for a moment. So before it, the daemon posts one note to each lead
//! on its host, as the person of the lead
//! ([`Daemon::tell_leads_restart`], 01M5SNV7H3739PXW73H14XM4B8). It does
//! so in each of the three ways to start again: `riff daemon restart`,
//! its own look at the end of each session
//! ([`Daemon::restart_when_old`]), and `riff update`, which asks it
//! first ([`Ask::Restarting`]). A daemon of an older riff knows no such
//! ask, and `riff update` starts it again all the same.
//!
//! ```mermaid
//! sequenceDiagram
//!     participant U as riff update
//!     participant D as riff daemon
//!     participant L as each lead on the host
//!     participant M as systemd
//!     U->>D: Ask::Restarting
//!     D->>L: one note: the daemon starts again, keep your state in your notes
//!     D-->>U: Say::Done
//!     U->>M: try-restart riff.service
//! ```
//!
//! # The wakes of a session
//!
//! A worker or a verifier gets each `riff tell` to it and each message
//! that wakes it, as a session in a container does
//! (01M5792DP1KZR2XGSCMRWDHCGZ). While the session runs, the daemon
//! watches its wakes on riff-server ([`World::wakes`]). While the input
//! of `claude` is open, from the start until the first `result`, the
//! daemon gives each wake as one input: the line of `riff watch --once`
//! ([`text::wake_line`]) on the stdin of `claude`.
//! During a takeover, the wake waits, and `claude` gets it after the go
//! on. A new watch of riff-server gives the newest unread wake again:
//! the daemon gives each wake once.
//!
//! After the close, the session ended its work. The daemon tells the
//! sender of each wake that the session does not read the message
//! ([`World::refuse`], [`text::wake_refused`],
//! 01M5792DRA12JD032F3H8JVC0Z), once for each sender
//! (01M57AVKBHFVYJBRT0W2ZTAJDK). After the end of the session on
//! riff-server, riff-server refuses a `riff tell` to it. The lead waits
//! for its wakes itself: `riff relay watch`.
//!
//! ```mermaid
//! sequenceDiagram
//!     participant L as lead
//!     participant E as riff-server
//!     participant D as riff daemon
//!     participant C as riff relay and claude -p
//!     D->>E: watch the wakes of the session
//!     D->>C: the start text
//!     L->>E: riff tell SESSION "..."
//!     E-->>D: wake
//!     D->>C: the wake line, as one input
//!     C->>D: result
//!     D->>C: close the input
//!     L->>E: riff tell SESSION "..."
//!     E-->>D: wake
//!     D->>E: tell the lead: the session ended its work
//! ```
//!
//! # The lead
//!
//! The lead is a session with a terminal (01M4Z60B81RTZT71PN5HV0GZHX,
//! 01M501PA2C087SEN4M4QTK5J1E, [`crate::lead`]). [`Ask::Start`] with [`Start::terminal`] starts it
//! with [`Runtime::start_terminal`]: conmon holds its terminal, and
//! `riff` attaches to it. Its command is `riff relay --terminal --
//! claude ...`: the relay adds the riff tools. The lead does not wait
//! for room, and does not count in the limit of the host: it runs no
//! build of an item. While it runs, the daemon keeps its session on
//! riff-server alive, and at its end it ends that session
//! ([`World::resume`], [`World::leave`]).
//!
//! Each start of a lead has its cause ([`Start::cause`], #2099,
//! 01M7BNP4ZYJCCEK7ZHCJ3EX3SJ). The daemon writes it in the line of the
//! start in its log ([`text::lead_starts`]), keeps it in the [`Record`]
//! of the lead, and `riff daemon status` shows it on the line of the lead
//! ([`text::daemon_status`]):
//!
//! | The cause | Who starts the lead |
//! |---|---|
//! | the start of the daemon | [`Daemon::recover`]: the record of a lead with no container (`Daemon::lead_back`) |
//! | the lead loop | [`crate::lead::claim_start`]: no host held the claim lead |
//! | a start again after a fault | the end of the container of the lead by itself (`Daemon::lead_back`) |
//! | an update of riff | [`Daemon::leads_again`] |
//! | a command of a person | [`crate::lead::take`] for `riff lead move`, with who ran it |
//!
//! # The lead on a new riff
//!
//! A bind of a file keeps the old file, so a lead keeps the riff that it
//! started with, also after `riff update`. The daemon starts it again
//! ([`Daemon::leads_again`], 01M5TC24PB3YC2CC8BA275WSEN,
//! 01M5TC2919TB9XPF42YFNJBP79, 01M5TC29A4Q94NJP7HFC75XCF3). A new daemon
//! looks at its start, when it takes up the sessions that run, and each
//! [`AGAIN_EVERY`]. A lead is old when the file that its container binds
//! at [`RELAY_BIN`] has no link in the container ([`crate::lead::old`]).
//! The relay of a lead relays no event, so the daemon sees the turns of a
//! lead by two facts ([`crate::lead::idle`]). At the end of each turn, the
//! `Stop` hook runs `riff relay idle` ([`SessionAsk::Idle`]): the daemon
//! writes the end in the folder of the lead ([`crate::lead::end_turn`]),
//! and looks again [`TURN_SETTLE`] later ([`Daemon::turn_ended`],
//! 01M6WBX2FQEHW92Y1A5HM4H8BM). The lead is idle while its transcript got
//! no write after the tail of that turn ([`crate::lead::between_turns`]):
//! each message and each tool call of a new turn writes the transcript.
//! A lead with no hook, for example of an older riff, is idle when its
//! transcript got no write in [`LEAD_IDLE`] ([`crate::lead::quiet`]). A
//! lead in a turn waits for the next look. While `riff update` replaced
//! the binary of the daemon itself, the daemon starts no lead: the bind
//! would hold a newer riff than the daemon. The new daemon starts it
//! (01M6WBX2FT7Y9FV9VGGPDBKAHM).
//!
//! ```mermaid
//! flowchart TD
//!     H[the Stop hook: riff relay idle] --> T[write turn-ended, look in 2 s]
//!     T --> L
//!     L[look: each lead] --> D{the binary of the daemon was replaced?}
//!     D -- yes --> N
//!     D -- no --> O{old: the bind has no link?}
//!     O -- no --> N[nothing to do]
//!     O -- yes --> I{idle: no write after the end of the turn,<br/>or no write in 5 minutes?}
//!     I -- no --> W[wait for the next look]
//!     I -- yes --> P[make the start: wave, host, image, relay]
//!     P -- fault --> F[one line in chat, try again at the next look]
//!     P -- ok --> S[podman stop, no leave]
//!     S --> R[podman run: claude --resume ID]
//!     R -- ok --> C[one line in chat: started again]
//!     R -- 3 faults --> E[leave, one line in chat: riff lead start]
//! ```
//!
//! The new container has the same name, session and Claude folder. Its
//! relay makes a new clone at the same path (01M7EY51EMJ6ZEGNW7H852PEGR):
//! only the commits that the lead pushed stay. `claude --resume` gives it
//! the conversation back. Its first prompt
//! ([`text::lead_again`]) tells the lead to start its Monitor again: the
//! old one ended with the old container. The session of the lead on
//! riff-server stays, and so does its place as the lead of the project.
//!
//! # A takeover
//!
//! A person takes over a worker with [`Ask::Takeover`]
//! (01M4Z60B83ZH10HYKW7X1C0SSS, 01M501PABB010P4S8YF7R29XXS). The daemon
//! keeps the takeover in the [`Record`], and tells the relay
//! [`Say::Hold`]: `claude` ends after its turn, and the relay waits
//! ([`crate::session_relay`]). The hold interrupts the turn at once, when
//! the input of `claude` is open (01M51KJ1R9K7A7RW8T8XH8VW43,
//! 01M5RG6C25DB49ZKM03Y93QB1F). With `at_end`, it waits for the end of
//! the turn. The result of a turn that a takeover interrupts is no fail
//! of the session ([`Record::interrupt`]). At the
//! [`Up::Held`] of the relay, the daemon says [`Say::Held`] to `riff
//! takeover`, which runs `claude --resume ID --model MODEL` in the
//! container with the terminal of the person. [`Say::Held`] has the
//! model of the session, which the daemon keeps in [`Record::model`]
//! from `--model` of its command (01M6VD1NSHTJQGR31VZ4689S8J). At
//! [`Then::GoOn`], or at the end of the connection of `riff takeover`,
//! the daemon gives the session back: it
//! tells the relay [`Say::GoOn`], and gives `claude` one new input
//! ([`text::TAKEOVER_GO_ON`]). The quiet limit does not count during a
//! takeover. A restart of the daemon keeps the takeover: a new `riff
//! takeover NAME` gets [`Say::Held`] at once. The daemon refuses a
//! takeover of a session with a terminal, and of a relay of a protocol
//! before 4.
//!
//! [`Up::Held`]: crate::session_relay::Up::Held
//!
//! # A stop of the daemon
//!
//! A stop or a restart of the daemon stops no container
//! (01M4ZDTW00B7N6T9P3MK066KA7). conmon holds each container in a scope
//! of its own ([`crate::podman`]). The relay keeps `claude` running and
//! keeps its events while the daemon is away (01M4Z60B7Z24WBD6HV6ER0WN9K).
//!
//! The daemon keeps a [`Record`] of each session in `live/NAME.json`.
//! At its start, a new daemon reads each record ([`Daemon::recover`]).
//! It takes up each session whose container runs, or when podman cannot
//! say: it binds the socket of the session again in the same folder, and
//! the relay connects again. It removes the record of each other one
//! (01M4ZHT01HH88KPA8628M7VBEY). A lead with no container, for example
//! after a reboot, starts again as the same session while it holds the
//! claim lead of its project, or nobody holds it (`Daemon::lead_back`,
//! 01M77PTJN73R68Z2SRQP0F6V9T, [`crate::lead_host`]). On a locked keyring,
//! for example after a login with a security key, it keeps its session
//! and starts again at the first try after the unlock
//! (01M7BN2EPE81NEN3YZ78VSSG3W).
//!
//! ```mermaid
//! sequenceDiagram
//!     participant R as riff run
//!     participant D1 as riff daemon
//!     participant L as riff relay
//!     participant D2 as new riff daemon
//!     R->>D1: start
//!     D1->>D1: live/NAME.json
//!     L->>D1: event 1, event 2
//!     D1-->>R: event 1, event 2
//!     Note over D1: SIGTERM: the daemon stops
//!     Note over L: keeps event 3
//!     D2->>D2: live/NAME.json: the container runs
//!     L->>D2: hello relay
//!     D2-->>L: resume: events 2
//!     L->>D2: event 3
//!     R->>D2: follow NAME after 2
//!     D2-->>R: event 3
//! ```
//!
//! # A new riff
//!
//! `riff update` puts a new riff on disk, and the daemon goes on with
//! the old one. The daemon runs an old riff when its binary was
//! replaced, or when its unit names another riff ([`stale`]). Two steps
//! start it again on the new riff, only when it is idle: it owns no
//! session but the lead (the new daemon takes the lead up, with its
//! container, its terminal and its socket), no start of `riff run` waits for room, no job of a wave
//! runs, and no real-session test runs ([`Status::busy`],
//! 01M5QVBTXE8YRY44A1C1VP71QS). A start of a wave that waits for room does
//! not count, also with the limit 0: the wave is in `waves.json`, so the
//! new daemon waits for room for it again (01M5MS1Q78AFEY3ZVXNAQXM1FJ).
//!
//! - `riff update` ([`after_update`]): when the `ExecStart` of the unit
//!   is not the `riff` on `PATH`, it writes the unit again with that riff
//!   and the same variables (01M517BTDRKDXD3X84P6AEAF7P). When the
//!   daemon runs an old riff and is idle, it starts the unit again. Else
//!   it says that the daemon starts again after its last session
//!   (01M517BTJ9EV4ZGPYRB6HXJJC9).
//! - The daemon ([`Daemon::restart_when_old`]): at the end of each
//!   session and of each job, and each [`OLD_LOOK`], it looks. When it
//!   is idle, runs an old riff, and is the process of the unit, it asks
//!   systemd once to start the unit again (01M517BTP6BAGTRBYWPX9GPVE0).
//!   The stop stops no container (01M4ZDTW00B7N6T9P3MK066KA7).
//!
//! ```mermaid
//! flowchart TD
//!     U["riff update"] --> X{"ExecStart is the riff on PATH?"}
//!     X -- no --> W["write the unit with the riff on PATH,<br/>systemctl --user daemon-reload"]
//!     X -- yes --> O
//!     W --> O{"the daemon runs an old riff?"}
//!     O -- no --> N["nothing"]
//!     O -- yes --> B{"a session, a start of riff run that waits,<br/>or a job of a wave?"}
//!     B -- no --> R["systemctl --user --no-block try-restart riff.service"]
//!     B -- yes --> L["the daemon starts again<br/>after its last session"]
//!     L --> E["the end of a session or a job, each minute"]
//!     E --> B
//! ```
//!
//! The new daemon then starts the lead again on the new riff, when the
//! turn of the lead has ended: it stops the container of the lead and
//! starts it again, and the conversation goes on ([`Daemon::leads_again`],
//! see "The lead on a new riff" above).
//!
//! At each start, with `update.auto` on, the daemon of a release does
//! each step of `riff init` that needs no person and that is not in
//! step ([`crate::update_steps`], 01M51QFPJAABDP1V7WFY8NQR60): it writes
//! its unit again, and pulls the session image of each wave. When it wrote its
//! unit, it starts again on it as for an old riff. So a new release
//! needs no `riff init`.

use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
use riff_core::build::Build;
use riff_core::name::{Place, SessionUri};
use riff_core::wire::{BotFact, LeadFault, Wake};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::{Notify, mpsc};
use tokio::task::{JoinHandle, JoinSet};
use zeroize::Zeroizing;

use crate::room::{Limit, Room, Slot};
use crate::run::{Scrub, user_line};
use crate::runtime::{Bind, End, Env, Runtime, SessionSpec, Source};
use crate::session_relay::Up;
use crate::wave::{Job, Wave, World};
use crate::{ghcalls, text, usage};
use riff_client::sessions::{LeadCause, Live, Phase};

pub mod facts;
pub mod gh_token;
pub mod log;
pub mod parts;
pub mod release_test;
pub mod remote;
pub mod sweep;

/// The version of the protocol between `riff` and the daemon, and
/// between the relay and the daemon. Version 3 adds the waves
/// ([`Ask::Join`], [`Ask::Leave`]). Version 4 adds the sessions with a
/// terminal, the takeover and the watch of a session.
pub const PROTOCOL: u32 = 4;

/// The wait of `riff daemon restart` before the ask to systemd: the
/// reply to the lead of another host goes first.
pub const RESTART_DELAY: Duration = Duration::from_secs(5);

/// How long `riff host leave --now` waits for a job of the wave that has no
/// container yet: it starts one, and the daemon ends it (#1643).
pub const LEAVE_WAIT: Duration = Duration::from_secs(20);

/// How long `riff lead restart` waits for the container of the lead to end
/// ([`Daemon::stop_lead`], #1644).
pub const LEAD_STOP_WAIT: Duration = Duration::from_secs(30);

/// The time between two looks of the daemon at the sign-in of each lead
/// ([`Daemon::stale_leads`]).
pub const STALE_EVERY: Duration = Duration::from_secs(60);

/// The time between two looks at the free disk of the host
/// ([`Daemon::disk_every`], 01M7G430FB68R1322AT8H94KYR).
pub const DISK_EVERY: Duration = Duration::from_secs(30);

/// How many times the daemon tries to start a lead again after it stopped
/// the old container ([`Daemon::lead_again`]).
const LEAD_STARTS: u32 = 3;

/// The wait between two of those tries: podman removes the old container
/// a moment after its end.
const LEAD_START_WAIT: Duration = Duration::from_secs(1);

/// A lead that ends sooner than this after its start does not start
/// again: its session ends, and a host of the project starts a new lead
/// (`Daemon::lead_back`, #1791).
pub const LEAD_SHORT: Duration = Duration::from_secs(60);

/// The time between two looks of the daemon at the riff of each lead
/// ([`Daemon::leads_again`]).
pub const AGAIN_EVERY: Duration = Duration::from_secs(60);

/// A lead is idle when its transcript got no write for this long
/// ([`crate::lead::quiet`], 01M5TC24PB3YC2CC8BA275WSEN). A turn writes the
/// transcript at each message and each tool call.
pub const LEAD_IDLE: Duration = Duration::from_secs(5 * 60);

/// The variable that gives [`LEAD_IDLE`] of a `riff daemon` in
/// milliseconds. Only a test sets it.
///
/// ```
/// assert_eq!(riff::daemon::LEAD_IDLE_VAR, "RIFF_DAEMON_LEAD_IDLE_MS");
/// ```
pub const LEAD_IDLE_VAR: &str = "RIFF_DAEMON_LEAD_IDLE_MS";

/// The wait between the end of a turn of a lead and the look at it
/// ([`Daemon::turn_ended`], 01M6WBX2FQEHW92Y1A5HM4H8BM): `claude` writes
/// the end of the turn to its transcript first.
pub const TURN_SETTLE: Duration = Duration::from_secs(2);

/// The longest wait of `riff ps` for the processes of one container
/// ([`Runtime::processes`], #1610): a container whose list takes longer
/// shows why, and the others show.
pub const PROCESSES_WAIT: Duration = Duration::from_secs(5);

/// The first protocol of a relay that takes [`Say::Hold`].
pub const TAKEOVER_PROTOCOL: u32 = 4;

/// The name of each socket of the daemon.
pub const SOCKET: &str = "riff.sock";

/// The folder of its socket in a session.
pub const IN_SESSION: &str = "/run/riff";

/// The variable that names the socket in a session.
pub const SOCKET_VAR: &str = "RIFF_SOCKET";

/// The path of the binary of riff in a session (01M4ZHSZZDH0C01A5EVD0KFY14).
pub const RELAY_BIN: &str = "/opt/riff/riff";

/// The folder of the records of the live sessions, in the folder of the
/// daemon.
pub const LIVE: &str = "live";

/// The log of the events of a session, in its folder.
pub const EVENTS: &str = "events.jsonl";

/// After the end of a container, or of the connection of a relay, the
/// longest wait for the exit of the relay.
const GONE_WAIT: Duration = Duration::from_secs(1);

/// How often the daemon looks at the container of a session that it took
/// up while no relay is connected: a relay that gave up does not come.
const LOOK_EVERY: Duration = Duration::from_secs(30);

/// The quiet limit: after the input of `claude` closed, the longest time
/// with no event of the session. Then the daemon stops its container
/// (01M4ZSZX77AJDGWNQMGBPV2QXG). It is longer than the longest check of
/// a session: a `just ci` can take 15 minutes.
pub const QUIET_LIMIT: Duration = Duration::from_secs(30 * 60);

/// The grace of a session of a wave: after the input of `claude` closed,
/// the longest time with no event while `claude` runs no background task.
/// Then the daemon stops the container (01M5P26VPJA73WCPVZY6CPG9HD). A
/// session of a wave leaves no background task at its end. While a task
/// runs, the session has the [`QUIET_LIMIT`].
pub const EXIT_GRACE: Duration = Duration::from_secs(60);

/// How long the daemon keeps the end of a session after the end: its
/// events, its lines and how it ended (01M57GCZVJAHAMPEYY1T6GA48P). It
/// is longer than the gap between two pages of `riff daemon events
/// --host` ([`remote::follow_events`]).
pub const KEEP_END: Duration = Duration::from_secs(5 * 60);

/// The most notes of the relay that the daemon keeps of each container
/// of a session ([`SessionAsk::Note`], 01M7G824SYKB3BN2MN9A9JKAG0).
pub const NOTES: usize = 8;

/// The most characters of a note of the relay that the daemon keeps
/// ([`kept_note`]).
pub const NOTE_MAX: usize = 500;

/// The key of the notes of one relay (01M7GE3KYR7JZHDV5S7PKAZX57): 32
/// random bytes, in lowercase hex. The relay makes it at its start,
/// before the clone and before `claude`, gives it to the daemon
/// ([`SessionAsk::NoteKey`]), and waits for the answer
/// (01M7GJBESDBCHWB7SAT60JETEJ). The daemon takes the first key of each
/// container, and that key again, only as the first ask of the container
/// (01M7GXY2PHRN2RHVC3HW8FMAWT): each other ask first shuts the key, and
/// so does a seal that does not save. A daemon that takes up a session
/// whose record has no seal takes no key for it: the relay of an older
/// riff gives none. Each note has the key
/// ([`SessionAsk::Note`]). Only the relay has it, in its memory: so no
/// other process of the container can send a note. The daemon keeps only
/// its seal ([`NoteKey::seal`]), in the record of the session. The
/// `Debug` of a key does not show it, and a text of another form is no
/// key.
///
/// ```
/// use riff::daemon::NoteKey;
///
/// let (one, two) = (NoteKey::random(), NoteKey::random());
/// assert_ne!(one, two);
/// assert_eq!(one.seal(), one.clone().seal());
/// assert_ne!(one.seal(), two.seal());
/// assert_eq!(format!("{one:?}"), "NoteKey(…)");
/// // The seal is the SHA-256 of the hex of the key: it shows no part of
/// // the key.
/// let hex = "ab".repeat(32);
/// let key: NoteKey = serde_json::from_value(hex.clone().into())?;
/// assert_eq!(key.seal().as_str(), riff::release::sha256(hex.as_bytes()));
/// for bad in ["abc".to_owned(), "AB".repeat(32), "ab".repeat(33), "xy".repeat(32)] {
///     assert!(serde_json::from_value::<NoteKey>(bad.into()).is_err());
/// }
/// # Ok::<(), anyhow::Error>(())
/// ```
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct NoteKey(String);

impl NoteKey {
    /// A new key, from the random bytes of the OS.
    pub fn random() -> NoteKey {
        NoteKey(crate::identity::random_hex::<32>())
    }

    /// The seal of the key that the daemon keeps: its SHA-256.
    pub fn seal(&self) -> NoteSeal {
        NoteSeal(crate::release::sha256(self.0.as_bytes()))
    }
}

impl std::fmt::Debug for NoteKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("NoteKey(…)")
    }
}

impl TryFrom<String> for NoteKey {
    type Error = anyhow::Error;

    fn try_from(text: String) -> Result<NoteKey> {
        hex_of_32(text, "key of the notes").map(NoteKey)
    }
}

impl From<NoteKey> for String {
    fn from(key: NoteKey) -> String {
        key.0
    }
}

/// The seal of a [`NoteKey`]: the SHA-256 of the key, in lowercase hex.
/// It is no secret ([`Record::notes_key`]). A text of another form is no
/// seal.
///
/// ```
/// use riff::daemon::NoteSeal;
///
/// let hex = "0f".repeat(32);
/// let seal: NoteSeal = serde_json::from_value(hex.clone().into())?;
/// assert_eq!(seal.as_str(), hex);
/// assert!(serde_json::from_value::<NoteSeal>("0f".into()).is_err());
/// # Ok::<(), anyhow::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct NoteSeal(String);

impl NoteSeal {
    /// The seal, in hex.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for NoteSeal {
    type Error = anyhow::Error;

    fn try_from(text: String) -> Result<NoteSeal> {
        hex_of_32(text, "seal of a key of the notes").map(NoteSeal)
    }
}

impl From<NoteSeal> for String {
    fn from(seal: NoteSeal) -> String {
        seal.0
    }
}

/// `text` when it is 32 bytes in lowercase hex, the form of a [`NoteKey`]
/// and of a [`NoteSeal`]. The error names `what`, and shows no part of
/// `text`.
fn hex_of_32(text: String, what: &str) -> Result<String> {
    let hex = |b: u8| b.is_ascii_digit() || (b'a'..=b'f').contains(&b);
    if text.len() == 64 && text.bytes().all(hex) {
        Ok(text)
    } else {
        bail!("this is no {what}: riff takes 64 hex digits in lowercase")
    }
}

/// The note `line` of the relay as the daemon keeps it and logs it
/// (01M7G824SYKB3BN2MN9A9JKAG0): one line with no escape sequence and no
/// control character ([`text::plain_line`]), then with no secret of
/// `scrub`, then cut to [`NOTE_MAX`] characters. The scrub reads the text
/// that shows, so a control character in a secret hides no part of it.
/// The cut comes after the scrub, so it leaves no part of a secret.
///
/// ```
/// use riff::daemon::{NOTE_MAX, kept_note};
/// use riff::run::Scrub;
///
/// let scrub = Scrub::new(["sk-ant-oat01-AAAABBBB".to_owned()]);
/// assert_eq!(kept_note("riff relay: cloned.\x1b[2J\x1b]0;x\x07", &scrub), "riff relay: cloned.");
/// assert_eq!(kept_note("a sk-ant-oat01-AAAA\x01BBBB b", &scrub), "a [secret] b");
/// assert_eq!(kept_note("one\ntwo\tthree\u{9b}", &scrub), "one two three");
/// let long = format!("{}sk-ant-oat01-AAAABBBB", "x".repeat(NOTE_MAX - 4));
/// let kept = kept_note(&long, &scrub);
/// assert_eq!(kept.chars().count(), NOTE_MAX);
/// assert!(kept.ends_with('…') && !kept.contains("sk-"), "{kept}");
/// ```
pub fn kept_note(line: &str, scrub: &crate::run::Scrub) -> String {
    text::cut(&scrub.clean(&text::plain_line(line)), NOTE_MAX)
}

/// The longest time that the status waits for the runtime to say the image
/// digest of one container ([`Daemon::status`], 01M5TKPG5WZ1T58FNAMZNP6CJ5).
const DIGEST_LIMIT: Duration = Duration::from_secs(5);

/// The end of a session whose container did not start.
const START_FAILED: Ended = Ended {
    code: None,
    failed: true,
};

/// The variable that gives the quiet limit of a `riff daemon` in
/// milliseconds. Only a test sets it.
///
/// ```
/// assert_eq!(riff::daemon::QUIET_VAR, "RIFF_DAEMON_QUIET_MS");
/// ```
pub const QUIET_VAR: &str = "RIFF_DAEMON_QUIET_MS";

/// [`QUIET_LIMIT`], or the milliseconds of [`QUIET_VAR`].
fn quiet_limit() -> Duration {
    std::env::var(QUIET_VAR)
        .ok()
        .and_then(|ms| ms.parse().ok())
        .map_or(QUIET_LIMIT, Duration::from_millis)
}

/// [`LEAD_IDLE`], or the milliseconds of [`LEAD_IDLE_VAR`].
fn lead_idle() -> Duration {
    std::env::var(LEAD_IDLE_VAR)
        .ok()
        .and_then(|ms| ms.parse().ok())
        .map_or(LEAD_IDLE, Duration::from_millis)
}

/// The folder of the daemon in the data folder `data` of riff.
///
/// ```
/// use std::path::Path;
///
/// let dir = riff::daemon::dir_in(Path::new("/h/.local/share/riff"));
/// assert_eq!(dir, Path::new("/h/.local/share/riff/daemon"));
/// assert_eq!(riff::daemon::socket(&dir), Path::new("/h/.local/share/riff/daemon/riff.sock"));
/// assert_eq!(
///     riff::daemon::session_dir(&dir, "riff-issue-12-1a2b3c4d"),
///     Path::new("/h/.local/share/riff/daemon/sessions/riff-issue-12-1a2b3c4d")
/// );
/// assert_eq!(
///     riff::daemon::record_path(&dir, "riff-issue-12-1a2b3c4d"),
///     Path::new("/h/.local/share/riff/daemon/live/riff-issue-12-1a2b3c4d.json")
/// );
/// ```
pub fn dir_in(data: &Path) -> PathBuf {
    data.join("daemon")
}

/// The folder of the daemon of this process: [`dir_in`] the data folder
/// of riff ([`crate::run::data_dir`]).
pub fn dir() -> Result<PathBuf> {
    Ok(dir_in(&crate::run::data_dir()?))
}

/// The control socket in the folder `dir` of the daemon.
pub fn socket(dir: &Path) -> PathBuf {
    dir.join(SOCKET)
}

/// The repository of each lead in the records of the sessions in the folder
/// `dir` of the daemon: the leads that the first start of a riff with parts
/// gives the part lead (#1643, [`parts::first_start`]).
fn lead_repos(dir: &Path) -> BTreeSet<String> {
    let Ok(entries) = std::fs::read_dir(dir.join(LIVE)) else {
        return BTreeSet::new();
    };
    entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "json"))
        .filter_map(|p| std::fs::read_to_string(p).ok())
        .filter_map(|text| serde_json::from_str::<Record>(&text).ok())
        .filter(|record| record.terminal)
        .map(|record| record.me.place().repo_text())
        .collect()
}

/// The folder of the socket of the session `name`.
pub fn session_dir(dir: &Path, name: &str) -> PathBuf {
    dir.join("sessions").join(name)
}

/// The [`Record`] of the session `name`.
pub fn record_path(dir: &Path, name: &str) -> PathBuf {
    dir.join(LIVE).join(format!("{name}.json"))
}

/// The path of the socket in a session: `/run/riff/riff.sock`.
pub fn in_session() -> PathBuf {
    Path::new(IN_SESSION).join(SOCKET)
}

/// True when the daemon takes a session of the protocol `theirs`: one
/// version before its own, its own, and one after
/// (01M4ZHSZPRYK42C20ETXM3HJZ2).
///
/// ```
/// use riff::daemon::{PROTOCOL, compatible};
///
/// assert!(compatible(PROTOCOL) && compatible(PROTOCOL - 1) && compatible(PROTOCOL + 1));
/// assert!(!compatible(PROTOCOL - 2) && !compatible(PROTOCOL + 2));
/// ```
pub fn compatible(theirs: u32) -> bool {
    theirs.abs_diff(PROTOCOL) <= 1
}

/// The binary of this process: the daemon binds it into each session.
/// After an update of riff, the path holds the new binary
/// (01M4Z60B800BH5BHX0H9JVDG6A).
pub fn own_binary() -> Result<PathBuf> {
    let exe = std::env::current_exe().context("cannot find the path of riff")?;
    let text = exe.to_string_lossy();
    Ok(match text.strip_suffix(" (deleted)") {
        Some(path) => PathBuf::from(path),
        None => exe,
    })
}

/// How often the daemon looks for a new riff (01M517BTP6BAGTRBYWPX9GPVE0).
/// The end of each session and of each job looks too.
pub const OLD_LOOK: Duration = Duration::from_secs(60);

/// True when a daemon that runs the binary `own` runs an old riff: its
/// binary was `replaced`, or its `unit` names another riff
/// (01M517BTJ9EV4ZGPYRB6HXJJC9).
///
/// ```
/// use std::path::Path;
/// use riff::daemon::stale;
/// use riff::service::Unit;
///
/// let own = Path::new("/home/mike/.cargo/bin/riff");
/// let unit = |exe: &str| Unit { exe: exe.into(), env: vec![], desktop: false };
/// let cargo = unit("/home/mike/.cargo/bin/riff");
/// assert!(!stale(Some(&cargo), own, false));
/// assert!(stale(Some(&cargo), own, true));
/// let check = unit("/home/mike/.cache/riff/check/target/static/release/riff");
/// assert!(stale(Some(&check), own, false));
/// assert!(!stale(None, own, false));
/// ```
pub fn stale(unit: Option<&crate::service::Unit>, own: &Path, replaced: bool) -> bool {
    replaced || unit.is_some_and(|unit| !crate::binary::same_file(&unit.exe, own))
}

/// True when this daemon runs an old riff ([`stale`]) or an old unit
/// that its own step of the unit wrote again
/// ([`crate::update_steps::unit_written`], 01M51QFPQ68JHS08TWXNNWZ0D7),
/// and the unit of `manager` runs it (01M517BTP6BAGTRBYWPX9GPVE0). The
/// daemon of a `RIFF_HOME` or a `RIFF_DATA` is never the daemon of the
/// unit ([`crate::run::machine_data`]). While an update of riff runs
/// ([`update_waits`]), it waits (01M58AW9YR84SKSYBYBJ6V7TNJ).
fn old_here(manager: &impl crate::service::ServiceManager) -> bool {
    if !crate::run::machine_data() || crate::local::dir().is_some_and(|dir| update_waits(&dir)) {
        return false;
    }
    let Ok(own) = own_binary() else {
        return false;
    };
    let unit = manager.installed().ok().flatten();
    let replaced = crate::platform::own_replaced();
    (stale(unit.as_ref(), &own, replaced) || crate::update_steps::unit_written())
        && manager.main_pid().ok().flatten() == Some(std::process::id())
}

/// True while an update of riff holds the update lock in the local
/// files `dir` of riff. Then the daemon does not start again: its new
/// start stops each process of its unit, also the update that it
/// started, before that update tells the lead
/// (01M58AW9YR84SKSYBYBJ6V7TNJ).
///
/// ```standalone_crate
/// use riff::daemon::update_waits;
///
/// let dir = tempfile::tempdir()?;
/// assert!(!update_waits(dir.path()));
/// let lock = riff::local::update(dir.path())?.expect("free");
/// assert!(update_waits(dir.path()));
/// drop(lock);
/// assert!(!update_waits(dir.path()));
/// # Ok::<(), anyhow::Error>(())
/// ```
pub fn update_waits(dir: &Path) -> bool {
    crate::local::updating(dir)
}

/// Posts the note of a new start to the lead of each of `records` that has
/// a terminal, and gives a line for each (01M5SNV7H3739PXW73H14XM4B8).
async fn tell_leads_restart(world: &Arc<dyn World>, records: &[Record]) -> Vec<String> {
    let mut lines = Vec::new();
    for record in records.iter().filter(|r| r.terminal) {
        world
            .note_lead(record, text::LEAD_DAEMON_STARTS_AGAIN)
            .await;
        lines.push(text::daemon_told_lead(&record.live.name));
    }
    lines
}

/// The step of `riff update` for the daemon of this machine, whose
/// folder is `dir`, with the new `riff` on `PATH`: one line for each
/// change.
///
/// When the `ExecStart` of the unit of `manager` is not `riff`, it
/// writes the unit again with `riff` and the same variables
/// (01M517BTDRKDXD3X84P6AEAF7P). When the daemon answers, runs an old
/// riff ([`stale`]) and is idle ([`Status::busy`]), it starts the unit
/// again. When it is not idle, the daemon starts again after its last
/// session ([`Daemon::restart_when_old`], 01M517BTJ9EV4ZGPYRB6HXJJC9).
/// With no unit, it does nothing.
pub async fn after_update(
    manager: &impl crate::service::ServiceManager,
    riff: &Path,
    dir: &Path,
) -> Result<Vec<String>> {
    let Some(old) = manager.installed()? else {
        return Ok(Vec::new());
    };
    let mut lines = Vec::new();
    let unit = crate::service::Unit {
        exe: riff.to_owned(),
        env: old.env.clone(),
        desktop: old.desktop,
    };
    if !crate::binary::same_file(&old.exe, riff) {
        let path = manager.rewrite(&unit)?;
        lines.push(text::daemon_unit_moved(&path, &old.exe, riff));
    }
    let Ok(status) = status(dir).await else {
        return Ok(lines);
    };
    let exe = crate::platform::process(status.pid)
        .and_then(|process| process.exe)
        .unwrap_or(old.exe);
    if !stale(Some(&unit), &exe, crate::binary::runs_replaced(status.pid)) {
        return Ok(lines);
    }
    match status.busy() {
        0 => {
            // The leads hear of it first. A daemon of an older riff
            // knows no such ask: the new start goes on all the same.
            let _ = ask_done(dir, Ask::Restarting, |_| {}).await;
            manager.try_restart()?;
            lines.push(text::DAEMON_STARTS_AGAIN.to_owned());
        }
        busy => lines.push(text::daemon_starts_again_later(busy)),
    }
    Ok(lines)
}

/// Makes the folder `dir` with mode 0700.
fn private_dir(dir: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(dir).with_context(|| format!("cannot make {}", dir.display()))?;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
        .with_context(|| format!("cannot set the mode of {}", dir.display()))
}

/// Runs `with` on a path of the socket `name` in the folder `dir` that
/// fits in the address of a Unix socket ([`crate::platform::Socket`]).
fn short_path<T>(dir: &Path, name: &str, with: impl FnOnce(&Path) -> T) -> Result<T> {
    let socket = crate::platform::Socket::in_folder(dir, name)
        .with_context(|| format!("cannot open {}", dir.display()))?;
    Ok(with(socket.path()))
}

/// Binds the socket `name` in the folder `dir`, with mode 0600. The
/// container of a session sees the folder of its socket, so the mode goes
/// through [`crate::host_file::set_mode`]: a link that takes the place of
/// the socket gives an error, and the mode of the file that it names
/// stays (01M7FE5FYFAR92PM3EJJ211VM2).
fn bind_in(dir: &Path, name: &str) -> Result<UnixListener> {
    let listener = short_path(dir, name, |path| UnixListener::bind(path))?
        .with_context(|| format!("cannot listen on {}", dir.join(name).display()))?;
    crate::host_file::set_mode(dir, Path::new(name), 0o600)?;
    Ok(listener)
}

/// Connects to the socket `name` in the folder `dir`
/// ([`crate::platform::Socket`]).
pub(crate) async fn connect_in(dir: &Path, name: &str) -> std::io::Result<UnixStream> {
    let socket = crate::platform::Socket::in_folder(dir, name)?;
    UnixStream::connect(socket.path()).await
}

/// The first line of each connection: the version of the protocol, and
/// the ask.
#[derive(Serialize, Deserialize)]
pub struct Hello {
    /// [`PROTOCOL`] of the side that asks.
    pub protocol: u32,
    /// What it asks.
    pub ask: Ask,
}

/// What `riff` asks the daemon.
#[derive(Serialize, Deserialize)]
#[serde(tag = "ask", rename_all = "snake_case")]
pub enum Ask {
    /// The state of the daemon and its sessions.
    Status,
    /// `riff ps`: the riff processes of the host and of each session
    /// container ([`Daemon::ps`], #1610).
    Ps,
    /// Have the image on this machine: pull it when it is not here.
    Image {
        /// The image.
        image: String,
    },
    /// Start a session, and send its events.
    Start(Box<Start>),
    /// Send the events of a live session after the number `after`, and
    /// each later one (01M4ZHT05QHQRQ2KGVJFB9F7HD).
    Follow {
        /// The name of its container.
        name: String,
        /// The sequence number of the last event that `riff` has.
        after: u64,
    },
    /// `riff host join`: the host gives workers to a repository. The daemon
    /// serves it, gets the part workers, and runs its current wave
    /// ([`crate::wave`], [`Daemon::join_repo`]).
    Join {
        /// The repository, its main clone, its riff-server and this host.
        wave: Wave,
        /// The choice of the lead of the host (#1793): `Some(true)` for
        /// `riff host join --no-lead`, the host claims no lead of the
        /// project; `Some(false)` for `riff host join`, it claims it again;
        /// `None`, as the rollout of a lead asks, keeps the choice.
        #[serde(default)]
        no_lead: Option<bool>,
    },
    /// `riff host leave`: the host gives no more workers to the repository
    /// `repo`. The daemon starts no new session for it. The sessions that
    /// run go on to their end, or with `now` it ends them and frees their
    /// items ([`Daemon::leave_repo`]).
    Leave {
        /// The repository, as `OWNER/REPO`.
        repo: String,
        /// True ends the sessions of the repository now.
        #[serde(default)]
        now: bool,
    },
    /// `riff lead restart`: the daemon ends the container of the lead of
    /// the repository `repo`, and the host loses the part lead
    /// ([`Daemon::stop_lead`], #1644). A host that joined the project
    /// starts a new lead (#1793).
    StopLead {
        /// The repository, as `OWNER/REPO`.
        repo: String,
    },
    /// Take over the live session in the container `name`
    /// (01M4Z60B83ZH10HYKW7X1C0SSS, 01M51KJ1R9K7A7RW8T8XH8VW43).
    Takeover {
        /// The name of its container.
        name: String,
        /// True to wait for the end of the turn. Else the takeover
        /// interrupts the turn at once.
        #[serde(default)]
        at_end: bool,
    },
    /// `riff daemon sweep`: remove the folder of each session that does
    /// not run, when the forge says that its work is over, or when it had
    /// no change for 30 days (01M53NJ5Y2CMY5MWF9328KW7DE,
    /// 01M7DZ4E02PX5Y0WMHFCJ9KS14, [`Daemon::sweep`]).
    Sweep,
    /// `riff daemon sweep --remove NAME`: remove the folder `name` of one
    /// ended session on purpose, or only its clone, when its work is on a
    /// merged branch, or with `force` (01M5P26VW5GBJDQZGEYW9A77Y0,
    /// 01M8J1JYBYNPJRDS6T7FTX5V6C, [`Daemon::remove_one`]).
    Remove {
        /// The name of the folder, `ITEM-ID8`.
        name: String,
        /// True to remove it with no check of the forge.
        #[serde(default)]
        force: bool,
        /// What goes: the folder, or only its clone with `--clone-only`.
        part: sweep::Part,
    },
    /// `riff daemon end NAME`: free the item of the session in the
    /// container `name` and stop it ([`Daemon::end_session`]).
    End {
        /// The name of its container.
        name: String,
    },
    /// `riff daemon restart`: start again on the new riff when no
    /// session runs ([`Daemon::restart_now`]).
    Restart,
    /// `riff update` is about to start the daemon again on a new riff: tell
    /// each lead on this host first ([`Daemon::tell_leads_restart`],
    /// 01M5SNV7H3739PXW73H14XM4B8). The daemon gives a line for each lead.
    Restarting,
}

/// A session to start. It holds the values of the host and the
/// secrets, so it has no `Debug`: no log shows it.
#[derive(Clone, Serialize, Deserialize)]
pub struct Start {
    /// The riff session ID.
    pub session: String,
    /// The work item, for example `issue-12`.
    pub item: String,
    /// The folder of the session: `events.jsonl` goes there.
    pub folder: PathBuf,
    /// The spec. The daemon adds the bind of the socket and of the
    /// relay.
    pub spec: SessionSpec,
    /// The start text: the first message to `claude`.
    pub start: String,
    /// The value of each [`Env::Host`] of the spec.
    pub values: Vec<(String, String)>,
    /// The secrets that no event shows ([`Scrub`]).
    pub secrets: Vec<String>,
    /// The riff-server of the session: its riff tools act there.
    pub server: String,
    /// The URI of the session.
    pub me: SessionUri,
    /// True for a session with a terminal: the lead. Its start text is
    /// in the command of the spec.
    #[serde(default)]
    pub terminal: bool,
    /// What started the lead (#2099, 01M7BNP4ZYJCCEK7ZHCJ3EX3SJ): the line of
    /// the start in the log names it, and so does the line of the lead in
    /// `riff daemon status`.
    /// `None` for a session that is not the lead.
    #[serde(default)]
    pub cause: Option<LeadCause>,
}

impl Start {
    /// True for a session that needs no GitHub, of `riff run
    /// --no-github`: the daemon asks for no token
    /// (01M6Z87JY83V3KR72E2AG8V8KG). The plan of the clone in the spec is
    /// the one place that says so ([`crate::session_clone::Plan::no_github`]).
    pub fn no_github(&self) -> bool {
        crate::session_clone::Plan::of_spec(&self.spec).is_some_and(|plan| plan.no_github())
    }
}

/// A line of `riff` after [`Ask::Start`], [`Ask::Follow`] or
/// [`Ask::Takeover`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "then", rename_all = "snake_case")]
pub enum Then {
    /// Stop the container.
    Stop,
    /// The terminal of the takeover ended: the session goes on.
    GoOn,
}

/// What a session asks on its own socket: the first line of a
/// connection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "ask", rename_all = "snake_case")]
pub enum SessionAsk {
    /// Who am I?
    Hello {
        /// [`PROTOCOL`] of the session.
        protocol: u32,
    },
    /// The relay of the session ([`crate::session_relay`]).
    Relay {
        /// [`PROTOCOL`] of the relay.
        protocol: u32,
        /// The number of inputs that the relay gave `claude`.
        inputs: u64,
        /// True when the relay closed the stdin of `claude`.
        closed: bool,
        /// True when `claude` ended for a takeover, and the relay waits
        /// for [`Say::GoOn`].
        #[serde(default)]
        held: bool,
    },
    /// The riff tools of the session, over MCP
    /// (01M4ZHSZXAY7F7E17B3CMHG562).
    Mcp {
        /// [`PROTOCOL`] of the relay.
        protocol: u32,
        /// The initialize request of `claude`, after a new start of the
        /// daemon: the daemon skips the handshake.
        client: Option<Value>,
    },
    /// Wait for the next wake of the session: `riff relay watch`.
    Watch {
        /// [`PROTOCOL`] of the relay.
        protocol: u32,
    },
    /// Say each wake of the session until the relay leaves:
    /// `riff relay watch --follow`.
    Follow {
        /// [`PROTOCOL`] of the relay.
        protocol: u32,
    },
    /// Post these refusals of auto mode as the session:
    /// `riff relay denied --send` ([`crate::denied`]).
    Denied {
        /// [`PROTOCOL`] of the relay.
        protocol: u32,
        /// The refusals, oldest first, with no secret.
        denials: Vec<crate::denied::Denial>,
    },
    /// The person of the session gave a prompt: `riff relay prompt`,
    /// the `UserPromptSubmit` hook (01M5GVQQ8NK3RD9CM3VTGXEHZQ).
    Prompt {
        /// [`PROTOCOL`] of the relay.
        protocol: u32,
    },
    /// The turn of `claude` ended: `riff relay idle`, the `Stop` hook
    /// (01M6WBX2FQEHW92Y1A5HM4H8BM).
    Idle {
        /// [`PROTOCOL`] of the relay.
        protocol: u32,
    },
    /// Who runs a command of the release cycle in this session: the
    /// lead, or a work session. The socket of the session tells the
    /// daemon which one asks, so a work session cannot pose as the lead
    /// (01M59269HHZ5C82DR3RG3QHAM3).
    Caller {
        /// [`PROTOCOL`] of the session.
        protocol: u32,
    },
    /// A call on the riff-server of the session. The daemon makes it with
    /// the sign-in of the person on this machine ([`crate::reach`],
    /// 01M5GVPNAKAPA596K9361HSAAV). The answer is [`Say::Served`].
    Server {
        /// [`PROTOCOL`] of the session.
        protocol: u32,
        /// The call.
        call: ServerCall,
    },
    /// The calls of `gh` that a process in the session made: the `gh` of
    /// the container, and the commands of `riff`. The daemon adds them to
    /// the tally of the calls that `riff daemon status` shows (#1582,
    /// [`crate::ghcalls`]). The answer is [`Say::Done`], and a process does
    /// not wait for it.
    GhCalls {
        /// [`PROTOCOL`] of the session.
        protocol: u32,
        /// The calls, with no time: the daemon gives them its own.
        calls: Vec<crate::ghcalls::Record>,
    },
    /// A note of the relay of the session itself, for example the line of
    /// the clone or why it failed: `riff relay` says it before `claude`
    /// starts and after it ends (01M7G824SYKB3BN2MN9A9JKAG0). The daemon
    /// keeps it as a line of the session ([`kept_note`]) when it has the
    /// key of the relay (01M7GE3KYR7JZHDV5S7PKAZX57). The answer is
    /// [`Say::Done`], or [`Say::Failed`] when the daemon keeps no note: a
    /// note with another key, or past [`NOTES`].
    Note {
        /// [`PROTOCOL`] of the relay.
        protocol: u32,
        /// The note, one line.
        line: String,
        /// The key of the relay ([`SessionAsk::NoteKey`]).
        key: NoteKey,
    },
    /// The key of the notes of the relay ([`NoteKey`]): the relay gives
    /// it at its start, before the clone and before `claude`, and waits
    /// for the answer (01M7GJBESDBCHWB7SAT60JETEJ). The daemon takes the
    /// first key of each container as its first ask, and that key again
    /// (01M7GXY2PHRN2RHVC3HW8FMAWT). The answer is [`Say::Done`], or
    /// [`Say::Failed`] with [`text::DAEMON_NOTE_KEY_TAKEN`] for another
    /// key, [`text::DAEMON_NOTE_KEY_SHUT`] after another ask, and
    /// [`text::DAEMON_NOTE_KEY_UNSAVED`] when the seal does not save.
    NoteKey {
        /// [`PROTOCOL`] of the relay.
        protocol: u32,
        /// The key.
        key: NoteKey,
    },
}

/// A call of [`SessionAsk::Server`]: the reads of `riff wave list`,
/// `riff release check`, `riff members`, `riff who`, `riff whoami`,
/// `riff audit` and `riff session why`, the resume of the riff after
/// `riff release check`, the run of an item by the lead, the events of
/// a session for the lead (#1338, 01M5QVX8D3JE51FAYRWXMAYFAY,
/// 01M5QW31TFA1W2GWPGRS2Y65GP, 01M5QVX8FFG2FPWZEW61A985CF,
/// 01M5SMP2FFEHJPZBJVGAWBXNNP), and the log of the daemon for the lead
/// (#2156, 01M7EX1PYJ99BDSVJK7MAPDFD0). Also the calls of `riff post`,
/// `riff read`, `riff verify` and each other command of a session
/// ([`crate::reach::COMMANDS`], #1733).
///
/// ```
/// use riff::daemon::ServerCall;
///
/// let run = ServerCall::Run { item: "issue-12".into() };
/// assert_eq!(serde_json::to_string(&run)?, r#"{"call":"run","item":"issue-12"}"#);
/// let events = ServerCall::Events { name: "riff-issue-12-1a2b3c4d".into(), after: 7, notes: 1 };
/// assert_eq!(
///     serde_json::to_string(&events)?,
///     r#"{"call":"events","name":"riff-issue-12-1a2b3c4d","after":7,"notes":1}"#
/// );
/// assert_eq!(serde_json::to_string(&ServerCall::Members)?, r#"{"call":"members"}"#);
/// assert_eq!(serde_json::to_string(&ServerCall::Ends)?, r#"{"call":"ends"}"#);
/// let log = ServerCall::Log { repo: "o/r".parse().unwrap() };
/// assert_eq!(serde_json::to_string(&log)?, r#"{"call":"log","repo":"o/r"}"#);
/// let query = riff::daemon::log::Query::new(None, None, vec!["issue-12".into()]).unwrap();
/// assert_eq!(
///     serde_json::to_string(&ServerCall::DaemonLog { query })?,
///     r#"{"call":"daemon_log","query":{"since":null,"lines":200,"grep":["issue-12"]}}"#
/// );
/// // A query out of its range on the socket is no call.
/// let bad = r#"{"call":"daemon_log","query":{"since":null,"lines":0,"grep":[]}}"#;
/// assert!(serde_json::from_str::<ServerCall>(bad).is_err());
/// let free = ServerCall::PlanFree { thread: "o/r".parse().unwrap(), item: "issue-12".into() };
/// assert_eq!(
///     serde_json::to_string(&free)?,
///     r#"{"call":"plan_free","thread":"o/r","item":"issue-12"}"#
/// );
/// # Ok::<(), serde_json::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "call", rename_all = "snake_case")]
pub enum ServerCall {
    /// The version of the build of riff-server, or `null` when it names
    /// none.
    Build,
    /// Why riff-server cannot read the keys of the GitHub Apps, from its
    /// facts, or `null` when it reads them (`riff release check`,
    /// 01M6YC3T0TXANJH6YMTJZR1HCR). The daemon reads them as the person.
    KeysFault,
    /// The reply of riff-server to `who`: the sessions of the riff, and
    /// the repositories of the leads of the caller
    /// ([`riff_core::wire::WhoReply`], #1666). `all` adds the gone
    /// sessions.
    Who {
        /// True for the gone sessions too.
        all: bool,
    },
    /// The holds of the thread `thread`, by their item.
    Holds {
        /// The repository thread.
        thread: riff_core::name::ThreadName,
    },
    /// Resume the whole riff. Only the lead may. The answer is the line
    /// for the person.
    ResumeRiff,
    /// The user of the session and the people of the riff, as
    /// [`crate::reach::Roster`], for `riff release cut`.
    Roster,
    /// Tell riff-server the fact `fact` as the session, for `riff release
    /// cut`: riff-server posts the line of riff-bot for it
    /// in the thread `chat` ([`riff_core::wire::BotPost`]). The answer is
    /// `null`.
    Bot {
        /// The fact.
        fact: riff_core::wire::BotFact,
    },
    /// The [`Status`] of this daemon, for `riff daemon status` in a
    /// container (#1239). A session that is not the lead may ask it.
    Status,
    /// The [`crate::ps::Ps`] of this daemon, for `riff ps` in a container
    /// (#1610, 01M6QBXNQC6X7NJVR03M92V0Q8). Only the lead may: the answer
    /// holds command lines of the host.
    Ps,
    /// One [`remote::Page`] of the events of the session `name` of this
    /// daemon, after the event `after` and the line `notes` of the
    /// daemon, as `riff daemon events NAME` follows it in a container
    /// (#1441). Only the lead may. The answer is the text of the page.
    Events {
        /// The name of the container.
        name: String,
        /// The last event that the caller has: 0 for none.
        after: u64,
        /// The number of lines of the daemon that the caller has.
        notes: u64,
    },
    /// The text of the lines of the log of this daemon that `query`
    /// picks, with no secret, as `riff daemon log` reads them on the host
    /// ([`log::read`], #2156). Only the lead may.
    DaemonLog {
        /// What `riff daemon log` asks for.
        query: log::Query,
    },
    /// A request to the daemon of the host `host` through riff-server, as
    /// `riff daemon status --host` makes it on a host
    /// ([`remote::Request`], #1239). Only the lead may. The answer is
    /// the text of the reply.
    Host {
        /// The host.
        host: String,
        /// The body of the request, as [`remote::Request`] writes it.
        request: String,
    },
    /// What `riff whoami` reads: [`crate::reach::WhoamiFacts`] (#1338).
    Whoami,
    /// The person of the session on GitHub, as [`crate::pr::GitHubUser`],
    /// for the line `Co-authored-by:` of `riff pr open`. The daemon reads
    /// it with the `gh` of the person on the host
    /// (01M6WZ2CG9DFB45E3BQCGQQYNY). Each session may.
    Person,
    /// What `riff who` reads: [`crate::reach::WhoFacts`] (#1338). `all`
    /// adds the gone sessions.
    WhoFacts {
        /// True for the gone sessions too.
        all: bool,
    },
    /// Who may join the riff, as `riff members` reads it
    /// ([`riff_core::wire::MembersReply`], #1338).
    Members,
    /// The records of the repository thread `repo` for `riff audit`
    /// ([`riff_core::wire::LogReply`], #1338). Only the lead may, and
    /// riff-server answers only for the admins.
    Log {
        /// The repository thread.
        repo: riff_core::name::ThreadName,
    },
    /// The records of the thread `ends`, oldest first, as `riff session
    /// why` reads them (a list of [`crate::ends::Record`], #1338).
    Ends,
    /// Run the work item `item` as a job of the wave of the repository,
    /// as `riff run` does on the host (#1338). Only the lead may. The
    /// answer is the line for the person: the daemon starts the session
    /// when the host has room.
    Run {
        /// The work item, for example `issue-12`.
        item: String,
    },
    /// Post `body` as the note of a step of a release to each other lead of
    /// the riff ([`crate::hold::tell_leads`], 01M5SNV75DRFHR26BT2M8243VV).
    /// Each session may: a worker cuts a release. The answer is the number
    /// of leads told.
    ReleaseNews {
        /// The note.
        body: String,
    },
    /// Hold the version `tag` as the lead of the session, or end its hold
    /// when `reason` is `None` ([`crate::hold`], 01M5SNV78EBAYY4SZ891DM2MQG).
    /// Only the lead may. The answer is a [`crate::hold::Held`].
    ReleaseHold {
        /// The release tag, `vX.Y.Z`.
        tag: String,
        /// Why the lead asks to wait, or `None` to end its hold.
        reason: Option<String>,
    },
    /// Each message of the thread `release` as a list of
    /// [`crate::hold::Line`], for the holds. Each session may.
    ReleaseLines,
    /// Hold the item `item` of the repository thread `thread` with
    /// `reason`, as `riff plan hold` does on a host (#1619,
    /// 01M6QPQZ0FNEZFQ1F4Q9C7FEEQ). The daemon does not check the
    /// session: riff-server lets only a lead of the thread and an admin
    /// hold, and refuses each other session. The answer is the
    /// line for the person.
    PlanHold {
        /// The repository thread.
        thread: riff_core::name::ThreadName,
        /// The work item, for example `issue-12`.
        item: String,
        /// Why the item is held.
        reason: String,
    },
    /// Free the item `item` of the repository thread `thread`, as `riff
    /// plan free` does on a host (#1619). The rules of
    /// [`ServerCall::PlanHold`] hold. The answer is the line for the
    /// person.
    PlanFree {
        /// The repository thread.
        thread: riff_core::name::ThreadName,
        /// The work item, for example `issue-12`.
        item: String,
    },
    /// Register the watch of an async operation that a command of the release
    /// cycle started, for the repository of the session
    /// ([`crate::watches`], 01M5RGCW5NCKQYA61RM63914TX). Each session may:
    /// the watch only wakes the lead. The answer is [`crate::watches::Registered`].
    Watch {
        /// The operation.
        op: crate::watches::Op,
    },
    /// Post `body` to the thread `thread`, as `riff post` does on a host
    /// (#1733). Only the sessions that `to` selects wake. Each session
    /// may, as with its riff tool `post`. The answer is the line for the
    /// person.
    Post {
        /// The thread.
        thread: riff_core::name::ThreadName,
        /// The sessions to wake.
        to: Vec<riff_core::selector::Selector>,
        /// The message.
        body: String,
        /// The kind of the post.
        kind: riff_core::wire::Kind,
    },
    /// Set the status of the session, as `riff status` does (#1733). Each
    /// session may. The answer is the line for the person.
    SetStatus {
        /// The step, in the words of the session.
        step: String,
    },
    /// Say that the session cannot go on, as `riff blocked` does (#1733).
    /// Each session may. The answer is the line for the person.
    Blocked {
        /// Why the session cannot go on.
        reason: String,
    },
    /// Start, end or fail a long step of the session, as `riff step`
    /// does (#1733). Each session may. The answer is the line for the
    /// person.
    Step {
        /// The change of the step.
        change: riff_core::wire::StepChange,
    },
    /// Send `body` to the session `session`, as `riff tell` does
    /// (#1733). Each session may. The answer is the line for the person.
    Tell {
        /// The session: its ID, the start of it, its URI, or `lead`.
        session: String,
        /// The message.
        body: String,
    },
    /// The unread messages of the session, as `riff read` does (#1733):
    /// the session joins the thread of its repository first. Each
    /// session may. The answer is the text of the messages.
    Read {
        /// Only this thread, as `riff read --thread` names it.
        thread: Option<String>,
        /// The full history, not only the unread messages.
        all: bool,
    },
    /// The fact of the pull request `number` of the issue `issue`, as
    /// `riff pr open`, `riff pr wait` and `riff verify` tell it
    /// (01M74A8D1GV6TCPXV2XEPVA53A, 01M41FZP2C4Z4J6WKRXZ5B31EH). Only the
    /// lead may. The answer is `null`.
    Fact {
        /// The issue of the item.
        issue: u64,
        /// The pull request.
        number: u64,
        /// The state of the pull request.
        state: riff_core::wire::PullState,
    },
    /// Pause or resume the repository of the session, the repository
    /// `repo`, or with `riff` the whole riff, as `riff pause` and `riff
    /// resume` do (01M74A8D1GV6TCPXV2XEPVA53A). Only the lead may, as
    /// with its riff tools `pause` and `resume`. The answer is the line
    /// for the person.
    Pause {
        /// The whole riff.
        riff: bool,
        /// Another repository.
        repo: Option<riff_core::name::ThreadName>,
        /// Paused or running.
        state: riff_core::wire::RiffState,
    },
    /// The time and the body of each post of the thread `denials`, oldest
    /// first, as `riff denials` reads them ([`crate::denied`],
    /// 01M74A8D1GV6TCPXV2XEPVA53A). Only the lead may.
    Denials,
    /// Each project of the riff, as `riff project list` reads it
    /// ([`riff_core::wire::ProjectsReply`], 01M76SHB4SAWFW3S5Y7X9KC6E4).
    /// Each session may.
    Projects,
}

/// Makes the call `call` of the session of `record` on its riff-server,
/// and gives the answer as JSON (01M5GVPNAKAPA596K9361HSAAV). A session
/// that is not the lead cannot resume the riff.
async fn server_call(record: &Record, call: &ServerCall) -> Result<Value> {
    use riff_client::api::{Api, PauseScope};
    let api = Api::new(&record.server);
    let signed = || api.clone().signed_in(Some(&record.live.session));
    Ok(match call {
        ServerCall::Build => {
            let probe = api.probe(crate::lifecycle::PROBE_WAIT).await?;
            serde_json::to_value(probe.build.map(|b| b.version.to_string()))?
        }
        ServerCall::KeysFault => {
            let facts = api.clone().signed_in(None)?.facts().await?;
            serde_json::to_value(facts.keys_fault)?
        }
        ServerCall::Who { all } => serde_json::to_value(signed()?.roster(&record.me, *all).await?)?,
        ServerCall::Holds { thread } => {
            serde_json::to_value(signed()?.plan_show(&record.me, thread).await?.holds)?
        }
        ServerCall::ResumeRiff => {
            if !record.terminal {
                bail!(text::DAEMON_RESUME_ONLY_LEAD);
            }
            let state = riff_core::wire::RiffState::Running;
            let (reply, posted) = signed()?
                .set_pause(&record.me, &PauseScope::Riff, state)
                .await?;
            Value::String(text::riff_set(None, state, &reply, &posted, true))
        }
        ServerCall::Roster => {
            let reply = signed()?.roster(&record.me, false).await?;
            serde_json::to_value(crate::reach::Roster {
                user: record.me.who().user().to_owned(),
                people: reply.people,
            })?
        }
        ServerCall::Bot { fact } => {
            signed()?.bot(&record.me, fact.clone()).await?;
            Value::Null
        }
        ServerCall::Host { host, request } => {
            if !record.terminal {
                bail!(text::DAEMON_HOST_ONLY_LEAD);
            }
            let request: remote::Request = request
                .parse()
                .map_err(|()| anyhow::anyhow!("the request {request:?} is unknown"))?;
            let wait = remote::REPLY_WAIT;
            let reply = remote::ask(&signed()?, &record.me, host, &request, wait).await?;
            Value::String(reply)
        }
        ServerCall::Whoami => {
            let mut facts = crate::reach::WhoamiFacts::read(&signed()?, &record.me).await;
            // How the session acts on GitHub (01M6WPMWYSW98MQYQCCJ54ZX04).
            facts.github = record.github.clone();
            serde_json::to_value(facts)?
        }
        ServerCall::WhoFacts { all } => {
            let facts = crate::reach::WhoFacts::read(&signed()?, &record.me, *all).await?;
            serde_json::to_value(facts)?
        }
        ServerCall::Members => serde_json::to_value(signed()?.members().await?)?,
        ServerCall::Log { repo } => {
            if !record.terminal {
                bail!(text::DAEMON_AUDIT_ONLY_LEAD);
            }
            serde_json::to_value(signed()?.log(repo).await?)?
        }
        ServerCall::Ends => {
            let records = crate::ends::read(&signed()?, &record.me).await?;
            serde_json::to_value(records)?
        }
        ServerCall::ReleaseNews { body } => {
            let woken = crate::hold::tell_leads(&signed()?, &record.me, true, body).await?;
            serde_json::to_value(woken.len())?
        }
        ServerCall::ReleaseHold { tag, reason } => {
            if !record.terminal {
                bail!(text::DAEMON_HOLD_ONLY_LEAD);
            }
            let api = signed()?;
            let held = match reason {
                Some(reason) => crate::hold::hold(&api, &record.me, tag, reason).await?,
                None => crate::hold::end(&api, &record.me, tag).await?,
            };
            serde_json::to_value(held)?
        }
        ServerCall::ReleaseLines => {
            let lines = crate::hold::read_as_person(&record.server, record.me.place()).await?;
            serde_json::to_value(lines)?
        }
        ServerCall::PlanHold {
            thread,
            item,
            reason,
        } => {
            let reply = signed()?.hold(&record.me, thread, item, reason).await?;
            Value::String(text::held(&reply, thread, item))
        }
        ServerCall::PlanFree { thread, item } => {
            let reply = signed()?.free(&record.me, thread, item).await?;
            Value::String(text::freed(reply, thread, item))
        }
        ServerCall::Post {
            thread,
            to,
            body,
            kind,
        } => {
            let posted = signed()?
                .post(&record.me, Some(thread), to, body, *kind)
                .await?;
            Value::String(text::posted(&posted))
        }
        ServerCall::SetStatus { step } => {
            let status = riff_core::wire::Status { step: step.clone() };
            signed()?.status(&record.me, &status).await?;
            Value::String(text::status_set(&status))
        }
        ServerCall::Blocked { reason } => {
            let told = signed()?.blocked(&record.me, reason).await?;
            Value::String(text::blocked_set(reason, told))
        }
        ServerCall::Step { change } => {
            let told = signed()?.step(&record.me, change.clone()).await?;
            Value::String(text::step_set(change, told))
        }
        ServerCall::Tell { session, body } => {
            let posted = signed()?.tell(&record.me, session, body).await?;
            Value::String(text::posted(&posted))
        }
        ServerCall::Read { thread, all } => {
            let (api, repo) = (signed()?, record.me.default_thread());
            let text = crate::reach::read(&api, &record.me, repo.as_ref(), thread.as_deref(), *all);
            Value::String(text.await?)
        }
        ServerCall::Fact {
            issue,
            number,
            state,
        } => {
            if !record.terminal {
                bail!(text::DAEMON_FACT_ONLY_LEAD);
            }
            crate::look::tell_fact(&signed()?, &record.me, *issue, *number, *state).await;
            Value::Null
        }
        ServerCall::Pause { riff, repo, state } => {
            if !record.terminal {
                bail!(text::DAEMON_PAUSE_ONLY_LEAD);
            }
            let scope = PauseScope::of(*riff, repo.clone());
            let place = record.me.place();
            Value::String(crate::reach::pause(&signed()?, &record.me, place, scope, *state).await?)
        }
        ServerCall::Denials => {
            if !record.terminal {
                bail!(text::DAEMON_DENIALS_ONLY_LEAD);
            }
            serde_json::to_value(crate::denied::bodies(&signed()?, &record.me).await?)?
        }
        ServerCall::Projects => serde_json::to_value(signed()?.projects(&record.me).await?)?,
        ServerCall::Person => bail!("the daemon reads the person itself"),
        ServerCall::Run { .. } => bail!("the daemon runs the item itself"),
        ServerCall::Watch { .. } => bail!("the daemon watches itself"),
        ServerCall::Status => bail!("the daemon answers the status itself"),
        ServerCall::Ps => bail!("the daemon answers the processes itself"),
        ServerCall::Events { .. } => bail!("the daemon answers the events itself"),
        ServerCall::DaemonLog { .. } => bail!("the daemon answers its log itself"),
    })
}

/// The state of the daemon.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Status {
    /// The process ID of the daemon.
    pub pid: u32,
    /// The build of the daemon.
    pub build: String,
    /// The start of the daemon, in milliseconds since the epoch.
    pub since_ms: i64,
    /// The folder of the daemon.
    pub dir: PathBuf,
    /// Its sessions, by name.
    pub sessions: Vec<Live>,
    /// The limit of the host ([`crate::room`]).
    #[serde(default)]
    pub limit: Option<Limit>,
    /// The starts that wait for room, in order.
    #[serde(default)]
    pub waiting: Vec<String>,
    /// The waves that the daemon runs, by repository.
    #[serde(default)]
    pub waves: Vec<WaveShown>,
    /// The parts of this host in each repository: workers, lead or both
    /// ([`parts`], #1643). An old daemon gives none.
    #[serde(default)]
    pub parts: Vec<riff_client::daemons::RepoParts>,
    /// The repositories where this host takes no new claim and still runs
    /// sessions ([`parts::leaving`], 01M6WJYQJ58MHQF1XPXXZW2ET6). An old
    /// daemon gives none.
    #[serde(default)]
    pub leaving: Vec<riff_client::daemons::Leaving>,
    /// The jobs of the waves that run: from the pick of the item to the
    /// end of the steps after its session.
    #[serde(default)]
    pub jobs: usize,
    /// The real-session test that the daemon runs
    /// ([`release_test::running`], 01M5QVBTXE8YRY44A1C1VP71QS). An old
    /// daemon gives none.
    #[serde(default)]
    pub test: Option<riff_client::daemons::Test>,
    /// The MCP servers of each new session ([`crate::session_mcp`]).
    /// An old daemon gives none.
    #[serde(default)]
    pub mcp: Vec<String>,
    /// The token of `claude setup-token` for the sessions
    /// (01M58B7HA8CRCW0MJ17QP3R5QG). An old daemon gives
    /// [`Token::Unknown`](riff_client::daemons::Token::Unknown).
    #[serde(default)]
    pub claude_token: riff_client::daemons::Token,
    /// The watches of the async operations that the daemon follows, but
    /// the watch of a wave ([`crate::watches`]). An old daemon gives none.
    #[serde(default)]
    pub watches: Vec<WatchShown>,
    /// The current wave of each repository whose watch of the wave saw it
    /// with no open item and no release issue: its release waits for its
    /// cut ([`crate::watches::Seen::complete`], 01M75N6YNHQQHGS0VGKTKSNJTR).
    /// An old daemon gives none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub complete: Vec<riff_client::daemons::Complete>,
    /// The release of the current wave of each repository at its step, from
    /// the last read of the watch of the wave
    /// ([`crate::watches::Seen::release`], 01M75R6FPVZA3JA5C48PQ26A85). An
    /// old daemon gives none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub releases: Vec<riff_client::daemons::Release>,
    /// The leads that lost their network at the restart of the daemon,
    /// while they run (01M5SMQBTA3HQXPKKK01ZGFB4H). An old daemon gives
    /// none.
    #[serde(default)]
    pub lost: Vec<LostShown>,
    /// The calls of `gh` in the last hour, and the GraphQL points that are
    /// left (#1549). An old daemon gives none.
    #[serde(default)]
    pub github: crate::ghcalls::Shown,
    /// The repositories where no worker and no verify starts: the last one
    /// got no token of a GitHub App. Each has the reason, the fix and the
    /// prompt for `claude` on the host (01M6Z87A04EXTT1FFJSJ1EM6TB,
    /// 01M6Z87JTXW0Y99X08VHA2SSSR). An old daemon gives none.
    #[serde(default)]
    pub no_starts: Vec<NoTokenShown>,
    /// The repositories whose lead has no token on GitHub at all, and why,
    /// with the fix and the prompt for `claude` on the host
    /// (01M6YC3T0TXANJH6YMTJZR1HCR, 01M6Z87JTXW0Y99X08VHA2SSSR). An old
    /// daemon gives none.
    #[serde(default)]
    pub no_tokens: Vec<NoTokenShown>,
    /// How the daemon writes on GitHub in each repository: as the bot of
    /// the lead App, or with the token of the person and why
    /// (01M6XZJFE2ZTR5RE3AWM30R704). An old daemon gives none.
    #[serde(default)]
    pub writes: Vec<WritesShown>,
    /// The repositories that the daemon serves whose session on
    /// riff-server does not run: the failed starts, their time and the
    /// last cause ([`remote::Starts`], #2075). An old daemon gives none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unserved: Vec<remote::Unserved>,
    /// The sends of the facts of this host for each repository that the
    /// daemon serves: the last one that went out, and the failures after
    /// it with the last cause ([`facts::Sends`], #1858). An old daemon
    /// gives none.
    #[serde(default)]
    pub sends: Vec<facts::Sent>,
    /// The events of the GitHub App of each repository with a wake: the
    /// last wake, and the dropped events of the last day
    /// ([`crate::hooks::Shown`], #1656). An old daemon gives none.
    #[serde(default)]
    pub events: Vec<crate::hooks::Shown>,
    /// The folders of the podman volumes that the daemon cannot read: no
    /// session with a volume starts (`Daemon::guard_volumes`,
    /// 01M7EW2106JGGTSZKMRG4N9SH0). An old daemon gives none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub volumes: Option<VolumesUnread>,
    /// The free disk of the host ([`crate::room::Room::space`],
    /// 01M7G430CFEK4B0FDG1552G8VE). `None` when riff cannot measure it. An
    /// old daemon gives none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub disk: Option<crate::room::Space>,
}

/// The folders of the volumes of the runtime that the daemon could not
/// read ([`Status::volumes`], 01M7EW2106JGGTSZKMRG4N9SH0).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VolumesUnread {
    /// The first look of the row that failed, in milliseconds since the
    /// epoch.
    pub since_ms: i64,
    /// The cause of the last look that failed
    /// ([`crate::runtime::VolumeFolders::fault`]).
    pub cause: crate::text::OneLine,
}

/// A repository whose sessions get no token of a GitHub App
/// ([`Status::no_starts`], [`Status::no_tokens`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoTokenShown {
    /// The repository, `OWNER/NAME`.
    pub repo: String,
    /// Why, for example `riff-acme is not installed on acme/app: riff
    /// github install acme`, and the prompt for `claude` on the host.
    pub why: String,
}

/// The last worker or verify of a repository that got no token of a
/// GitHub App (01M6Z87A04EXTT1FFJSJ1EM6TB): the daemon keeps it until one
/// gets a token.
struct NoStart {
    /// Why, with the fix and the prompt for `claude` on the host.
    why: String,
    /// When.
    at: std::time::Instant,
    /// True when the lead heard of this why.
    told: bool,
}

/// How the daemon writes on GitHub in one repository
/// ([`Status::writes`], [`gh_token::Writes`]). It holds no token.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WritesShown {
    /// The repository, `OWNER/NAME`.
    pub repo: String,
    /// The bot of the lead App, or the token of the person and why.
    pub acts: gh_token::ActsAs,
}

impl Status {
    /// The work of the daemon: its sessions but the lead, the starts of
    /// `riff run` that wait for room, the jobs of its waves, and the
    /// real-session test that runs (one, 01M5QVBTXE8YRY44A1C1VP71QS). The
    /// lead does not count: a new daemon takes it up with its container,
    /// its terminal and its socket ([`Daemon::recover`]). The daemon starts
    /// again on a new riff only at 0 (01M517BTJ9EV4ZGPYRB6HXJJC9).
    ///
    /// A start of a wave that waits for room does not count: the wave is
    /// in `waves.json`, and the new daemon waits for room for it again.
    /// With the limit 0 it waits always (01M5MS1Q78AFEY3ZVXNAQXM1FJ). A
    /// start of a wave has the name [`text::wave_slot`] of a wave in
    /// [`Status::waves`]. An old daemon gives these names too, so
    /// `riff update` decides the same for it.
    ///
    /// ```
    /// let status: riff::daemon::Status = serde_json::from_value(serde_json::json!({
    ///     "pid": 7, "build": "1.4.0", "since_ms": 0, "dir": "/d", "sessions": [],
    /// }))?;
    /// assert_eq!(status.busy(), 0);
    /// let run = riff::daemon::Status { waiting: vec!["riff-issue-12".into()], ..status.clone() };
    /// assert_eq!(run.busy(), 1);
    /// let wave = riff::daemon::Status {
    ///     waiting: vec![riff::text::wave_slot("o/r")],
    ///     waves: vec![riff::daemon::WaveShown { repo: "o/r".into(), word: "waits".into(), waits: Default::default(), stops: Default::default(), unfollowed: vec![] }],
    ///     ..status.clone()
    /// };
    /// assert_eq!(wave.busy(), 0);
    /// assert_eq!(riff::daemon::Status { jobs: 2, ..status.clone() }.busy(), 2);
    /// // A real-session test that runs counts as one.
    /// let test = riff_client::daemons::Test {
    ///     tag: "v4.1.1".into(),
    ///     commit: "90e36bfd".into(),
    ///     secs: 0,
    /// };
    /// assert_eq!(riff::daemon::Status { test: Some(test), ..status }.busy(), 1);
    /// # Ok::<(), serde_json::Error>(())
    /// ```
    pub fn busy(&self) -> usize {
        let of_a_wave = |name: &String| {
            self.waves
                .iter()
                .any(|wave| text::wave_slot(&wave.repo) == *name)
        };
        let runs = self.waiting.iter().filter(|name| !of_a_wave(name)).count();
        let works = self.sessions.iter().filter(|live| !live.lead).count();
        works + runs + self.jobs + usize::from(self.test.is_some())
    }
}

/// A watch of the daemon, as `riff daemon status` shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchShown {
    /// The repository, as `OWNER/REPO`.
    pub repo: String,
    /// What the watch waits for, in words ([`crate::watches::Op::what`]).
    pub what: String,
    /// The start of the watch, in milliseconds since the epoch.
    pub since_ms: i64,
    /// The release that the watch follows, at its step
    /// ([`crate::watches::Watch::release`], 01M6XTS7RGXB30MFM6DZ7PVZ75). An
    /// old daemon gives none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release: Option<riff_client::daemons::Release>,
}

/// A lead with no network, as `riff daemon status` shows it
/// ([`crate::text::lead_lost_network`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LostShown {
    /// The repository of the lead, as `OWNER/REPO`.
    pub repo: String,
    /// The container of the lead.
    pub name: String,
}

/// A wave that the daemon runs, as `riff daemon status` shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaveShown {
    /// The repository, as `OWNER/REPO`.
    pub repo: String,
    /// What the wave did last, in a few words.
    pub word: String,
    /// The verifies and the rebases that wait for another pull request
    /// whose head conflicts with theirs, by issue, with the number of that
    /// pull request ([`crate::wave::order`], #1710, #1801, #1895). The keys are text
    /// on the wire: [`Say`] reads them through a tagged enum
    /// ([`riff_core::number_keys`], #1855).
    #[serde(
        default,
        skip_serializing_if = "BTreeMap::is_empty",
        with = "riff_core::number_keys"
    )]
    pub waits: BTreeMap<u64, u64>,
    /// The pull requests with a conflict whose rebase the wave does not
    /// start, by issue, with the cause ([`crate::wave::no_rebases`],
    /// #2128). The keys are text on the wire, as for `waits`.
    #[serde(
        default,
        skip_serializing_if = "BTreeMap::is_empty",
        with = "riff_core::number_keys"
    )]
    pub stops: BTreeMap<u64, riff_client::waves::NoRebase>,
    /// The followers of the wave on riff-server that do not run: their
    /// failed starts, their time and the last cause
    /// ([`crate::followers::Followers`], 01M7B2RWBQWA6X8BNZEB025SWX). An
    /// old daemon gives none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unfollowed: Vec<crate::followers::Unfollowed>,
}

/// How a session ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ended {
    /// The exit code of `claude`, or none after a signal.
    pub code: Option<i32>,
    /// True when a turn of `claude` ended with an error, a stop ended the
    /// session, or the container ended with no exit of the relay.
    pub failed: bool,
}

/// What the daemon says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "say", rename_all = "snake_case")]
pub enum Say {
    /// A line for the person.
    Line {
        /// The text.
        text: String,
    },
    /// The session started.
    Started {
        /// The name of its container.
        name: String,
        /// The folder of its socket on the host.
        socket: PathBuf,
    },
    /// One event of `claude`, with no secret.
    Event {
        /// Its sequence number: its line in `events.jsonl`.
        seq: u64,
        /// The line.
        line: String,
    },
    /// One line of the output of the container, with no secret: the
    /// notes of the relay and the stderr of `claude`.
    Stderr {
        /// The line.
        line: String,
    },
    /// The session ended.
    Ended(Ended),
    /// The state of the daemon.
    Status(Box<Status>),
    /// The answer to [`Ask::Ps`].
    Ps(Box<crate::ps::Ps>),
    /// On the socket of a session: who that session is.
    Session {
        /// The riff session ID.
        session: String,
        /// The work item.
        item: String,
        /// The name of the container.
        name: String,
    },
    /// To the relay: the daemon has this many events.
    Resume {
        /// The number of events in `events.jsonl`.
        events: u64,
    },
    /// To the relay: one line for the stdin of `claude`.
    Input {
        /// The line.
        line: String,
    },
    /// To the relay: close the stdin of `claude`.
    Close,
    /// To the relay: the daemon has each line up to this number.
    Ack {
        /// The sequence number.
        seq: u64,
    },
    /// To the relay: a takeover. Close the stdin of `claude`, and keep
    /// the container at its end.
    Hold {
        /// True to send `claude` an interrupt before the close: it ends
        /// its turn at once (01M51KJ1V0STB4QCN4N5SBYGSP,
        /// 01M5RG6C25DB49ZKM03Y93QB1F). Else the relay waits for the end
        /// of the turn.
        interrupt: bool,
    },
    /// To the relay: the takeover ended. Start `claude` again.
    GoOn,
    /// To `riff takeover`: `claude` ended its turn. Run the terminal of
    /// the person now.
    Held {
        /// The riff session ID: `claude --resume` takes it.
        session: String,
        /// The model of the session: `claude --model` takes it
        /// (01M6VD1NSHTJQGR31VZ4689S8J). None for a session with no
        /// `--model`, and from an older daemon.
        #[serde(default)]
        model: Option<String>,
    },
    /// The ask is done.
    Done,
    /// To `riff relay denied --send`: the daemon posted this many
    /// refusals, the first ones.
    Posted {
        /// The number of refusals.
        count: usize,
    },
    /// To `riff release`: the session on this socket, as the daemon
    /// knows it.
    Caller {
        /// True for the lead: the session with a terminal.
        lead: bool,
        /// The role of the user of the session in the riff. `None` in a
        /// riff with no sign-in.
        role: Option<riff_core::wire::PersonRole>,
        /// True when the daemon could not ask riff-server for the role.
        role_unknown: bool,
    },
    /// The answer of riff-server to a [`SessionAsk::Server`], as JSON.
    Served {
        /// The answer.
        reply: Value,
    },
    /// The ask failed.
    Failed {
        /// Why.
        error: String,
    },
}

/// The lines that the daemon says on one connection. A send never
/// waits: a task writes the lines. When `riff` left, the lines go
/// nowhere, and the session goes on.
#[derive(Clone)]
pub struct Out(mpsc::UnboundedSender<Say>);

impl Out {
    /// Says `say`.
    pub fn say(&self, say: Say) {
        let _ = self.0.send(say);
    }

    /// An `Out` that keeps each line, for a test.
    pub fn keep() -> (Out, mpsc::UnboundedReceiver<Say>) {
        let (send, read) = mpsc::unbounded_channel();
        (Out(send), read)
    }

    /// True while its connection is open.
    fn open(&self) -> bool {
        !self.0.is_closed()
    }

    /// True when `other` says on the same connection.
    fn same(&self, other: &Out) -> bool {
        self.0.same_channel(&other.0)
    }
}

/// The [`Out`] of the write half `write`, and its task. The task ends
/// when each [`Out`] is gone and each line is written.
fn writer(mut write: OwnedWriteHalf) -> (Out, JoinHandle<()>) {
    let (out, mut read) = Out::keep();
    let task = tokio::spawn(async move {
        while let Some(say) = read.recv().await {
            let Ok(mut line) = serde_json::to_string(&say) else {
                continue;
            };
            line.push('\n');
            if write.write_all(line.as_bytes()).await.is_err() {
                return;
            }
        }
        let _ = write.shutdown().await;
    });
    (out, task)
}

/// The time now in milliseconds since the epoch.
pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

/// `path` with each link resolved: the real path of the nearest folder of
/// it that exists, then the rest of `path`. On macOS, `/var` is a link to
/// `/private/var`, so a path in `/var` that does not exist yet still
/// names a place in the real folder.
fn resolved(path: &Path) -> PathBuf {
    let mut rest = Vec::new();
    let mut at = path;
    loop {
        if let Ok(real) = std::fs::canonicalize(at) {
            return rest.iter().rev().fold(real, |real, part| real.join(part));
        }
        match (at.parent(), at.file_name()) {
            (Some(parent), Some(name)) => {
                rest.push(name.to_owned());
                at = parent;
            }
            _ => return path.to_owned(),
        }
    }
}

/// What the daemon keeps on disk of a live session, in `live/NAME.json`
/// of its folder. It holds no secret (01M4ZHT01HH88KPA8628M7VBEY).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    /// The session.
    pub live: Live,
    /// The folder of the session: `events.jsonl` is there.
    pub folder: PathBuf,
    /// The riff-server of the session: its riff tools act there.
    pub server: String,
    /// The URI of the session.
    pub me: SessionUri,
    /// Each input for `claude`, in order: one stream-json line each.
    pub inputs: Vec<String>,
    /// True when the input of `claude` closes after the last input.
    pub closed: bool,
    /// True when a turn ended with an error.
    pub failed: bool,
    /// The job of a session that the daemon started for a wave: the
    /// daemon does its steps after the end, also after a restart
    /// ([`crate::wave`]). `None` for a session of `riff run`.
    #[serde(default)]
    pub job: Option<Job>,
    /// True for a session with a terminal: the lead.
    #[serde(default)]
    pub terminal: bool,
    /// True from the ask of a takeover until the daemon gives the
    /// session back.
    #[serde(default)]
    pub takeover: bool,
    /// True from the ask of a takeover that interrupts the turn until
    /// the session goes on: the result of that turn is no fail
    /// (01M51KJ1R9K7A7RW8T8XH8VW43).
    #[serde(default)]
    pub interrupt: bool,
    /// The model of `claude --model` of the session, for the terminal of
    /// a takeover (01M6VD1NSHTJQGR31VZ4689S8J). None for a session with
    /// no `--model`.
    #[serde(default)]
    pub model: Option<String>,
    /// How the session acts on GitHub: the bot, the role, the rights and
    /// the end of its token, or the token of the person and why
    /// ([`gh_token`], 01M6WPMNXN1BSBEH74TG5DDRTF). It holds no token.
    /// `None` before the start, and for a session of an older daemon.
    #[serde(default)]
    pub github: Option<gh_token::ActsAs>,
    /// The seal of the key of the notes of the relay of this container
    /// ([`NoteKey`], 01M7GE3KYR7JZHDV5S7PKAZX57): `None` until the relay
    /// gives its key. The relay gives it before the clone and before
    /// `claude`, and waits for the answer (01M7GJBESDBCHWB7SAT60JETEJ). A
    /// daemon that takes up a record with `None` takes no key for it
    /// (01M7GXY2PHRN2RHVC3HW8FMAWT).
    pub notes_key: Option<NoteSeal>,
}

/// What a link of a session tells the task that waits for its end.
enum Note {
    /// The relay sent the exit of `claude`, and the daemon took it.
    Exit(Option<i32>),
    /// The connection of the relay ended.
    Gone,
}

/// A session that the daemon owns, in memory.
struct Owned {
    /// The name of its container.
    name: String,
    /// The folder of the daemon.
    dir: PathBuf,
    /// The folder of its socket.
    socket: PathBuf,
    /// Its [`Record`] on disk.
    record_path: PathBuf,
    /// The secrets that no event shows. A daemon that takes up a session
    /// after a restart knows none: the relay took them out.
    scrub: Scrub,
    state: Mutex<SessionState>,
    /// The links tell the task of the end.
    notes: mpsc::UnboundedSender<Note>,
    /// A `riff` asked to stop the container.
    stop: Notify,
    /// Look at the container now: the daemon stopped the container of a lead
    /// that it took up ([`Daemon::lead_again`]), and does not wait for
    /// [`LOOK_EVERY`].
    look: Notify,
    /// True while the daemon stops the container of a lead to start it again
    /// on a new riff: the end of the lead does not end its session on
    /// riff-server ([`Daemon::leads_again`]).
    renewing: std::sync::atomic::AtomicBool,
    /// The quiet limit of the session moved: the input of `claude`
    /// closed, or the number of its background tasks changed.
    closing: Notify,
    /// The task of the socket of the session.
    door: Mutex<Option<JoinHandle<()>>>,
    /// The task that renews the token of the session on GitHub
    /// ([`Daemon::renew_github`]).
    renewal: Mutex<Option<JoinHandle<()>>>,
    /// The install of the token of the session has new rights: the
    /// renewal asks for a new token now ([`Daemon::renew_install`]).
    renew_now: Notify,
}

/// The state of an [`Owned`] session.
struct SessionState {
    record: Record,
    /// The number of events in `events.jsonl`.
    seq: u64,
    /// The time of the last event, or of the start of the ownership.
    last: tokio::time::Instant,
    /// The number of background tasks that `claude` runs, from its last
    /// `background_tasks_changed` event.
    tasks: usize,
    log: std::fs::File,
    /// The connections of `riff` that follow the session.
    followers: Vec<Out>,
    /// The connection of the relay.
    relay: Option<Out>,
    /// The protocol of the last relay that connected, or 0.
    relay_protocol: u32,
    /// True when `claude` ended for a takeover, and the relay waits.
    held: bool,
    /// The connection of `riff takeover`.
    taker: Option<Out>,
    /// The last step of the session ([`Live::last`]).
    last_step: String,
    /// True after the end of the ownership: its record is gone.
    ended: bool,
    /// How the session ended, from the take of its followers: a later
    /// follower gets it at once.
    end: Option<Ended>,
    /// The input of each wake during a takeover: `claude` gets them
    /// after the go on.
    waiting: Vec<String>,
    /// Each line of the daemon about the session ([`Say::Line`]), with
    /// the number of events before it: a new follower gets each one in
    /// its place (01M57GCZXZZRPGGWC5HZS49DGM).
    lines: Vec<(u64, String)>,
    /// The number of notes of the relay in `lines`: at most [`NOTES`]
    /// ([`Owned::note`]).
    notes: usize,
    /// True while the daemon takes the first key of the notes of the
    /// relay ([`Owned::take_key`], 01M7GXY2PHRN2RHVC3HW8FMAWT): this
    /// daemon started the container, and no ask of the container came
    /// yet. The key of the relay, any other ask, and a seal that does not
    /// save make it false. A daemon that takes up a session whose record
    /// has no seal starts with false: the relay of an older riff gives no
    /// key.
    key_open: bool,
    /// The token of the session on GitHub, for its revoke at the end
    /// ([`gh_token`]). `None` for the token of the person.
    gh_token: Option<Zeroizing<String>>,
}

impl SessionState {
    /// What the session does now.
    fn phase(&self) -> Phase {
        let record = &self.record;
        if record.terminal {
            Phase::Terminal
        } else if record.takeover && self.held {
            Phase::Taken
        } else if record.takeover {
            Phase::Holds
        } else if record.closed {
            Phase::Ends
        } else {
            Phase::Works
        }
    }

    /// Gives the session back after a takeover, when `claude` ended for
    /// it: the relay starts `claude` again, with one new input.
    fn go_on(&mut self) {
        if !self.held || self.record.takeover {
            return;
        }
        self.held = false;
        let line = user_line(text::TAKEOVER_GO_ON);
        self.record.inputs.push(line.clone());
        self.record.closed = false;
        self.record.interrupt = false;
        if let Some(relay) = &self.relay {
            relay.say(Say::GoOn);
            relay.say(Say::Input { line });
        }
        self.give_waiting();
    }

    /// Gives `claude` the input `line`: the relay writes it on its stdin.
    fn give(&mut self, line: String) {
        self.record.inputs.push(line.clone());
        if let Some(relay) = &self.relay {
            relay.say(Say::Input { line });
        }
    }

    /// Gives `claude` the input of each wake of the takeover.
    fn give_waiting(&mut self) {
        for line in std::mem::take(&mut self.waiting) {
            self.give(line);
        }
    }

    /// Gives `claude` the wake `wake` as one input, while its input is
    /// open. During a takeover, the input waits for the go on. False
    /// when the input closed: the session ended its work
    /// (01M5792DP1KZR2XGSCMRWDHCGZ).
    fn wake(&mut self, wake: &Wake) -> bool {
        let line = user_line(&text::wake_line(wake));
        if self.record.takeover || self.held {
            self.waiting.push(line);
        } else if self.record.closed {
            return false;
        } else {
            self.give(line);
        }
        true
    }

    /// The session as `riff daemon status` shows it.
    fn live(&self) -> Live {
        Live {
            phase: self.phase(),
            last: self.last_step.clone(),
            ..self.record.live.clone()
        }
    }

    /// What `riff takeover` gets when `claude` ended for it: the session
    /// ID and the model (01M6VD1NSHTJQGR31VZ4689S8J).
    fn held_say(&self) -> Say {
        Say::Held {
            session: self.record.live.session.clone(),
            model: self.record.model.clone(),
        }
    }
}

impl Owned {
    fn lock(&self) -> MutexGuard<'_, SessionState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Writes the record of `state` in place of the one on disk. After
    /// the end of the ownership, it writes nothing: a record of a
    /// session that ended would make a new daemon do its end again.
    fn save(&self, state: &SessionState) -> Result<()> {
        if state.ended {
            return Ok(());
        }
        let tmp = self.record_path.with_extension("json.new");
        std::fs::write(&tmp, serde_json::to_vec_pretty(&state.record)?)
            .with_context(|| format!("cannot write {}", tmp.display()))?;
        std::fs::rename(&tmp, &self.record_path)
            .with_context(|| format!("cannot write {}", self.record_path.display()))
    }

    /// Says `say` to each `riff` that follows the session.
    fn tell(state: &mut SessionState, say: &Say) {
        state.followers.retain(Out::open);
        for out in &state.followers {
            out.say(say.clone());
        }
    }

    /// Says the line `text` of the daemon about the session to each
    /// `riff` that follows it, and keeps it for each later follower.
    fn say_line(state: &mut SessionState, text: String) {
        state.lines.push((state.seq, text.clone()));
        Self::tell(state, &Say::Line { text });
    }

    /// Keeps the note `line` of the relay with the key `key`
    /// ([`SessionAsk::Note`]) as a line of the session ([`kept_note`]),
    /// and gives the line for the log of the daemon
    /// (01M7G824SYKB3BN2MN9A9JKAG0). With no key of the relay
    /// (01M7GE3KYR7JZHDV5S7PKAZX57), or past [`NOTES`] notes, it keeps
    /// none, and gives why.
    fn note(&self, line: &str, key: &NoteKey) -> Result<String, &'static str> {
        let mut state = self.lock();
        if state.record.notes_key.as_ref() != Some(&key.seal()) {
            return Err(text::DAEMON_NOTE_REFUSED);
        }
        if state.notes >= NOTES {
            return Err(text::DAEMON_NOTES_FULL);
        }
        state.notes += 1;
        let note = kept_note(line, &self.scrub);
        Self::say_line(&mut state, note.clone());
        Ok(text::daemon_relay_note(&self.name, &note))
    }

    /// Takes the key `key` of the notes of the relay
    /// ([`SessionAsk::NoteKey`], 01M7GE3KYR7JZHDV5S7PKAZX57): only the
    /// first key of the container, as its first ask
    /// ([`SessionState::key_open`]). The same key again is done too: the
    /// relay gives it again when the answer did not reach it
    /// (01M7GJBESDBCHWB7SAT60JETEJ). It keeps the seal in the record on
    /// disk before the answer, so a new daemon keeps the notes of the
    /// relay too. When the record does not save, it takes no key, and
    /// takes none later.
    fn take_key(&self, key: &NoteKey) -> Result<(), &'static str> {
        let mut state = self.lock();
        let seal = key.seal();
        match &state.record.notes_key {
            Some(taken) if *taken == seal => return Ok(()),
            Some(_) => return Err(text::DAEMON_NOTE_KEY_TAKEN),
            None if !state.key_open => return Err(text::DAEMON_NOTE_KEY_SHUT),
            None => {}
        }
        state.key_open = false;
        state.record.notes_key = Some(seal);
        if let Err(e) = self.save(&state) {
            state.record.notes_key = None;
            eprintln!("riff daemon: {}: {e:#}", self.name);
            return Err(text::DAEMON_NOTE_KEY_UNSAVED);
        }
        Ok(())
    }

    /// An ask of the container that is not the key of the relay came
    /// first: the daemon takes no key of the notes from now on
    /// ([`SessionState::key_open`], 01M7GXY2PHRN2RHVC3HW8FMAWT).
    fn shut_key(&self) {
        self.lock().key_open = false;
    }

    /// `claude` of the session refused its sign-in. With a token set, the
    /// daemon marks the token refused, so that it starts no new session,
    /// and says why in the lines of the session
    /// (01M58B7H7HD0H48A0C79F8M4CR).
    fn token_refused(&self, state: &mut SessionState) {
        if !crate::claude_token::held() {
            return;
        }
        if !crate::claude_token::refused(&self.dir) {
            if let Err(e) = crate::claude_token::refuse(&self.dir) {
                eprintln!("riff daemon: {e:#}");
            }
            eprintln!("riff daemon: {}: {}", self.name, text::CLAUDE_TOKEN_REFUSED);
        }
        Self::say_line(state, text::CLAUDE_TOKEN_REFUSED.to_owned());
    }

    /// Takes the event `seq` of the relay, and gives the number of
    /// events that the daemon has. The daemon takes only the next event:
    /// it has each one before it.
    fn event(&self, seq: u64, line: &str) -> u64 {
        let mut state = self.lock();
        if seq != state.seq + 1 {
            return state.seq;
        }
        let line = self.scrub.event(line).into_owned();
        if state.log.write_all(format!("{line}\n").as_bytes()).is_err() {
            return state.seq;
        }
        state.seq = seq;
        state.last = tokio::time::Instant::now();
        let event = serde_json::from_str::<Value>(&line).ok();
        if let Some(tasks) = event.as_ref().and_then(background_tasks)
            && tasks != state.tasks
        {
            // The limit depends on the tasks: the watch counts again.
            state.tasks = tasks;
            self.closing.notify_one();
        }
        if let Some(step) = event
            .as_ref()
            .and_then(|e| crate::run::event_lines(e).pop())
        {
            state.last_step = step;
        }
        if event.as_ref().is_some_and(crate::claude_token::refusal) {
            self.token_refused(&mut state);
        }
        if let Some(event) = event
            && event["type"] == "result"
        {
            // A turn that a takeover interrupts ends with an error: that
            // is no fail of the session.
            state.record.failed |= event["is_error"] == true && !state.record.interrupt;
            // The end of the one turn: claude ends when its input
            // closes.
            if !state.record.closed {
                state.record.closed = true;
                if let Some(relay) = &state.relay {
                    relay.say(Say::Close);
                }
                self.closing.notify_one();
            }
            if let Err(e) = self.save(&state) {
                eprintln!("riff daemon: {e:#}");
            }
        }
        Self::tell(&mut state, &Say::Event { seq, line });
        seq
    }

    /// Follows the session on `out`: each event after `after` and each
    /// line of the daemon in its place ([`replay`]), then each new one.
    /// After the take of the followers, it says the end at once.
    fn follow(&self, out: Out, after: u64) -> Result<()> {
        let mut state = self.lock();
        let log = if after < state.seq {
            let events = state.record.folder.join(EVENTS);
            std::fs::read_to_string(&events)
                .with_context(|| format!("cannot read {}", events.display()))?
        } else {
            String::new()
        };
        replay(&out, &log, state.seq, after, &state.lines);
        match state.end {
            Some(ended) => out.say(Say::Ended(ended)),
            None => state.followers.push(out),
        }
        Ok(())
    }

    /// Relays the session on the connection of its relay: the hello said
    /// `protocol`, `inputs`, `closed` and `held`.
    async fn relay(
        &self,
        protocol: u32,
        (inputs, closed, held): (u64, bool, bool),
        mut lines: Lines<BufReader<OwnedReadHalf>>,
        write: OwnedWriteHalf,
    ) {
        let (out, written) = writer(write);
        {
            let mut state = self.lock();
            out.say(Say::Resume { events: state.seq });
            state.relay_protocol = protocol;
            state.held = held;
            // A takeover that ended while the relay was away: go on
            // first, so that the new input reaches the new claude.
            let gone_on = held && !state.record.takeover;
            if gone_on {
                out.say(Say::GoOn);
                state.held = false;
                state.record.interrupt = false;
            }
            let given = usize::try_from(inputs).unwrap_or(usize::MAX);
            for line in state.record.inputs.iter().skip(given) {
                out.say(Say::Input { line: line.clone() });
            }
            if gone_on && usize::try_from(inputs).is_ok_and(|n| n >= state.record.inputs.len()) {
                let line = user_line(text::TAKEOVER_GO_ON);
                state.record.inputs.push(line.clone());
                out.say(Say::Input { line });
                state.record.closed = false;
            }
            if gone_on {
                for line in std::mem::take(&mut state.waiting) {
                    state.record.inputs.push(line.clone());
                    out.say(Say::Input { line });
                }
            }
            if state.record.closed && !closed && !gone_on {
                out.say(Say::Close);
            }
            if state.record.takeover && !held {
                out.say(Say::Hold {
                    interrupt: state.record.interrupt,
                });
            }
            if held
                && state.record.takeover
                && let Some(taker) = &state.taker
            {
                taker.say(state.held_say());
            }
            state.relay = Some(out.clone());
            if let Err(e) = self.save(&state) {
                eprintln!("riff daemon: {e:#}");
            }
        }
        while let Ok(Some(line)) = lines.next_line().await {
            // A line of a newer relay that this daemon does not know:
            // skip it.
            match serde_json::from_str::<Up>(&line) {
                Ok(Up::Event { seq, line }) => {
                    let has = self.event(seq, &line);
                    if has < seq {
                        // The daemon could not keep the event: the relay
                        // connects again and sends it again.
                        break;
                    }
                    out.say(Say::Ack { seq: has });
                }
                Ok(Up::Exit { seq, code, head }) => {
                    // The exit counts only after each event before it.
                    if self.lock().seq + 1 < seq {
                        break;
                    }
                    // The sweep reads the head before the removal of the
                    // clone (01M7GA96FQS4PR0X6RNPMCT2V5).
                    if let Some(head) = head {
                        let folder = self.lock().record.folder.clone();
                        if let Err(e) = sweep::note_head(&folder, &head) {
                            eprintln!("riff daemon: {e:#}");
                        }
                    }
                    out.say(Say::Ack { seq });
                    let _ = self.notes.send(Note::Exit(code));
                }
                Ok(Up::Held) => {
                    let mut state = self.lock();
                    state.held = true;
                    if state.record.takeover {
                        if let Some(taker) = &state.taker {
                            taker.say(state.held_say());
                        }
                    } else {
                        // The person left before the end of the turn.
                        state.go_on();
                        if let Err(e) = self.save(&state) {
                            eprintln!("riff daemon: {e:#}");
                        }
                    }
                }
                Err(_) => {}
            }
        }
        {
            let mut state = self.lock();
            if state.relay.as_ref().is_some_and(|r| r.same(&out)) {
                state.relay = None;
            }
        }
        let _ = self.notes.send(Note::Gone);
        drop(out);
        let _ = written.await;
    }
}

/// The number of background tasks that the event `event` of `claude`
/// lists, or `None` when it is not a `background_tasks_changed` event.
///
/// ```
/// use riff::daemon::background_tasks;
/// use serde_json::json;
///
/// let one = json!({"type":"system","subtype":"background_tasks_changed",
///     "tasks":[{"task_id":"b1","task_type":"local_bash","description":"wait for just check"}]});
/// assert_eq!(background_tasks(&one), Some(1));
/// let none = json!({"type":"system","subtype":"background_tasks_changed","tasks":[]});
/// assert_eq!(background_tasks(&none), Some(0));
/// assert_eq!(background_tasks(&json!({"type":"result"})), None);
/// ```
pub fn background_tasks(event: &Value) -> Option<usize> {
    (event["type"] == "system" && event["subtype"] == "background_tasks_changed")
        .then(|| event["tasks"].as_array().map_or(0, Vec::len))
}

/// The number of background tasks in the last `background_tasks_changed`
/// event of the log `path`: 0 when there is none.
fn tasks_in(path: &Path) -> usize {
    std::fs::read_to_string(path).map_or(0, |log| {
        log.lines()
            .rev()
            .find_map(|line| background_tasks(&serde_json::from_str::<Value>(line).ok()?))
            .unwrap_or(0)
    })
}

/// The number of lines of the file `path`: 0 when it is not there.
fn lines_of(path: &Path) -> u64 {
    std::fs::read(path).map_or(0, |bytes| {
        bytes.iter().filter(|&&b| b == b'\n').count() as u64
    })
}

/// Says on `out` each event of the log `log` after the event `after`,
/// up to the event `seq`, and each line of `lines` that came after the
/// event `after`, in its place (01M57GCZXZZRPGGWC5HZS49DGM).
fn replay(out: &Out, log: &str, seq: u64, after: u64, lines: &[(u64, String)]) {
    let mut lines = lines.iter().filter(|(at, _)| *at >= after).peekable();
    for (n, line) in (1..=seq).zip(log.lines()) {
        while let Some((_, text)) = lines.next_if(|(at, _)| *at < n) {
            out.say(Say::Line { text: text.clone() });
        }
        if n > after {
            out.say(Say::Event {
                seq: n,
                line: line.to_owned(),
            });
        }
    }
    for (_, text) in lines {
        out.say(Say::Line { text: text.clone() });
    }
}

/// The end of a session, which the daemon keeps for [`KEEP_END`] after
/// the end (01M57GCZVJAHAMPEYY1T6GA48P). A follow that comes after the
/// end, for example the next page of `riff daemon events --host`, gets
/// what a follower that stayed got. The folder of the session can go at
/// its end, so the daemon keeps the log itself.
struct Gone {
    /// The log of the events, with no secret.
    log: String,
    /// The number of events.
    seq: u64,
    /// Each line of the daemon about the session.
    lines: Vec<(u64, String)>,
    /// How the session ended.
    ended: Ended,
    /// The time of the end.
    at: tokio::time::Instant,
}

impl Gone {
    /// Says on `out` each event after `after`, each line in its place,
    /// then the end.
    fn follow(&self, out: &Out, after: u64) {
        replay(out, &self.log, self.seq, after, &self.lines);
        out.say(Say::Ended(self.ended));
    }
}

/// The daemon: the sessions of this machine, on the runtime `R`.
pub struct Daemon<R> {
    runtime: R,
    dir: PathBuf,
    since_ms: i64,
    /// The binary that the daemon binds into each session
    /// ([`crate::release::session_riff`]).
    relay_bin: PathBuf,
    /// True when [`crate::release::DYNAMIC`] lets the daemon bind a
    /// binary that is not static: a test.
    any_relay: bool,
    /// The quiet limit of each session ([`QUIET_LIMIT`]).
    quiet: Duration,
    /// The quiet limit of a session of a wave ([`EXIT_GRACE`]).
    grace: Duration,
    live: Mutex<BTreeMap<String, Arc<Owned>>>,
    /// The end of each session that ended in the last `keep_end`.
    gone: Mutex<BTreeMap<String, Gone>>,
    /// How long the daemon keeps the end of a session ([`KEEP_END`]).
    keep_end: Duration,
    /// The limit of the host, and the starts that wait for room.
    room: Arc<Room>,
    /// The forge and the riff of the waves ([`crate::wave::Live`]).
    world: Arc<dyn World>,
    /// The waves that run, by repository.
    waves: Mutex<BTreeMap<String, Running>>,
    /// The time between two looks of a wave at `main` and the pull requests
    /// ([`crate::look::LOOK_EVERY`]).
    look_every: Duration,
    /// The wait of a full host before a claim of a wave
    /// ([`crate::wave::CLAIM_WAIT`], #1729).
    claim_wait: Duration,
    /// The time between two tries of a step that failed, and that the
    /// daemon tries again by itself ([`facts::every`]): a start of a
    /// follower of a wave on riff-server ([`crate::followers`], #2085), a
    /// start again of a lead on a locked keyring ([`Daemon::lead_back`],
    /// #2098), the steps after the end of a session on a locked keyring,
    /// and a claim that another session holds (#2114).
    retry_every: Duration,
    /// A session ended, or a job of a wave ended: the waves look again.
    changed: Notify,
    /// The folders of the sessions: the jobs that run, and one sweep at
    /// a time ([`sweep`]).
    folders: Arc<sweep::Folders>,
    /// The new start on a new riff, for the lead of another host. With
    /// none, the daemon has no session on riff-server: a test
    /// ([`remote`]).
    again: Option<Arc<remote::Again>>,
    /// The task of the session on riff-server of each repository that
    /// the daemon serves ([`remote::serve`]).
    serving: Mutex<BTreeMap<String, (remote::Served, JoinHandle<()>)>>,
    /// The notes for the lead of each repository that a session of
    /// [`remote::serve`] sends ([`facts::News`]).
    news: facts::News,
    /// The failed starts of each session of [`remote::serve`]
    /// ([`remote::Starts`], #2075).
    starts: remote::Starts,
    /// The sends of the facts of each session of [`remote::serve`]
    /// ([`facts::Sends`], #1858).
    sends: facts::Sends,
    /// The reason of the last end of each item of a wave ([`crate::ends`]).
    ends: Mutex<BTreeMap<String, String>>,
    /// The repository and the item of each job of a wave whose session
    /// ended while no daemon ran, until the steps after its end are done
    /// ([`Daemon::recover`], #2114).
    ending: Mutex<BTreeSet<(String, String)>>,
    /// When riff-server refused the claim of an item of a wave because
    /// another session holds it, or a hold keeps it, by repository and
    /// item (#2114).
    refused: Mutex<BTreeMap<(String, String), tokio::time::Instant>>,
    /// The pull of the session image that failed for the wave of each
    /// repository, until a pull works (01M5SMSB3H1E9NXMBDN8ZDJ6CD).
    pulls: Mutex<BTreeMap<String, Pulled>>,
    /// The session of each lead whose stale sign-in the person heard of
    /// in riff chat ([`Daemon::stale_leads`]).
    stale: Mutex<std::collections::BTreeSet<String>>,
    /// How long the transcript of a lead stays quiet before the lead counts as
    /// idle ([`LEAD_IDLE`], [`crate::lead::quiet`]).
    lead_idle: Duration,
    /// The session of each lead whose start again on the new riff waits, and
    /// the person heard of it in riff chat ([`Daemon::leads_again`]).
    again_told: Mutex<std::collections::BTreeSet<String>>,
    /// The session of the lead of each repository that starts again with
    /// no container now ([`Daemon::lead_back`]): it is the lead of this
    /// host ([`Daemon::lead_session`]).
    backs: Mutex<BTreeMap<String, String>>,
    /// The faults in a row of the starts of the lead of each repository on
    /// this host (#2032, [`crate::lead_host::Faults`]): the lead loop waits
    /// before its next start.
    faults: crate::lead_host::Faults,
    /// The session of each lead that lost its network at the restart of the
    /// daemon: the person heard of it in riff chat, and `riff daemon status`
    /// shows it ([`Daemon::recover`]).
    lost: Mutex<std::collections::BTreeSet<String>>,
    /// The repositories and images whose tools the daemon looked at since it
    /// started ([`Daemon::check_tools`]).
    looked: Mutex<BTreeSet<String>>,
    /// The images whose `gh` the daemon probed, and whether the image has
    /// its own `gh` at [`crate::gh_wrapper::BIND`] ([`Daemon::has_own_gh`]).
    own_gh: Mutex<BTreeMap<String, bool>>,
    /// The forge and the posts of the watches ([`crate::watches`]).
    lookout: Arc<dyn crate::watches::Lookout>,
    /// A turn of a lead ended: [`Daemon::leads_again_every`] looks now
    /// ([`Daemon::turn_ended`], 01M6WBX2FQEHW92Y1A5HM4H8BM).
    again_now: Arc<Notify>,
    /// True when `riff update` replaced the binary of this daemon: it starts
    /// no lead again until its own new start (01M6WBX2FT7Y9FV9VGGPDBKAHM).
    own_replaced: Arc<dyn Fn() -> bool + Send + Sync>,
    /// True when the host updates riff by itself (`update.auto`): the watch
    /// of a deploy that passed waits for the new riff of the daemon
    /// (01M6WBX2G1PX11D89HNBAZ6MCM).
    auto: Arc<dyn Fn() -> bool + Send + Sync>,
    /// The repositories whose last worker or verify got no token of a
    /// GitHub App, and why ([`gh_token`], 01M6Z87A04EXTT1FFJSJ1EM6TB):
    /// `riff daemon status` names them, and the wave waits.
    no_starts: Mutex<BTreeMap<String, NoStart>>,
    /// The repositories whose lead has no token on GitHub at all, and why
    /// (01M6YC3T0TXANJH6YMTJZR1HCR): `riff daemon status` names them.
    no_tokens: Mutex<BTreeMap<String, String>>,
    /// Each riff-server whose renews of the tokens on GitHub the daemon
    /// follows ([`Daemon::follow_renews`], 01M74MB99RT6B9MKSBMSVD4JRG).
    renews: Mutex<BTreeSet<String>>,
    /// The events of the GitHub App of each repository of a wave
    /// ([`crate::hooks::Told`], #1656): the loop of the wave and its look
    /// share them, and `riff daemon status` shows them.
    told: Mutex<BTreeMap<String, Arc<crate::hooks::Told>>>,
    /// The verdicts of the heads of the verifies of each repository, and
    /// the new verify requests of its last look ([`Daemon::verified`],
    /// [`crate::wave::Verdicts`], #1960, #2019).
    verdicts: Mutex<BTreeMap<String, crate::wave::Verdicts>>,
    /// Why the last look at the folders of the volumes failed
    /// ([`Daemon::guard_volumes`], 01M7EW2106JGGTSZKMRG4N9SH0), or `None`
    /// when it read each folder.
    volumes_unread: Mutex<Option<VolumesUnread>>,
    /// The wave of each repository whose job found no folders of the
    /// volumes before its claim, with the time of that job
    /// ([`Daemon::volumes_refused`], 01M7EZCTKYFPS4QDQ1N3K3BT23).
    volume_waits: Mutex<BTreeMap<String, std::time::Instant>>,
    /// The looks at the free disk of the host ([`Daemon::look_disk`],
    /// 01M7G430FB68R1322AT8H94KYR).
    disk_looks: Mutex<DiskLooks>,
    /// The text of the compile cache for the note of a low disk:
    /// [`crate::compile_cache::shown`], or a fake in a test.
    cache: Arc<dyn Fn() -> String + Send + Sync>,
}

/// What the looks at the free disk saw ([`Daemon::look_disk`]).
#[derive(Debug, Default)]
struct DiskLooks {
    /// The last look saw the free disk below its floor.
    low: bool,
    /// The storage of the runtime.
    storage: Storage,
}

/// The storage of the runtime for the floor of free disk
/// ([`Daemon::look_disk`], 01M7G43090V1F263GYK3GQEXCZ).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum Storage {
    /// No look found it yet, and the log has no fault of it.
    #[default]
    Unknown,
    /// No look found it yet, and the log has the fault of the first look.
    Told,
    /// The room watches its disk.
    Watched,
}

/// A pull of the session image that failed. [`Daemon::have_image`] gives
/// it as its error, so a wave can tell it from each other fault
/// (01M5SMSB3H1E9NXMBDN8ZDJ6CD).
#[derive(Debug)]
pub(crate) struct PullFailed {
    /// The image.
    pub(crate) image: String,
    /// Why podman could not pull it.
    pub(crate) reason: String,
}

impl std::fmt::Display for PullFailed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", text::run_no_image(&self.image), self.reason)
    }
}

impl std::error::Error for PullFailed {}

/// The last failed pull of the wave of a repository.
struct Pulled {
    image: String,
    reason: String,
    /// When it failed.
    at: std::time::Instant,
}

/// A failed pull as the wave reads it ([`Daemon::failed_pull`]).
pub(crate) struct FailedPull {
    /// The image.
    pub(crate) image: String,
    /// Why podman could not pull it.
    pub(crate) reason: String,
    /// True while the wave waits for its next try.
    pub(crate) waits: bool,
}

/// A wave that runs in the daemon.
struct Running {
    /// The wave.
    wave: Wave,
    /// The task of its loop.
    task: JoinHandle<()>,
    /// The task of its look ([`crate::wave::watch`]).
    look: JoinHandle<()>,
    /// The task of its lead loop ([`crate::lead_host`]), when the world runs
    /// one.
    lead: Option<JoinHandle<()>>,
    /// The items of its jobs that the daemon does not own yet.
    taken: Arc<Mutex<std::collections::BTreeSet<String>>>,
    /// The starts of each item in this run of the wave.
    starts: crate::wave::Starts,
    /// What it did last.
    word: Arc<Mutex<String>>,
    /// The verifies and the rebases that wait for another pull request.
    waits: crate::wave::Waits,
    /// The failed starts of its followers on riff-server
    /// ([`crate::followers`], #2085).
    followers: crate::followers::Followers,
}

impl Running {
    /// Ends its loop, its look and its lead loop. Its jobs go on, and so
    /// does its lead.
    fn abort(&self) {
        self.task.abort();
        self.look.abort();
        if let Some(lead) = &self.lead {
            lead.abort();
        }
    }
}

/// Binds the control socket in the folder `dir` of the daemon. It
/// refuses when a daemon answers there. It takes the place of a socket
/// that no daemon answers.
pub async fn listen(dir: &Path) -> Result<UnixListener> {
    private_dir(dir)?;
    let path = socket(dir);
    if std::fs::symlink_metadata(&path).is_ok() {
        if let Ok(status) = status(dir).await {
            bail!("{}", text::daemon_runs_already(status.pid, &path));
        }
        std::fs::remove_file(&path).with_context(|| format!("cannot remove {}", path.display()))?;
    }
    bind_in(dir, SOCKET)
}

impl<R: Runtime + 'static> Daemon<R> {
    /// A daemon with no session, on `runtime`, with its folder `dir`. It
    /// binds its own binary into each session ([`own_binary`]). Only one
    /// daemon may open a folder: call [`listen`] first. Its quiet limit
    /// is [`QUIET_LIMIT`], or the value of [`QUIET_VAR`]. The host runs no
    /// git in its folder of the sessions ([`crate::host_git::guard_also`],
    /// 01M7DZ429QFWTSEA6JH1DVZJM0).
    pub fn new(runtime: R, dir: PathBuf) -> Result<Self> {
        private_dir(&dir)?;
        let room = Room::new(
            dir.clone(),
            Arc::new(crate::room::free_memory),
            Arc::new(crate::disk::here),
        );
        let daemon = Daemon {
            runtime,
            dir,
            since_ms: now_ms(),
            relay_bin: own_binary()
                .map(|me| crate::release::session_riff(&me))
                .unwrap_or_else(|_| PathBuf::from("riff")),
            any_relay: crate::release::takes_dynamic(),
            quiet: quiet_limit(),
            grace: quiet_limit().min(EXIT_GRACE),
            live: Mutex::new(BTreeMap::new()),
            gone: Mutex::new(BTreeMap::new()),
            keep_end: KEEP_END,
            room,
            world: Arc::new(crate::wave::Live::default()),
            waves: Mutex::new(BTreeMap::new()),
            look_every: crate::look::LOOK_EVERY,
            claim_wait: crate::wave::CLAIM_WAIT,
            retry_every: facts::every(),
            changed: Notify::new(),
            folders: Arc::default(),
            again: None,
            serving: Mutex::new(BTreeMap::new()),
            news: facts::News::default(),
            starts: remote::Starts::default(),
            sends: facts::Sends::default(),
            ends: Mutex::new(BTreeMap::new()),
            ending: Mutex::default(),
            refused: Mutex::default(),
            pulls: Mutex::new(BTreeMap::new()),
            stale: Mutex::default(),
            lead_idle: lead_idle(),
            again_told: Mutex::default(),
            backs: Mutex::default(),
            faults: crate::lead_host::Faults::default(),
            lost: Mutex::default(),
            looked: Mutex::default(),
            own_gh: Mutex::default(),
            lookout: Arc::new(crate::watches::Here),
            again_now: Arc::default(),
            own_replaced: Arc::new(crate::platform::own_replaced),
            auto: Arc::new(|| {
                crate::settings::path()
                    .and_then(|path| crate::settings::update_auto(&path))
                    .unwrap_or(false)
            }),
            no_starts: Mutex::default(),
            no_tokens: Mutex::default(),
            renews: Mutex::default(),
            told: Mutex::default(),
            verdicts: Mutex::default(),
            volumes_unread: Mutex::default(),
            volume_waits: Mutex::default(),
            disk_looks: Mutex::default(),
            cache: Arc::new(crate::compile_cache::shown),
        };
        crate::host_git::guard_also(&daemon.sessions_dir());
        // The disk of the folder of the sessions counts for the floor of
        // free disk (01M7G43090V1F263GYK3GQEXCZ).
        daemon.room.watch(daemon.sessions_dir());
        Ok(daemon)
    }

    /// The daemon that takes `replaced` for the fact that `riff update`
    /// replaced its binary, for a test (01M6WBX2FT7Y9FV9VGGPDBKAHM).
    #[must_use]
    pub fn with_own_replaced(mut self, replaced: Arc<dyn Fn() -> bool + Send + Sync>) -> Self {
        self.own_replaced = replaced;
        self
    }

    /// The daemon of a host with `update.auto` set to `auto`, for a test
    /// (01M6WBX2G1PX11D89HNBAZ6MCM).
    #[must_use]
    pub fn with_auto(mut self, auto: bool) -> Self {
        self.auto = Arc::new(move || auto);
        self
    }

    /// The daemon with the quiet limit `quiet` in place of
    /// [`QUIET_LIMIT`].
    #[must_use]
    pub fn with_quiet(mut self, quiet: Duration) -> Self {
        self.quiet = quiet;
        self.grace = quiet.min(EXIT_GRACE);
        self
    }

    /// The daemon with the grace `grace` of the sessions of a wave in
    /// place of [`EXIT_GRACE`], for a test.
    #[must_use]
    pub fn with_grace(mut self, grace: Duration) -> Self {
        self.grace = grace;
        self
    }

    /// The daemon that counts a lead as idle after `idle` in place of
    /// [`LEAD_IDLE`], for a test.
    #[must_use]
    pub fn with_lead_idle(mut self, idle: Duration) -> Self {
        self.lead_idle = idle;
        self
    }

    /// The daemon that keeps the end of a session for `keep` in place of
    /// [`KEEP_END`], for a test.
    #[must_use]
    pub fn with_keep_end(mut self, keep: Duration) -> Self {
        self.keep_end = keep;
        self
    }

    /// The daemon with the free memory of `memory`, for a test.
    #[must_use]
    pub fn with_memory(mut self, memory: crate::room::Memory) -> Self {
        self.room = self.room.with_memory(memory);
        self
    }

    /// The daemon with the free disk of `disk`, for a test.
    #[must_use]
    pub fn with_disk(mut self, disk: crate::room::DiskOf) -> Self {
        self.room = self.room.with_disk(disk);
        self
    }

    /// The daemon whose note of a low disk has the text `cache` for the
    /// compile cache, for a test.
    #[must_use]
    pub fn with_cache(mut self, cache: Arc<dyn Fn() -> String + Send + Sync>) -> Self {
        self.cache = cache;
        self
    }

    /// The daemon that binds `riff` into each session in place of its
    /// own binary, for a test.
    #[must_use]
    pub fn with_relay(mut self, riff: PathBuf) -> Self {
        self.relay_bin = riff;
        self
    }

    /// The daemon with the forge and the riff of `world` for its waves,
    /// for a test.
    #[must_use]
    pub fn with_world(mut self, world: Arc<dyn World>) -> Self {
        self.world = world;
        self
    }

    /// The daemon whose watches look at the forge and post through
    /// `lookout`, for a test ([`crate::watches`]).
    #[must_use]
    pub fn with_lookout(mut self, lookout: Arc<dyn crate::watches::Lookout>) -> Self {
        self.lookout = lookout;
        self
    }

    /// The daemon whose waves look at `main` and the pull requests each
    /// `every` in place of [`crate::look::LOOK_EVERY`], for a test.
    #[must_use]
    pub fn with_look_every(mut self, every: Duration) -> Self {
        self.look_every = every;
        self
    }

    /// The time between two looks of a wave at `main` and the pull
    /// requests.
    pub(crate) fn look_every(&self) -> Duration {
        self.look_every
    }

    /// The daemon whose waves wait `wait` before a claim on a full host in
    /// place of [`crate::wave::CLAIM_WAIT`], for a test.
    #[must_use]
    pub fn with_claim_wait(mut self, wait: Duration) -> Self {
        self.claim_wait = wait;
        self
    }

    /// The wait of a full host before a claim of a wave ([`crate::wave::claim_wait`]).
    pub(crate) fn claim_wait(&self) -> Duration {
        self.claim_wait
    }

    /// The daemon that tries a step that failed again each `every` in
    /// place of [`facts::every`], for a test (#2085, #2098).
    #[must_use]
    pub fn with_retry_every(mut self, every: Duration) -> Self {
        self.retry_every = every;
        self
    }

    /// The time between two tries of a step that failed: a start of a
    /// follower of a wave on riff-server ([`crate::followers::follow`]), a
    /// start again of a lead on a locked keyring ([`Daemon::lead_back`]),
    /// the steps after the end of a session on a locked keyring
    /// ([`crate::wave::finish`]), and a claim that another session holds
    /// ([`Daemon::refused_claims`]).
    pub(crate) fn retry_every(&self) -> Duration {
        self.retry_every
    }

    /// The daemon with a session on riff-server for each repository that
    /// it serves, and the new start of `again` ([`remote`]).
    #[must_use]
    pub fn with_again(mut self, again: remote::Again) -> Self {
        self.again = Some(Arc::new(again));
        self
    }

    /// Serves the lead of the repository of `wave` from now on: it keeps
    /// it in [`remote::SERVED_FILE`], and starts its session on
    /// riff-server, or starts it again with the new facts of `wave`
    /// (01M579Z9JE6HY9HG3PWR1RR0RQ).
    pub fn serve_repo(&self, wave: &Wave) -> Result<()> {
        let served = remote::serve_in_file(&self.dir, wave)?;
        self.spawn_served(served);
        Ok(())
    }

    /// Starts the session on riff-server of each repository of
    /// [`remote::SERVED_FILE`] where the host has a part ([`parts`]). A
    /// repository whose wave the daemon runs
    /// ([`crate::wave::WAVES_FILE`]) and that is not there yet goes in
    /// first, with the server of the wave. A repository where the host has
    /// no part is not served any more ([`Daemon::retire`]).
    pub fn serve_repos(&self) {
        self.parts_start();
        match crate::wave::read_waves(&self.dir) {
            Ok(waves) => {
                let served = remote::read_served(&self.dir).unwrap_or_default();
                for wave in waves.values().filter(|w| !served.contains_key(&w.repo)) {
                    if let Err(e) = remote::serve_in_file(&self.dir, wave) {
                        eprintln!("riff daemon: {e:#}");
                    }
                }
            }
            Err(e) => eprintln!("riff daemon: {e:#}"),
        }
        for line in self.retire_all() {
            println!("{line}");
        }
        match remote::read_served(&self.dir) {
            Ok(served) => served.into_values().for_each(|s| self.spawn_served(s)),
            Err(e) => eprintln!("riff daemon: {e:#}"),
        }
    }

    /// Starts the session of `served`, when it does not run with the
    /// same facts.
    fn spawn_served(&self, served: remote::Served) {
        if self.again.is_none() {
            return;
        }
        let mut serving = self.serving.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((old, task)) = serving.get(&served.wave.repo) {
            if *old == served && !task.is_finished() {
                return;
            }
            task.abort();
            // A session that a new join replaces ends on riff-server.
            if old.session != served.session && !task.is_finished() {
                tokio::spawn(remote::end_served(self.dir.clone(), old.clone()));
            }
        }
        let (news, sends) = (self.news.clone(), self.sends.clone());
        let every = facts::every();
        let task = tokio::spawn(remote::serve(
            self.dir.clone(),
            served.clone(),
            news,
            sends,
            self.starts.clone(),
            every,
        ));
        serving.insert(served.wave.repo.clone(), (served, task));
    }

    /// `riff daemon restart`: when the daemon runs an old riff and is
    /// idle ([`Status::busy`]), it asks systemd to start it again after
    /// [`RESTART_DELAY`], so the reply reaches the lead of another host
    /// first (01M579Z9SAN24QGN1VV5C7EHM9). It gives the line of the
    /// decision.
    pub async fn restart_now(&self) -> String {
        let status = self.status().await;
        let old = self.again.as_ref().is_some_and(|again| (again.old)());
        let decided = remote::Restart::of(old, status.busy());
        if decided == remote::Restart::Now
            && let Some(again) = self.again.clone()
        {
            let (world, records) = (self.world.clone(), self.records());
            tokio::spawn(async move {
                // The leads hear of it first (01M5SNV7H3739PXW73H14XM4B8).
                tell_leads_restart(&world, &records).await;
                tokio::time::sleep(RESTART_DELAY).await;
                if let Err(e) = (again.restart)() {
                    let error = text::daemon_no_restart(&format!("{e:#}"));
                    eprintln!("riff daemon: {error}");
                }
            });
        }
        text::daemon_restart(decided, &status.build)
    }

    /// Ends the session in the container `name` for a person: it frees
    /// the item of the session on riff-server at once, then stops the
    /// container (01M579Z9VRD12FRK6DSYVKDHQB). It refuses the lead: a
    /// person ends it with `riff lead restart` ([`Daemon::stop_lead`]). It
    /// gives a line for each step.
    pub async fn end_session(&self, name: &str) -> Result<Vec<String>> {
        let Some(owned) = self.lock().get(name).cloned() else {
            bail!("{}", text::daemon_no_session(name));
        };
        let record = owned.lock().record.clone();
        if record.terminal {
            bail!("{}", text::daemon_end_lead(name));
        }
        let item = &record.live.item;
        let freed = match self.world.free(&record).await {
            Ok(()) => text::daemon_freed(item),
            Err(e) => text::daemon_not_freed(item, &format!("{e:#}")),
        };
        owned.stop.notify_one();
        Ok(vec![freed, text::daemon_ends(name)])
    }

    /// `riff lead restart` for `repo` (#1644, #1793): the daemon stops the container
    /// of the lead of the repository, and waits up to [`LEAD_STOP_WAIT`]
    /// for its end. The lead leaves riff-server, and the host loses the
    /// part lead. The daemon starts the lead no more, also after an
    /// update: the container is gone, and so is its record. Last, it stops
    /// serving the repository when the host has no other part in it
    /// ([`Daemon::retire`]). It gives a line for each step. It fails when
    /// the host runs no lead of the repository. The notes of the lead are
    /// the business of the caller: the daemon asks nobody for them.
    pub async fn stop_lead(&self, repo: &str) -> Result<Vec<String>> {
        let found = self
            .lock()
            .iter()
            .find(|(_, owned)| {
                let record = &owned.lock().record;
                record.terminal && record.me.place().repo_text() == repo
            })
            .map(|(name, owned)| (name.clone(), owned.clone()));
        let Some((name, owned)) = found else {
            bail!("{}", text::lead_stop_none(repo));
        };
        let record = owned.lock().record.clone();
        owned.stop.notify_one();
        // A lead that this daemon took up has no end of its own: it looks.
        owned.look.notify_one();
        let until = tokio::time::Instant::now() + LEAD_STOP_WAIT;
        // The new lead of the project can start in a container of the same
        // name, as a new session (#1793): the wait is for the old session.
        let old = record.live.session.clone();
        let runs = || {
            self.lock()
                .get(&name)
                .is_some_and(|owned| owned.lock().record.live.session == old)
        };
        while runs() {
            if tokio::time::Instant::now() >= until {
                bail!("{}", text::lead_stop_slow(&name, LEAD_STOP_WAIT));
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        // The task of the lead takes the part too. It does so after it
        // closed the session, so the reply waits for it here. A new lead of
        // the project on this host keeps the part.
        if self.lead_session(repo).is_none() {
            self.lead_part(&record, false);
        }
        let mut lines = vec![text::lead_stopped(&name)];
        lines.extend(self.retire(repo));
        Ok(lines)
    }

    /// The folder of the daemon.
    /// Keeps `reason` as the reason of the last end of `item`.
    pub(crate) fn note_end(&self, item: &str, reason: String) {
        self.ends
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(item.to_owned(), reason);
    }

    /// The reason of the last end of `item` that this daemon saw.
    pub(crate) fn last_end(&self, item: &str) -> Option<String> {
        self.ends
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(item)
            .cloned()
    }

    fn ending_lock(&self) -> std::sync::MutexGuard<'_, BTreeSet<(String, String)>> {
        self.ending.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The items of the wave of `repo` whose session ended while no daemon
    /// ran, while the daemon does the steps after their end
    /// ([`Daemon::recover`], #2114). Their claims on riff-server end with
    /// these steps.
    pub(crate) fn ending(&self, repo: &str) -> BTreeSet<String> {
        self.ending_lock()
            .iter()
            .filter(|(r, _)| r == repo)
            .map(|(_, item)| item.clone())
            .collect()
    }

    fn refused_lock(
        &self,
    ) -> std::sync::MutexGuard<'_, BTreeMap<(String, String), tokio::time::Instant>> {
        self.refused.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Keeps that riff-server refused the claim of `item` of the wave of
    /// `repo` now: another session holds it, or a hold keeps it (#2114).
    pub(crate) fn claim_refused(&self, repo: &str, item: &str) {
        let key = (repo.to_owned(), item.to_owned());
        self.refused_lock().insert(key, tokio::time::Instant::now());
    }

    /// The items of the wave of `repo` whose claim riff-server refused in
    /// the last [`Daemon::retry_every`] ([`Daemon::claim_refused`]): the
    /// wave claims them again after that time (#2114).
    pub(crate) fn refused_claims(&self, repo: &str) -> BTreeSet<String> {
        let every = self.retry_every;
        let mut refused = self.refused_lock();
        refused.retain(|_, at| at.elapsed() < every);
        refused
            .keys()
            .filter(|(r, _)| r == repo)
            .map(|(_, item)| item.clone())
            .collect()
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The limit of the host and the line of the starts that wait.
    pub fn room(&self) -> &Arc<Room> {
        &self.room
    }

    /// The world of the waves and of the sessions: the forge and
    /// riff-server ([`crate::wave::Live`]), or the world of a test.
    pub(crate) fn world(&self) -> Arc<dyn World> {
        self.world.clone()
    }

    /// The notes of the daemon for the lead of each repository, until the
    /// session of the daemon for that repository sends them
    /// ([`facts::News`]).
    pub fn news(&self) -> &facts::News {
        &self.news
    }

    /// The events of the GitHub App of `repo` ([`crate::hooks::Told`],
    /// #1656). The first call reads the ID of the last wake from
    /// [`crate::hooks::WAKES_FILE`] in the folder of the daemon: a new
    /// start goes on after the last wake that it got.
    pub fn told(&self, repo: &str) -> Arc<crate::hooks::Told> {
        self.told
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .entry(repo.to_owned())
            .or_insert_with(|| Arc::new(crate::hooks::Told::load(&self.dir, repo)))
            .clone()
    }

    /// Keeps the `verdict` of the head of the verify `work` of the wave of
    /// `repo`: its status `riff/verify` (01M75R717PH1NCQJ338ASVYT63,
    /// 01M77K0EGH1HF0WA7WZH8BP2BP). The daemon put the PASS or the FAIL on
    /// the pull request, or the read before a claim found it. The loop of
    /// the wave starts no verify of that head that the verdict stops
    /// ([`Daemon::drop_verified`]). A look that started before this call
    /// does not count its new verify request of the head
    /// (01M78VFEVC5HZF8RATE11W28PB, [`crate::wave::Verdicts::fresh`]).
    pub(crate) fn verified(
        &self,
        repo: &str,
        work: &crate::wave::Work,
        verdict: crate::pr::Verdict,
    ) {
        self.verdicts
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .entry(repo.to_owned())
            .or_default()
            .keep(work.key(), verdict);
    }

    /// A look of the wave of `repo` starts: it reads the thread after
    /// each verdict that the daemon keeps now
    /// ([`crate::wave::Verdicts::look`]).
    pub(crate) fn look_starts(&self, repo: &str) {
        let mut verdicts = self.verdicts.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(kept) = verdicts.get_mut(repo) {
            kept.look();
        }
    }

    /// True when the verify `work` of `repo`, whose head has `verdict`,
    /// starts no session: a PASS, or a FAIL with no new verify request at
    /// the last look ([`crate::wave::Verdicts::stops`]).
    pub(crate) fn stops_verify(
        &self,
        repo: &str,
        work: &crate::wave::Work,
        verdict: crate::pr::Verdict,
    ) -> bool {
        let verdicts = self.verdicts.lock().unwrap_or_else(PoisonError::into_inner);
        let none = crate::wave::Verdicts::default();
        verdicts
            .get(repo)
            .unwrap_or(&none)
            .stops(&work.key(), verdict)
    }

    /// Takes out of `look` each verify of `repo` whose verdict stops it,
    /// keeps the new verify requests of the look, and forgets each head
    /// that the look shows neither as waiting nor as claimed or held
    /// ([`crate::wave::drop_verified`]).
    pub(crate) fn drop_verified(&self, repo: &str, look: &mut crate::wave::Look) {
        let mut verdicts = self.verdicts.lock().unwrap_or_else(PoisonError::into_inner);
        let kept = verdicts.entry(repo.to_owned()).or_default();
        crate::wave::drop_verified(look, kept);
        if kept.is_empty() {
            verdicts.remove(repo);
        }
    }

    /// Takes `told` for the events of its repository, for a test: short
    /// times of the safety look and of the grace.
    #[cfg(test)]
    pub(crate) fn set_told(&self, told: crate::hooks::Told) -> Arc<crate::hooks::Told> {
        let told = Arc::new(told);
        self.told
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(told.repo().to_owned(), told.clone());
        told
    }

    /// The number of sessions that the daemon owns, but the sessions
    /// with a terminal: the lead counts in no limit.
    pub fn live_count(&self) -> usize {
        self.lock()
            .values()
            .filter(|owned| !owned.lock().record.terminal)
            .count()
    }

    /// The record of each session that the daemon owns.
    pub fn records(&self) -> Vec<Record> {
        self.lock()
            .values()
            .map(|owned| owned.lock().record.clone())
            .collect()
    }

    /// The session ID of the lead of `repo` (`OWNER/REPO`) that this daemon
    /// runs, while its container runs or starts again ([`crate::lead_host::Ground::mine`]).
    pub fn lead_session(&self, repo: &str) -> Option<String> {
        self.records()
            .into_iter()
            .find(|r| r.terminal && r.me.place().repo_text() == repo)
            .map(|r| r.live.session)
            .or_else(|| self.backs_lock().get(repo).cloned())
    }

    /// How long ago the container of the lead of `repo` (`OWNER/REPO`) that
    /// this daemon runs started ([`crate::lead_host::Ground::ran`]).
    pub fn lead_ran(&self, repo: &str) -> Option<Duration> {
        self.records()
            .into_iter()
            .find(|r| r.terminal && r.me.place().repo_text() == repo)
            .map(|r| {
                let ran = now_ms().saturating_sub(r.live.since_ms);
                Duration::from_millis(u64::try_from(ran).unwrap_or(0))
            })
    }

    /// The faults in a row of the starts of the leads of this host (#2032).
    pub fn lead_faults(&self) -> &crate::lead_host::Faults {
        &self.faults
    }

    /// Tells the person in riff chat, once for each lead, that the
    /// sign-in of `claude` in the lead is stale
    /// (01M5NJ87YEHHGJBANM7CRYV56Z): the lead holds the sign-in file of
    /// the host, and the host replaced it ([`crate::lead::stale`]).
    /// `home` is the home of the person. It gives a line for each lead
    /// that it told of.
    pub async fn stale_leads(&self, home: &Path) -> Vec<String> {
        let mut lines = Vec::new();
        for record in self.records().into_iter().filter(|r| r.terminal) {
            let session = &record.live.session;
            if self
                .stale
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .contains(session)
                || !crate::lead::stale(&self.runtime, &record.live.name, home).await
            {
                continue;
            }
            self.stale
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(session.clone());
            let body = text::lead_sign_in_stale(&record.live.name);
            self.world.bot(&record, BotFact::LeadStale).await;
            lines.push(body);
        }
        lines
    }

    /// Looks at the sign-in of each lead each [`STALE_EVERY`], until the
    /// daemon stops ([`Daemon::stale_leads`]).
    pub fn stale_every(self: &Arc<Self>) {
        let Some(home) = std::env::var_os("HOME").filter(|h| !h.is_empty()) else {
            return;
        };
        let daemon = self.clone();
        tokio::spawn(async move {
            loop {
                for line in daemon.stale_leads(Path::new(&home)).await {
                    println!("riff daemon: {line}");
                }
                tokio::time::sleep(STALE_EVERY).await;
            }
        });
    }

    /// Starts each lead that runs an old riff again on the riff of this
    /// daemon, when the lead is idle (01M5TC24PB3YC2CC8BA275WSEN). A lead
    /// runs an old riff when `riff update` replaced the file that its
    /// container binds at [`RELAY_BIN`] ([`crate::lead::old`]). It is idle
    /// at the end of its turn, or when its transcript got no write in
    /// [`LEAD_IDLE`] ([`crate::lead::idle`], 01M6WBX2FQEHW92Y1A5HM4H8BM): a
    /// lead in a turn waits for the next look. While `riff update` replaced
    /// the binary of the daemon itself, it starts no lead: the new daemon
    /// does (01M6WBX2FT7Y9FV9VGGPDBKAHM). It gives one line for each lead
    /// that it started again, or that it first told the person of: the line
    /// is in riff chat too.
    pub async fn leads_again(self: &Arc<Self>) -> Vec<String> {
        if (self.own_replaced)() {
            return Vec::new();
        }
        let mut lines = Vec::new();
        for record in self.records().into_iter().filter(|r| r.terminal) {
            if self.lead_lost(&record, &mut lines).await {
                continue;
            }
            if crate::lead::old(&self.runtime, &record.live.name).await
                && crate::lead::idle(&record, self.lead_idle)
                && let Some(line) = self.lead_again(record).await
            {
                lines.push(line);
            }
        }
        lines
    }

    /// The claim lead of the project of the lead of `record` (#1791,
    /// 01M77PTJRNASXZ2SWD8HMSV681): when
    /// another session holds it, the daemon stops this lead, and it is
    /// true. When nobody holds it, the lead takes it again, as the person
    /// ([`World::lead_claim`]): a lead from before the claim, or a lead of
    /// a host that runs no wave. It puts a line for each step in `lines`.
    async fn lead_lost(&self, record: &Record, lines: &mut Vec<String>) -> bool {
        match self.world.lead_holder(record).await {
            Ok(Some(lead)) if lead.who().session() != Some(record.live.session.as_str()) => {
                lines.push(text::lead_lost(&record.live.name, &lead));
                match self.stop_lead(&record.me.place().repo_text()).await {
                    Ok(stopped) => lines.extend(stopped),
                    Err(e) => lines.push(format!("{e:#}")),
                }
                true
            }
            Ok(None) => {
                if let Err(e) = self.world.lead_claim(record).await {
                    lines.push(format!("{}: {e:#}", record.live.name));
                }
                false
            }
            _ => false,
        }
    }

    /// Looks at the riff of each lead each [`AGAIN_EVERY`], and
    /// [`TURN_SETTLE`] after the end of a turn of a lead, from now until the
    /// daemon stops ([`Daemon::leads_again`], [`Daemon::turn_ended`]).
    pub fn leads_again_every(self: &Arc<Self>) {
        let daemon = self.clone();
        tokio::spawn(async move {
            loop {
                for line in daemon.leads_again().await {
                    println!("riff daemon: {line}");
                }
                tokio::select! {
                    () = tokio::time::sleep(AGAIN_EVERY) => {}
                    () = daemon.again_now.notified() => {}
                }
            }
        });
    }

    /// The turn of the session of `record` ended: its `Stop` hook ran
    /// `riff relay idle` (01M6WBX2FQEHW92Y1A5HM4H8BM). For the lead, the
    /// daemon keeps the end ([`crate::lead::end_turn`]), and the next look
    /// of [`Daemon::leads_again_every`] comes [`TURN_SETTLE`] later. So an
    /// old lead starts again on the new riff at the first end of its turn.
    /// The end of a turn of a worker changes nothing.
    pub fn turn_ended(&self, record: &Record) -> Result<()> {
        if !record.terminal {
            return Ok(());
        }
        crate::lead::end_turn(&record.folder)?;
        let again = self.again_now.clone();
        tokio::spawn(async move {
            tokio::time::sleep(TURN_SETTLE).await;
            again.notify_one();
        });
        Ok(())
    }

    /// Starts the lead of `record` again: the same session and Claude
    /// folder, a new clone at the same path in the new container
    /// (01M7EY51EMJ6ZEGNW7H852PEGR), `claude --resume` of its conversation,
    /// and the bind of the riff of this daemon (01M5TC2919TB9XPF42YFNJBP79).
    ///
    /// ```mermaid
    /// sequenceDiagram
    ///     participant D as riff daemon
    ///     participant C as lead container
    ///     participant S as riff-server
    ///     D->>D: the start: host facts, image, relay, spec
    ///     D->>D: started-again in the folder of the lead
    ///     D->>C: podman stop
    ///     Note over D,S: the lead keeps its session: no leave
    ///     D->>C: podman run: claude --resume ID
    ///     D->>D: started-again: started
    ///     D->>S: chat: the lead started again
    /// ```
    ///
    /// All that can fail comes before the stop: the main clone, the facts
    /// of the host, the image, the relay. A fault there leaves the lead on the old riff. The
    /// person hears of it one time, and the daemon tries again at the next
    /// look ([`text::lead_again_waits`]). After the stop, a start that
    /// fails three times ends the lead: the daemon ends its session, and
    /// the person starts it ([`text::lead_again_failed`]). It gives the
    /// line for the person, or `None` when the lead ended on its own.
    ///
    /// The file [`crate::lead::AGAIN`] in the folder of the lead tells an
    /// attached terminal of the person that the lead starts again on the riff
    /// of this daemon, and when the new container runs
    /// ([`crate::lead::attach`], 01M6XTS7V47RFX1G37FRGRBWCY). A start
    /// that fails removes it.
    async fn lead_again(self: &Arc<Self>, record: Record) -> Option<String> {
        let name = record.live.name.clone();
        let owned = self.lock().get(&name).cloned()?;
        let start = match self.lead_start(&record, LeadCause::Update).await {
            Ok(start) => start,
            Err(e) => return self.lead_waits(&record, &e).await,
        };
        println!("{}", text::daemon_stops_lead(&name));
        let mut again = crate::lead::Again {
            riff: format!("v{}", Build::this().version),
            at_ms: now_ms(),
            started: false,
        };
        if let Err(e) = again.write(&record.folder) {
            eprintln!("riff daemon: {e:#}");
        }
        owned
            .renewing
            .store(true, std::sync::atomic::Ordering::SeqCst);
        if let Err(e) = self.runtime.stop(&name).await {
            owned
                .renewing
                .store(false, std::sync::atomic::Ordering::SeqCst);
            crate::lead::Again::clear(&record.folder);
            return self.lead_waits(&record, &e).await;
        }
        // A lead that this daemon took up has no end of its own: it looks.
        owned.look.notify_one();
        // The task of the old container closes it: its socket, its record.
        for _ in 0..300 {
            if !self.lock().contains_key(&name) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        let mut why = String::new();
        for attempt in 0..LEAD_STARTS {
            if attempt > 0 {
                tokio::time::sleep(LEAD_START_WAIT).await;
            }
            match self.lead_launch(start.clone()).await {
                Ok(()) => {
                    again.started = true;
                    if let Err(e) = again.write(&record.folder) {
                        eprintln!("riff daemon: {e:#}");
                    }
                    // The next update can fail on its own: the person hears of it.
                    self.again_told
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .remove(&record.live.session);
                    let line = text::lead_started_again(&name);
                    self.world.bot(&record, BotFact::LeadStarted).await;
                    return Some(line);
                }
                Err(e) => why = e,
            }
        }
        crate::lead::Again::clear(&record.folder);
        self.world.leave(&record).await;
        let line = text::lead_again_failed(&name, &why);
        self.world.bot(&record, BotFact::LeadFailed).await;
        Some(line)
    }

    /// The [`Start`] of the lead of `record` on the riff of this daemon,
    /// with all that can fail checked before the stop: the main clone, the
    /// facts of the host, the spec, the relay and the image. The main clone
    /// comes from the records of the daemon: that of the wave of the
    /// repository. A host that runs no wave of it keeps the lead going all
    /// the same: the main clone is the one that the daemon serves for the
    /// repository (01M6QB89JJEM9Z1V3RVZYHKYT0, 01M7EAZ9N9DY7JPXZP1V8JY01E,
    /// [`crate::lead::main_of`]). `cause` is what starts the lead again
    /// (#2099).
    async fn lead_start(&self, record: &Record, cause: LeadCause) -> Result<Start> {
        let repo = record.me.place().repo_text();
        let main = crate::lead::main_of(&self.dir, &repo)?;
        let mut start = self.world.lead_again(main.as_deref(), record).await?;
        start.cause = Some(cause);
        self.check(&start.spec)?;
        self.check_relay()?;
        self.have_image(&start.spec.image, |_| {}).await?;
        Ok(start)
    }

    /// Starts the container of `start`, a lead, and waits until it runs.
    /// The lead goes on in the task that [`Daemon::launch`] runs.
    async fn lead_launch(self: &Arc<Self>, start: Start) -> Result<(), String> {
        let (out, mut said) = Out::keep();
        let daemon = self.clone();
        tokio::spawn(async move { daemon.launch(start, None, None, None, &out).await });
        loop {
            match said.recv().await {
                Some(Say::Done) => return Ok(()),
                Some(Say::Failed { error }) => return Err(error),
                Some(_) => {}
                None => return Err(text::DAEMON_GONE.to_owned()),
            }
        }
    }

    /// The lead of `record` has no container (#1791,
    /// 01M77PTJN73R68Z2SRQP0F6V9T): it ended by itself,
    /// for example with `/exit` or a crash, or a reboot ended it. A lead
    /// starts again with `claude --resume`, as the same session, so it
    /// stays the lead of its project, while its session holds the claim
    /// lead or nobody holds it ([`World::lead_holder`]). Its session ends
    /// instead, and the host loses the part lead, when another session
    /// holds the claim, when the lead ended `short` after its start
    /// ([`LEAD_SHORT`]), or when the start fails [`LEAD_STARTS`] times. Then
    /// a host of the project starts a new lead ([`crate::lead_host`]). The
    /// end soon after the start and the 3 failed starts are faults (#2032):
    /// the lead loop of this host waits before its next start
    /// ([`crate::lead_host::Faults`]). The start again holds the lock of
    /// the starts of the lead ([`crate::lead::start_lock`]), and starts
    /// nothing when another start on this host made a new lead first. The
    /// start again has the cause `cause` (#2099): the start of the daemon,
    /// or a fault. It gives the line of the log.
    ///
    /// A start again that fails on a locked keyring, for example at the
    /// start of the daemon after a login with a security key, is no fault,
    /// and the session does not end (#2098, 01M7BN2EPE81NEN3YZ78VSSG3W).
    /// The daemon tries again each [`Daemon::retry_every`]: the first try
    /// after the unlock starts the lead with `claude --resume`. In the
    /// wait, the session is the lead of this host
    /// ([`Daemon::lead_session`]), so the lead loop of this host claims the
    /// lead for it, and starts no new lead ([`crate::lead_host`]).
    ///
    /// ```mermaid
    /// flowchart TD
    ///     E["the lead has no container"] --> H{"the claim lead"}
    ///     H -- "another session" --> L["its session ends"]
    ///     H -- "this lead, or free" --> S{"ended less than a minute<br/>after its start?"}
    ///     S -- yes --> F["a fault: this host<br/>waits before its next start"]
    ///     S -- no --> K{"under the lock: another<br/>start made a new lead?"}
    ///     K -- yes --> L
    ///     K -- no --> A["claude --resume, the same session"]
    ///     A -- "the keyring is locked" --> W["keep the session,<br/>try again in 30 s"]
    ///     W --> H
    ///     A -- "3 starts fail" --> F
    ///     F --> L
    ///     L --> N["a host of the project<br/>starts a new lead"]
    /// ```
    ///
    /// The session is the lead of this host from the call on, before the
    /// first poll of the future. The future has a type of its own: the
    /// start again runs [`Daemon::watch`], which can call it again.
    fn lead_back(
        self: &Arc<Self>,
        record: Record,
        short: bool,
        cause: LeadCause,
    ) -> crate::wave::BoxFuture<'static, String> {
        let daemon = self.clone();
        let repo = record.me.place().repo_text();
        self.backs_lock()
            .insert(repo.clone(), record.live.session.clone());
        Box::pin(async move {
            let line = daemon.lead_back_now(record, short, cause).await;
            daemon.backs_lock().remove(&repo);
            line
        })
    }

    /// [`Daemon::lead_back`] itself.
    async fn lead_back_now(
        self: &Arc<Self>,
        record: Record,
        short: bool,
        cause: LeadCause,
    ) -> String {
        let name = record.live.name.clone();
        let repo = record.me.place().repo_text();
        let mut locked = false;
        let (why, fault) = loop {
            let other = match self.world.lead_holder(&record).await {
                Ok(Some(lead)) if lead.who().session() != Some(record.live.session.as_str()) => {
                    Some(lead)
                }
                _ => None,
            };
            if let Some(lead) = other {
                break (text::lead_lost(&name, &lead), None);
            }
            if short {
                break (text::lead_ended_soon(&name), Some(LeadFault::EndedSoon));
            }
            match self.lead_back_start(&record, cause.clone()).await {
                Ok(None) => return text::lead_back(&name),
                Ok(Some(why)) => break (why, None),
                // The unlock ends the fault: the lead keeps its session (#2098).
                Err(e) if crate::run::keyring_locked(&e) => {
                    if !std::mem::replace(&mut locked, true) {
                        let why = format!("{e:#}");
                        println!("{}", text::lead_back_locked(&name, &why, self.retry_every));
                    }
                    tokio::time::sleep(self.retry_every).await;
                }
                Err(e) => {
                    let why = text::lead_back_failed(&name, &format!("{e:#}"));
                    break (why, Some(LeadFault::Start));
                }
            }
        };
        // The fault comes before the end of the session: the end frees the
        // claim lead, and the lead loop of this host must wait (#2032).
        let why = match fault {
            Some(fault) => {
                let wait = self.faults.fault(&repo, fault, tokio::time::Instant::now());
                format!("{why} {}", text::lead_start_waits(wait))
            }
            None => why,
        };
        self.world.leave(&record).await;
        // The new lead of another start keeps the part lead of the host.
        if !self.records().iter().any(|r| r.live.name == name) {
            self.lead_part(&record, false);
        }
        for line in self.retire(&repo) {
            println!("{line}");
        }
        why
    }

    /// The start again of the lead of `record` for [`Daemon::lead_back`],
    /// under the lock of the starts of the lead (#2032,
    /// [`crate::lead::start_lock`]), with up to [`LEAD_STARTS`] tries.
    /// `None` when the lead runs again, and the line of the log when
    /// another start on this host made a new lead first: then it starts
    /// nothing. The error is why the start failed: a locked keyring keeps
    /// its type ([`crate::run::keyring_locked`]). `cause` is what starts
    /// the lead again (#2099).
    async fn lead_back_start(
        self: &Arc<Self>,
        record: &Record,
        cause: LeadCause,
    ) -> Result<Option<String>> {
        let name = &record.live.name;
        let repo = record.me.place().repo_text();
        let waits = || println!("riff daemon: {}", text::lead_start_waits_lock(&repo));
        let _lock = crate::lead::start_lock(&record.folder, waits).await?;
        if self.lock().contains_key(name) {
            return Ok(Some(text::lead_started_by_other(name)));
        }
        let start = self.lead_start(record, cause).await?;
        let mut why = String::new();
        for attempt in 0..LEAD_STARTS {
            if attempt > 0 {
                tokio::time::sleep(LEAD_START_WAIT).await;
            }
            match self.lead_launch(start.clone()).await {
                Ok(()) => return Ok(None),
                Err(e) => why = e,
            }
        }
        Err(anyhow::Error::msg(why))
    }

    /// The lead of `record` cannot start again now, for `why`: it runs the
    /// old riff on. The person hears of it one time for each lead, in a
    /// line of riff-bot; the next look tries again. The line of the log of
    /// the daemon has the cause, and the line of riff-bot names it only for
    /// a clone with no main clone ([`crate::lead::NoMain`],
    /// 01M6QB89JJEM9Z1V3RVZYHKYT0). It gives the line of the log the first
    /// time.
    async fn lead_waits(&self, record: &Record, why: &anyhow::Error) -> Option<String> {
        let first = self
            .again_told
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(record.live.session.clone());
        if !first {
            return None;
        }
        let fact = match why.downcast_ref::<crate::lead::NoMain>() {
            Some(_) => BotFact::LeadNoMain,
            None => BotFact::LeadWaits,
        };
        self.world.bot(record, fact).await;
        Some(text::lead_again_waits(
            &record.live.name,
            &format!("{why:#}"),
        ))
    }

    /// Looks at the watches each `every`, until the daemon
    /// stops ([`crate::watches`], 01M5RGD0RTXYA7FF5K1TH72MGX). When the
    /// watch of a wave is the only watch, it looks less often
    /// ([`crate::watches::Watches::pause`]). A look that
    /// fails shows its fault on stderr one time until the fault changes.
    /// A test stops the loop with the task that it gives.
    pub fn watch_every(self: &Arc<Self>, every: Duration) -> JoinHandle<()> {
        let daemon = self.clone();
        tokio::spawn(async move {
            let watches = crate::watches::Watches::new(&daemon.dir);
            let mut last_error = None;
            loop {
                let riffs = daemon.riffs_for(&watches).await;
                let slow = match watches.look_all(&daemon.lookout, now_ms(), &riffs).await {
                    Ok(slow) => {
                        last_error = None;
                        slow
                    }
                    Err(e) => {
                        let e = format!("{e:#}");
                        if last_error.as_ref() != Some(&e) {
                            eprintln!("riff daemon: watches: {e}");
                        }
                        last_error = Some(e);
                        false
                    }
                };
                watches.pause(every, slow).await;
            }
        })
    }

    /// What this daemon and its leads run, for the message of a deploy that
    /// passed ([`crate::watches::Riffs`], 01M6WBX2G1PX11D89HNBAZ6MCM). It
    /// asks the runtime about each lead only while a watch of a deploy
    /// stands; else it gives the default.
    pub async fn riffs_for(&self, watches: &crate::watches::Watches) -> crate::watches::Riffs {
        let deploys = watches.read().is_ok_and(|all| {
            all.iter()
                .any(|w| matches!(w.op, crate::watches::Op::Deploy { .. }))
        });
        if !deploys {
            return crate::watches::Riffs::default();
        }
        let mut leads = BTreeMap::new();
        for record in self.records().into_iter().filter(|r| r.terminal) {
            let old = crate::lead::old(&self.runtime, &record.live.name).await;
            leads.insert(record.me.place().repo_text(), old);
        }
        crate::watches::Riffs {
            daemon: Build::this().semver(),
            replaced: (self.own_replaced)(),
            auto: (self.auto)(),
            leads,
            hosts: BTreeMap::new(),
            served: None,
        }
    }

    /// Registers the watch of `op` for the repository of the session of
    /// `record` ([`ServerCall::Watch`]).
    pub(crate) fn watch_op(&self, record: &Record, op: crate::watches::Op) -> Result<Value> {
        let repo = record.me.place().repo_text();
        let registered = crate::watches::Watches::new(&self.dir).register(&repo, op, now_ms())?;
        Ok(serde_json::to_value(registered)?)
    }

    /// Waits until a session ends, or a job of a wave ends.
    pub(crate) async fn changed(&self) {
        self.changed.notified().await;
    }

    /// Tells the waves and the starts that wait: a session or a job
    /// ended.
    pub(crate) fn tell_changed(&self) {
        self.changed.notify_waiters();
        self.room.wake();
    }

    /// Gives the session of `spec` the MCP servers of the host
    /// (01M57840R2HNXGP9B2ENSKTWD3): [`crate::session_mcp::VAR`] with its
    /// value in `values`, and the secrets of the servers in `secrets`.
    /// When riff cannot read them, it says so, and the session starts
    /// with riff only.
    fn give_mcp(
        &self,
        spec: &mut SessionSpec,
        values: &mut Vec<(String, String)>,
        secrets: &mut Vec<String>,
    ) {
        use crate::session_mcp::VAR;
        let servers = match crate::session_mcp::read(&self.dir) {
            Ok(servers) => servers,
            Err(e) => {
                println!("{}", text::session_mcp_unread(&format!("{e:#}")));
                return;
            }
        };
        spec.env
            .retain(|e| !matches!(e, Env::Host(name) | Env::Value(name, _) if name == VAR));
        values.retain(|(name, _)| name != VAR);
        if servers.is_empty() {
            return;
        }
        secrets.extend(crate::session_mcp::secrets(&servers));
        spec.env.push(Env::Host(VAR.into()));
        values.push((VAR.into(), Value::Object(servers).to_string()));
    }

    /// Gives the session `owned` its token on GitHub before the start of
    /// its container ([`gh_token`], 01M6WPMNXN1BSBEH74TG5DDRTF): the daemon
    /// asks riff-server as the person, writes the token in the folder of
    /// the session, gives the container that folder in `spec` and
    /// `values`, gives each commit the bot as its author
    /// ([`gh_token::author`], 01M6Y6B8VBM3TKC3YHZKSA4PFZ), and renews the
    /// token until the end. No session gets the token of the person
    /// (01M6Z87A04EXTT1FFJSJ1EM6TB). With no token of an App:
    ///
    /// - a worker or a verify gets nothing: the daemon keeps why for the
    ///   repository ([`Daemon::no_start_waits`]), and [`Daemon::launch`]
    ///   starts no container;
    /// - the lead starts with the folder of the token with no token in
    ///   it, and with the fix at the end of its first prompt. The daemon
    ///   says the fix to `riff lead start` (01M6Z87JTXW0Y99X08VHA2SSSR),
    ///   and asks again every [`gh_token::NONE_AGAIN`]
    ///   (01M6YC3T0TXANJH6YMTJZR1HCR).
    ///
    /// With `no_github`, the session of `riff run --no-github` asks for
    /// nothing, and starts with no token (01M6Z87JY83V3KR72E2AG8V8KG). It
    /// gives how the session acts on GitHub. An error starts no container.
    async fn give_github(
        self: &Arc<Self>,
        owned: &Arc<Owned>,
        spec: &mut SessionSpec,
        values: &mut Vec<(String, String)>,
        no_github: bool,
    ) -> Result<gh_token::ActsAs> {
        let record = owned.lock().record.clone();
        let grant = if no_github {
            gh_token::Grant::no_github()
        } else {
            self.world.github_token(&record.server, &record.me).await?
        };
        let repo = record.me.place().repo_text();
        let line = match (&grant.token, &grant.acts) {
            (
                Some(token),
                gh_token::ActsAs::Bot {
                    bot, role, ends, ..
                },
            ) => {
                let dir = gh_token::write(&record.folder, bot, token)?;
                gh_token::give(spec, values, &dir);
                // The bot is the author of each commit (01M6Y6B8VBM3TKC3YHZKSA4PFZ).
                let (name, email) = gh_token::author(bot, grant.bot_id);
                gh_token::give_author(spec, &name, &email);
                if record.terminal {
                    self.no_tokens_lock().remove(&repo);
                } else {
                    self.no_starts_lock().remove(&repo);
                }
                text::daemon_gh_token(&owned.name, bot, *role, ends)
            }
            (None, gh_token::ActsAs::Bot { .. }) => bail!("{}", text::GH_TOKEN_NONE),
            (_, gh_token::ActsAs::NoToken { why }) if !record.terminal => {
                self.no_start(&repo, why);
                println!(
                    "riff daemon: {}",
                    text::daemon_gh_no_start(&owned.name, why)
                );
                return Ok(grant.acts);
            }
            (_, gh_token::ActsAs::NoToken { why }) => {
                let dir = gh_token::write_none(&record.folder)?;
                gh_token::give(spec, values, &dir);
                crate::lead::tell_no_github(spec, why);
                Owned::say_line(&mut owned.lock(), text::daemon_gh_none_status(&repo, why));
                self.no_tokens_lock().insert(repo, why.clone());
                text::daemon_gh_none(&owned.name, why)
            }
            (_, gh_token::ActsAs::NoGitHub) => {
                let dir = gh_token::write_none(&record.folder)?;
                gh_token::give(spec, values, &dir);
                text::daemon_gh_none(&owned.name, text::GH_RUN_NO_GITHUB)
            }
        };
        println!("{line}");
        {
            let mut state = owned.lock();
            state.gh_token = grant.token.clone();
            state.record.github = Some(grant.acts.clone());
            owned.save(&state)?;
        }
        if grant.token.is_some() || matches!(grant.acts, gh_token::ActsAs::NoToken { .. }) {
            self.renew_github(owned);
        }
        Ok(grant.acts)
    }

    /// Keeps why the last worker or verify of `repo` got no token of a
    /// GitHub App (01M6Z87A04EXTT1FFJSJ1EM6TB). A new why is one that the
    /// lead has not heard.
    fn no_start(&self, repo: &str, why: &str) {
        let mut no_starts = self.no_starts_lock();
        let told = no_starts
            .get(repo)
            .is_some_and(|old| old.told && old.why == why);
        no_starts.insert(
            repo.to_owned(),
            NoStart {
                why: why.to_owned(),
                at: std::time::Instant::now(),
                told,
            },
        );
    }

    /// Why the workers of `repo` get no token of a GitHub App, while the
    /// wave waits: for [`gh_token::NONE_AGAIN`] after the last one that
    /// got none. Then the wave starts one item again
    /// (01M6Z87A04EXTT1FFJSJ1EM6TB).
    pub(crate) fn no_start_waits(&self, repo: &str) -> Option<String> {
        let no_starts = self.no_starts_lock();
        let no_start = no_starts.get(repo)?;
        (no_start.at.elapsed() < gh_token::NONE_AGAIN).then(|| no_start.why.clone())
    }

    /// Why the workers of `repo` get no token of a GitHub App, when the
    /// lead has not heard it yet: then the lead has heard it.
    pub(crate) fn no_start_untold(&self, repo: &str) -> Option<String> {
        let mut no_starts = self.no_starts_lock();
        let no_start = no_starts.get_mut(repo).filter(|n| !n.told)?;
        no_start.told = true;
        Some(no_start.why.clone())
    }

    /// Makes the last worker of `repo` with no token of an App `by` older,
    /// for a test of the wait of the wave.
    #[cfg(test)]
    pub(crate) fn age_no_start(&self, repo: &str, by: Duration) {
        if let Some(no_start) = self.no_starts_lock().get_mut(repo) {
            no_start.at = no_start
                .at
                .checked_sub(by)
                .expect("the clock runs long enough");
        }
    }

    /// The repositories where no worker and no verify starts, for want of
    /// a token of a GitHub App.
    fn no_starts_lock(&self) -> MutexGuard<'_, BTreeMap<String, NoStart>> {
        self.no_starts
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// The repositories whose lead has no token on GitHub at all.
    fn no_tokens_lock(&self) -> MutexGuard<'_, BTreeMap<String, String>> {
        self.no_tokens
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn backs_lock(&self) -> MutexGuard<'_, BTreeMap<String, String>> {
        self.backs.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Renews the token of the session `owned` on GitHub
    /// [`gh_token::RENEW_BEFORE`] before each end, until the end of the
    /// session (01M6WPMNXN1BSBEH74TG5DDRTF). A fault keeps the token, and
    /// asks again after [`gh_token::RETRY`]. Two renewals are at least
    /// [`gh_token::RETRY`] apart. A session with no token at all asks
    /// again every [`gh_token::NONE_AGAIN`] (01M6YC3T0TXANJH6YMTJZR1HCR).
    /// A session of `riff run --no-github` renews nothing
    /// (01M6Z87JY83V3KR72E2AG8V8KG). A renew of the install of the token
    /// asks at once ([`Daemon::renew_install`], 01M74MB99RT6B9MKSBMSVD4JRG): the daemon
    /// follows the renews of the riff-server of the session.
    fn renew_github(self: &Arc<Self>, owned: &Arc<Owned>) {
        let (first, record) = {
            let state = owned.lock();
            let first = match &state.record.github {
                Some(gh_token::ActsAs::Bot { ends, .. }) => {
                    gh_token::renew_in(ends, gh_token::now_secs())
                }
                Some(gh_token::ActsAs::NoToken { .. }) => gh_token::NONE_AGAIN,
                Some(gh_token::ActsAs::NoGitHub) | None => return,
            };
            (first, state.record.clone())
        };
        self.follow_renews(&record.server, record.me.place());
        let (daemon, session) = (self.clone(), owned.clone());
        let task = tokio::spawn(async move {
            let mut wait = first;
            loop {
                tokio::select! {
                    () = tokio::time::sleep(wait) => {}
                    () = session.renew_now.notified() => {}
                }
                wait = match daemon.renew_once(&session).await {
                    Ok(Some(next)) => next.max(gh_token::RETRY),
                    Ok(None) => return,
                    Err(e) => {
                        let line = text::daemon_gh_renew_failed(&session.name, &format!("{e:#}"));
                        println!("{line}");
                        gh_token::RETRY
                    }
                };
            }
        });
        let old = owned
            .renewal
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .replace(task);
        if let Some(old) = old {
            old.abort();
        }
    }

    /// Follows the renews of the tokens on GitHub of the riff-server
    /// `server`, as the person at `place`, one time for each riff-server
    /// (01M74MB99RT6B9MKSBMSVD4JRG, [`World::github_renews`]). Each renew goes to
    /// [`Daemon::renew_install`]. The task ends with the daemon.
    pub(crate) fn follow_renews(self: &Arc<Self>, server: &str, place: &Place) {
        let new = self
            .renews
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(server.to_owned());
        if !new {
            return;
        }
        let daemon = Arc::downgrade(self);
        let (world, server, place) = (self.world.clone(), server.to_owned(), place.clone());
        tokio::spawn(async move {
            let (to, mut renews) = mpsc::unbounded_channel();
            let follow = world.github_renews(&server, &place, to);
            tokio::pin!(follow);
            loop {
                let renew = tokio::select! {
                    () = &mut follow => return,
                    renew = renews.recv() => match renew {
                        Some(renew) => renew,
                        None => return,
                    },
                };
                let Some(daemon) = daemon.upgrade() else {
                    return;
                };
                daemon.renew_install(&server, renew.installation);
            }
        });
    }

    /// The install `installation` of the riff-server `server` has new
    /// rights (01M74MB99RT6B9MKSBMSVD4JRG): each session with a token of it asks for a new
    /// token now, the lead too, and each write of the daemon with a token
    /// of it asks for a new one. A session of another install keeps its
    /// token.
    pub(crate) fn renew_install(&self, server: &str, installation: u64) {
        let owned: Vec<Arc<Owned>> = self.lock().values().cloned().collect();
        let mut containers = Vec::new();
        for owned in owned {
            let of_install = {
                let state = owned.lock();
                let record = &state.record;
                !state.ended
                    && record.server == server
                    && record
                        .github
                        .as_ref()
                        .is_some_and(|acts| acts.of_install(installation))
            };
            if of_install {
                owned.renew_now.notify_one();
                containers.push(owned.name.clone());
            }
        }
        let repos = match self.world.writes() {
            Some(writes) => writes.forget(server, installation),
            None => Vec::new(),
        };
        println!(
            "riff daemon: {}",
            text::daemon_gh_renew(installation, &containers, &repos)
        );
    }

    /// Asks riff-server for a new token of the session `owned`, and writes
    /// it in the folder of the session in place of the old one, which
    /// ends by itself. It gives the wait until the next ask, or `None`
    /// after the end of the session: then it revokes the new token. An
    /// answer with no token (01M6YC3T0TXANJH6YMTJZR1HCR,
    /// 01M6Z87A04EXTT1FFJSJ1EM6TB) takes the token out of the folder and
    /// revokes it: the session then has no token on GitHub, never the
    /// token of the person, and the daemon asks again after
    /// [`gh_token::NONE_AGAIN`].
    async fn renew_once(&self, owned: &Owned) -> Result<Option<Duration>> {
        let record = owned.lock().record.clone();
        let grant = self.world.github_token(&record.server, &record.me).await?;
        if let gh_token::ActsAs::NoToken { why } = &grant.acts {
            gh_token::write_none(&record.folder)?;
            let old = {
                let mut state = owned.lock();
                let old = state.gh_token.take();
                if !state.ended {
                    state.record.github = Some(grant.acts.clone());
                    owned.save(&state)?;
                }
                old
            };
            if let Some(old) = old {
                self.revoke_github(&owned.name, &record, old);
            }
            let repo = record.me.place().repo_text();
            if record.terminal {
                self.no_tokens_lock().insert(repo, why.clone());
            } else {
                self.no_start(&repo, why);
            }
            println!("riff daemon: {}", text::daemon_gh_none(&owned.name, why));
            return Ok(Some(gh_token::NONE_AGAIN));
        }
        let (
            Some(token),
            gh_token::ActsAs::Bot {
                bot, role, ends, ..
            },
        ) = (&grant.token, &grant.acts)
        else {
            bail!("{}", gh_token::why_none(&grant.acts));
        };
        gh_token::write(&record.folder, bot, token)?;
        // The end of the session takes the token from the state after it
        // set `ended`: a token that comes after it is revoked here.
        let ended = {
            let mut state = owned.lock();
            if !state.ended {
                state.gh_token = Some(token.clone());
                state.record.github = Some(grant.acts.clone());
                owned.save(&state)?;
            }
            state.ended
        };
        if ended {
            gh_token::remove(&record.folder);
            self.revoke_github(&owned.name, &record, token.clone());
            return Ok(None);
        }
        let repo = record.me.place().repo_text();
        if record.terminal {
            self.no_tokens_lock().remove(&repo);
        } else {
            self.no_starts_lock().remove(&repo);
        }
        println!("{}", text::daemon_gh_token(&owned.name, bot, *role, ends));
        Ok(Some(gh_token::renew_in(ends, gh_token::now_secs())))
    }

    /// Revokes the token `token` of the session of `record` in the
    /// container `name` on GitHub, in the background. A fault is a line of
    /// the daemon: the token ends by itself within the hour.
    fn revoke_github(&self, name: &str, record: &Record, token: Zeroizing<String>) {
        let (world, repo, name) = (
            self.world.clone(),
            record.me.place().repo_text(),
            name.to_owned(),
        );
        tokio::spawn(async move {
            if let Err(e) = world.revoke_token(&repo, &token).await {
                println!(
                    "{}",
                    text::daemon_gh_revoke_failed(&name, &format!("{e:#}"))
                );
            }
        });
    }

    /// Asks the runtime for the digest of the image that the container of
    /// each session runs, for each session that has none yet
    /// (01M5TKPG5WZ1T58FNAMZNP6CJ5). A container that the runtime cannot
    /// say yet gets the question again at the next status.
    async fn digests(&self) {
        let owned: Vec<Arc<Owned>> = self.lock().values().cloned().collect();
        for owned in owned {
            let name = {
                let state = owned.lock();
                let live = &state.record.live;
                if state.ended || !live.digest.is_empty() {
                    continue;
                }
                live.name.clone()
            };
            // A runtime that hangs must not hold the status.
            let ask = tokio::time::timeout(DIGEST_LIMIT, self.runtime.digest(&name));
            if let Ok(Ok(digest)) = ask.await {
                owned.lock().record.live.digest = riff_client::daemons::short(&digest);
            }
        }
    }

    /// The state of the daemon.
    pub async fn status(&self) -> Status {
        self.digests().await;
        let dir = self.dir.clone();
        let claude_token = tokio::task::spawn_blocking(move || crate::claude_token::state(&dir))
            .await
            .unwrap_or_default();
        // Before the struct: its `sessions` holds the lock of the sessions.
        let lost = self.lost_shown();
        let parts = parts::shown(&self.dir);
        let workers: Vec<(String, String)> = self
            .records()
            .into_iter()
            .filter(|r| !r.terminal)
            .map(|r| (r.me.place().repo_text(), r.live.name))
            .collect();
        let leaving = parts::leaving(
            &parts,
            workers
                .iter()
                .map(|(repo, name)| (repo.as_str(), name.as_str())),
        );
        let (watches, complete, releases) = self.watches_shown();
        Status {
            pid: std::process::id(),
            build: Build::this().to_string(),
            since_ms: self.since_ms,
            dir: self.dir.clone(),
            sessions: self
                .lock()
                .values()
                .map(|owned| owned.lock().live())
                .collect(),
            limit: Some(self.room.limit()),
            waiting: self.room.waiting(),
            waves: self.waves_shown(),
            parts,
            leaving,
            jobs: self
                .waves_lock()
                .values()
                .map(|running| {
                    running
                        .taken
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .len()
                })
                .sum(),
            test: release_test::running(),
            mcp: crate::session_mcp::read(&self.dir)
                .map(|servers| crate::session_mcp::names(&servers))
                .unwrap_or_default(),
            claude_token,
            watches,
            complete,
            releases,
            lost,
            github: {
                let now = now_ms();
                let mut shown = ghcalls::Calls::global()
                    .shown_with(now, ghcalls::Tally::in_folder(&self.dir).read(now));
                shown.own_gh = self.own_gh_images();
                shown
            },
            no_starts: self
                .no_starts_lock()
                .iter()
                .map(|(repo, no_start)| NoTokenShown {
                    repo: repo.clone(),
                    why: no_start.why.clone(),
                })
                .collect(),
            no_tokens: self
                .no_tokens_lock()
                .iter()
                .map(|(repo, why)| NoTokenShown {
                    repo: repo.clone(),
                    why: why.clone(),
                })
                .collect(),
            writes: self
                .world
                .writes()
                .map(gh_token::Writes::shown)
                .unwrap_or_default(),
            unserved: self.starts.shown(),
            sends: self.sends.shown(),
            events: {
                let now = now_ms();
                let told = self.told.lock().unwrap_or_else(PoisonError::into_inner);
                told.values().filter_map(|t| t.shown(now)).collect()
            },
            volumes: self
                .volumes_unread
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone(),
            disk: self.room.space(),
        }
    }

    /// The riff processes of this host and of each session container, for
    /// `riff ps` (#1610, [`crate::ps`]). The daemon reads the processes of
    /// the host ([`crate::platform::processes`]), asks the
    /// runtime for the processes of each container, and puts on each
    /// process the calls of `gh` that it made in the last hour. A container
    /// whose processes the runtime cannot give shows why.
    pub async fn ps(&self) -> crate::ps::Ps {
        self.ps_of(crate::platform::processes).await
    }

    /// [`Daemon::ps`] with the processes of the host from `processes`.
    pub async fn ps_of(
        &self,
        processes: impl FnOnce() -> Vec<crate::platform::Process> + Send + 'static,
    ) -> crate::ps::Ps {
        self.ps_within(processes, PROCESSES_WAIT).await
    }

    /// [`Daemon::ps_of`] that waits for the processes of one container at
    /// most `wait`. It asks for the processes of all the containers at the
    /// same time, so the answer comes in about `wait`, also when each list
    /// hangs (#1923, 01M7AZENRZY9YGYVJ6FYYZ1TKK).
    async fn ps_within(
        &self,
        processes: impl FnOnce() -> Vec<crate::platform::Process> + Send + 'static,
        wait: Duration,
    ) -> crate::ps::Ps {
        let now = now_ms();
        let daemon = std::process::id();
        let dir = self.dir.clone();
        let (mut host, calls) = tokio::task::spawn_blocking(move || {
            let host = crate::ps::host(&processes(), daemon);
            let mut calls = ghcalls::Calls::global().recent(now);
            calls.extend(ghcalls::Tally::in_folder(&dir).read(now));
            (host, calls)
        })
        .await
        .unwrap_or_default();
        crate::ps::count_calls(&mut host, "", &calls, now);
        let mut records = self.records();
        records.sort_by(|a, b| a.live.name.cmp(&b.live.name));
        let lists = records
            .iter()
            .map(|record| tokio::time::timeout(wait, self.runtime.processes(&record.live.name)));
        let lists = futures::future::join_all(lists).await;
        let mut containers = Vec::new();
        for (record, listed) in records.into_iter().zip(lists) {
            let live = record.live;
            let (mut procs, error) = match listed {
                Ok(Ok(procs)) => (procs, None),
                Ok(Err(e)) => (Vec::new(), Some(format!("{e:#}"))),
                Err(_) => (Vec::new(), Some(text::ps_silent(wait))),
            };
            crate::ps::count_calls(&mut procs, &live.name, &calls, now);
            containers.push(crate::ps::Container {
                kind: crate::ps::Kind::of(&live.item, live.lead),
                name: live.name,
                item: live.item,
                session: live.session,
                procs,
                error,
            });
        }
        crate::ps::Ps {
            daemon,
            host,
            containers,
        }
    }

    /// The leads that run with no network ([`Daemon::lost_network`]).
    fn lost_shown(&self) -> Vec<LostShown> {
        let lost = self.lost.lock().unwrap_or_else(PoisonError::into_inner);
        self.records()
            .into_iter()
            .filter(|r| r.terminal && lost.contains(&r.live.session))
            .map(|r| LostShown {
                repo: r.me.place().repo_text(),
                name: r.live.name,
            })
            .collect()
    }

    /// The watches in the file, but the watch of a wave: a wave shows in
    /// [`Status::waves`]. With them, the complete wave that each watch of a
    /// wave saw ([`Status::complete`]), and the release of each watch of a
    /// wave at its step ([`Status::releases`]).
    fn watches_shown(
        &self,
    ) -> (
        Vec<WatchShown>,
        Vec<riff_client::daemons::Complete>,
        Vec<riff_client::daemons::Release>,
    ) {
        let all = crate::watches::Watches::new(&self.dir).read();
        let (waves, others): (Vec<_>, Vec<_>) = all
            .unwrap_or_default()
            .into_iter()
            .partition(|w| w.op == crate::watches::Op::Wave);
        let shown = others
            .into_iter()
            .map(|w| WatchShown {
                what: w.op.what(),
                release: w.release(),
                repo: w.repo,
                since_ms: w.since_ms,
            })
            .collect();
        let releases = waves.iter().filter_map(|w| w.release()).collect();
        let complete = waves.into_iter().filter_map(|w| w.seen.complete).collect();
        (shown, complete, releases)
    }

    /// Tells each lead on this host that the daemon starts again on a new
    /// riff, with one note for each lead (01M5SNV7H3739PXW73H14XM4B8). It
    /// gives a line for each lead that it told.
    pub async fn tell_leads_restart(&self) -> Vec<String> {
        tell_leads_restart(&self.world, &self.records()).await
    }

    /// Asks for a new start of the daemon with `restart` when it runs an
    /// old riff (`old`) and is idle ([`Status::busy`] is 0,
    /// 01M517BTP6BAGTRBYWPX9GPVE0). It looks at the end of each session
    /// and of each job, and each [`OLD_LOOK`]. It asks once, then ends.
    pub async fn restart_when_old(
        &self,
        old: impl Fn() -> bool,
        restart: impl FnOnce() -> Result<()>,
    ) {
        loop {
            let changed = self.changed.notified();
            tokio::pin!(changed);
            changed.as_mut().enable();
            if self.status().await.busy() == 0 && old() {
                println!("{}", text::DAEMON_NEW_RIFF);
                for line in self.tell_leads_restart().await {
                    println!("{line}");
                }
                if let Err(e) = restart() {
                    eprintln!(
                        "riff daemon: {}",
                        text::daemon_no_restart(&format!("{e:#}"))
                    );
                }
                return;
            }
            tokio::select! {
                () = &mut changed => {}
                () = tokio::time::sleep(OLD_LOOK) => {}
            }
        }
    }

    /// Each wave that the daemon runs, with what it did last, or the
    /// image that podman cannot pull for it (01M5SMSB3H1E9NXMBDN8ZDJ6CD).
    pub fn waves_shown(&self) -> Vec<WaveShown> {
        self.waves_lock()
            .iter()
            .map(|(repo, running)| {
                let ordered = running
                    .waits
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .clone();
                WaveShown {
                    repo: repo.clone(),
                    // A pull that failed shows until a pull works.
                    word: self.failed_pull(repo).map_or_else(
                        || {
                            running
                                .word
                                .lock()
                                .unwrap_or_else(PoisonError::into_inner)
                                .clone()
                        },
                        |pull| text::wave_pull_word(&pull.image, &pull.reason),
                    ),
                    waits: ordered.waits,
                    stops: ordered.stops,
                    unfollowed: running.followers.shown(),
                }
            })
            .collect()
    }

    /// The verifies and the rebases of the wave of `repo` that wait for
    /// another pull request at the last look of its loop
    /// ([`crate::wave::order`]). None when no wave of `repo` runs.
    pub fn order_waits(&self, repo: &str) -> BTreeMap<u64, u64> {
        self.waves_lock()
            .get(repo)
            .map(|running| {
                running
                    .waits
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .waits
                    .clone()
            })
            .unwrap_or_default()
    }

    fn waves_lock(&self) -> MutexGuard<'_, BTreeMap<String, Running>> {
        self.waves.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Runs the wave `wave`: it keeps it in [`crate::wave::WAVES_FILE`],
    /// and starts its loop when it does not run.
    pub fn run_wave(self: &Arc<Self>, wave: Wave) -> Result<()> {
        let mut waves = crate::wave::read_waves(&self.dir)?;
        waves.insert(wave.repo.clone(), wave.clone());
        crate::wave::write_waves(&self.dir, &waves)?;
        self.spawn_wave(wave);
        Ok(())
    }

    /// Starts the loop of `wave`, when it does not run.
    /// A loop that runs with other facts of the wave, for example
    /// another main clone, starts again with the new facts. Its jobs go
    /// on. A loop that runs with the same facts goes on, and the starts
    /// of each item go back to 0 (01M57A7A48A70Y7PTD95A3MBYC).
    ///
    /// The lead loop of the wave ([`crate::lead_host`]) runs only on a host
    /// that claims the lead of the project: not after `riff host join
    /// --no-lead` ([`Daemon::claims_lead`], #1793). A loop that runs with
    /// the same facts starts or ends its lead loop when that choice
    /// changed.
    fn spawn_wave(self: &Arc<Self>, wave: Wave) {
        let leads = self.claims_lead(&wave.repo);
        let mut running = self.waves_lock();
        let taken = match running.get_mut(&wave.repo) {
            Some(old) if old.wave == wave && !old.task.is_finished() => {
                old.starts
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .clear();
                let runs = old.lead.as_ref().is_some_and(|lead| !lead.is_finished());
                if !leads && let Some(lead) = old.lead.take() {
                    lead.abort();
                } else if leads && !runs {
                    let followers = old.followers.clone();
                    let follow = crate::lead_host::follow(self.clone(), wave.clone(), followers);
                    old.lead = Some(tokio::spawn(follow));
                }
                drop(running);
                self.tell_changed();
                return;
            }
            Some(old) => {
                old.abort();
                old.taken.clone()
            }
            None => Arc::new(Mutex::new(std::collections::BTreeSet::new())),
        };
        let starts = crate::wave::Starts::default();
        let word = Arc::new(Mutex::new(text::wave_starts()));
        let waits = crate::wave::Waits::default();
        let followers = crate::followers::Followers::default();
        let task = tokio::spawn(crate::wave::run(
            self.clone(),
            wave.clone(),
            taken.clone(),
            starts.clone(),
            word.clone(),
            waits.clone(),
            followers.clone(),
        ));
        let look = tokio::spawn(crate::wave::watch(self.clone(), wave.clone()));
        let lead = leads.then(|| {
            let follow = crate::lead_host::follow(self.clone(), wave.clone(), followers.clone());
            tokio::spawn(follow)
        });
        running.insert(
            wave.repo.clone(),
            Running {
                wave,
                task,
                look,
                lead,
                taken,
                starts,
                word,
                waits,
                followers,
            },
        );
    }

    /// Starts no new session for the wave of `repo`. The sessions that
    /// run go on. False when the daemon did not run that wave.
    pub fn stop_wave(&self, repo: &str) -> Result<bool> {
        let mut waves = crate::wave::read_waves(&self.dir)?;
        let kept = waves.remove(repo).is_some();
        crate::wave::write_waves(&self.dir, &waves)?;
        let running = self.waves_lock().remove(repo);
        if let Some(running) = &running {
            running.abort();
        }
        Ok(kept || running.is_some())
    }

    /// The first start of the daemon on a riff with parts (#1643,
    /// [`parts::first_start`]): each repository with a wave in
    /// [`crate::wave::WAVES_FILE`] gets the part workers, and each
    /// repository with a lead in the records of the sessions gets the part
    /// lead. So nothing stops. Call it before [`Daemon::recover`]: it reads
    /// the records on disk. It does nothing when the daemon has the parts
    /// already.
    pub fn parts_start(&self) {
        let waves = crate::wave::read_waves(&self.dir).unwrap_or_default();
        let leads = lead_repos(&self.dir);
        let (waves, leads) = (waves.keys(), leads.iter());
        match parts::first_start(
            &self.dir,
            waves.map(String::as_str),
            leads.map(String::as_str),
        ) {
            Ok(true) => println!("{}", text::parts_first(&parts::shown(&self.dir))),
            Ok(false) => {}
            Err(e) => eprintln!("riff daemon: {e:#}"),
        }
    }

    /// Starts the loop of each wave of [`crate::wave::WAVES_FILE`] whose
    /// repository the host gives workers to ([`parts`]). A wave in the file
    /// without the part workers is a join that did not end: the daemon
    /// drops it. Call it after [`Daemon::recover`].
    pub fn run_waves(self: &Arc<Self>) {
        self.parts_start();
        match crate::wave::read_waves(&self.dir) {
            Ok(waves) => {
                for wave in waves.into_values() {
                    if !parts::of(&self.dir, &wave.repo).workers {
                        if let Err(e) = self.stop_wave(&wave.repo) {
                            eprintln!("riff daemon: {e:#}");
                        }
                        continue;
                    }
                    println!("{}", text::wave_runs(&wave.repo));
                    self.spawn_wave(wave);
                }
            }
            Err(e) => eprintln!("riff daemon: {e:#}"),
        }
    }

    /// `riff host join` for `wave` (#1643): the host gets the part workers,
    /// the daemon runs the wave, and serves the repository
    /// ([`Daemon::serve_repo`]). `no_lead` is the choice of the lead of the
    /// host (#1793): `Some(true)` keeps the lead of the project off the
    /// host, `Some(false)` lets the host claim it again, and `None` keeps
    /// the choice. A lead of the project that runs on the host already goes
    /// on: the line for the person, [`text::join_lead_goes_on`], says so,
    /// and names `riff lead restart`.
    pub fn join_repo(self: &Arc<Self>, wave: Wave, no_lead: Option<bool>) -> Result<Vec<String>> {
        let parts = parts::set(&self.dir, &wave.repo, |p| {
            p.workers = true;
            if let Some(no_lead) = no_lead {
                p.no_lead = no_lead;
            }
        })?;
        self.run_wave(wave.clone())?;
        self.serve_repo(&wave)?;
        let runs = self.lead_session(&wave.repo).is_some();
        Ok(match parts.no_lead && runs {
            true => vec![text::join_lead_goes_on(&wave.repo)],
            false => Vec::new(),
        })
    }

    /// True when the daemon of this host claims the lead of `repo`
    /// (#1791): its world runs the lead loops, and the host did not join
    /// with `riff host join --no-lead` (#1793).
    pub(crate) fn claims_lead(&self, repo: &str) -> bool {
        self.world.leads() && !parts::of(&self.dir, repo).no_lead
    }

    /// True when the lead loop of the wave of `repo` runs, for a test.
    #[cfg(test)]
    fn lead_loop_runs(&self, repo: &str) -> bool {
        self.waves_lock()
            .get(repo)
            .and_then(|running| running.lead.as_ref())
            .is_some_and(|lead| !lead.is_finished())
    }

    /// `riff host leave` for `repo` (#1643): the host loses the part workers,
    /// and the daemon starts no new session for the repository. The
    /// sessions that run go on to their end. With `now`, the daemon ends
    /// them, and frees their items ([`Daemon::end_session`]); a job of the
    /// wave that has no container yet gets [`LEAVE_WAIT`] to start one. Last,
    /// it stops serving the repository when the host has no part in it
    /// ([`Daemon::retire`]). It gives a line for each step, and fails when
    /// the host gave no workers and has no session to end.
    pub async fn leave_repo(self: &Arc<Self>, repo: &str, now: bool) -> Result<Vec<String>> {
        let had = parts::of(&self.dir, repo).workers;
        let to_end = now && !self.sessions_of(repo).is_empty();
        if !had && !to_end {
            bail!("{}", text::leave_not_joined(repo));
        }
        let mut lines = Vec::new();
        if had {
            let jobs = self.waves_lock().get(repo).map(|r| r.taken.clone());
            parts::set(&self.dir, repo, |p| p.workers = false)?;
            self.stop_wave(repo)?;
            lines.push(text::leave_stops(repo));
            if now && let Some(jobs) = jobs {
                let until = tokio::time::Instant::now() + LEAVE_WAIT;
                while !jobs
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .is_empty()
                    && tokio::time::Instant::now() < until
                {
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            }
        }
        if now {
            for name in self.sessions_of(repo) {
                match self.end_session(&name).await {
                    Ok(ended) => lines.extend(ended),
                    Err(e) => lines.push(format!("{e:#}")),
                }
            }
        } else {
            let runs = self.sessions_of(repo).len();
            if runs > 0 {
                lines.push(text::leave_goes_on(repo, runs));
            }
        }
        lines.extend(self.retire(repo));
        Ok(lines)
    }

    /// The names of the containers of the sessions of `repo` but the lead.
    fn sessions_of(&self, repo: &str) -> Vec<String> {
        self.records()
            .into_iter()
            .filter(|r| !r.terminal && r.me.place().repo_text() == repo)
            .map(|r| r.live.name)
            .collect()
    }

    /// The lead of `record` runs on this host: the daemon serves its
    /// repository, so `riff who` shows the host and the commands with
    /// `--host` reach it, also when the host gave no workers (#1644). A
    /// repository that the daemon serves already keeps its main clone.
    /// Else the main clone is the one in the records of the daemon: that
    /// of the wave of the repository ([`crate::lead::main_of`],
    /// 01M7EAZ9N9DY7JPXZP1V8JY01E), never one that a file of the clone of
    /// the lead names. A lead with no wave is not served. A fault shows in
    /// the log of the daemon.
    fn serve_lead(&self, record: &Record) {
        let place = record.me.place();
        let repo = place.repo_text();
        if remote::read_served(&self.dir).is_ok_and(|served| served.contains_key(&repo)) {
            return;
        }
        let main = match crate::lead::main_of(&self.dir, &repo) {
            Ok(Some(main)) => main,
            Ok(None) => return,
            Err(e) => return eprintln!("riff daemon: {e:#}"),
        };
        let wave = Wave {
            repo,
            main,
            server: record.server.clone(),
            host: place.host().to_owned(),
        };
        if let Err(e) = self.serve_repo(&wave) {
            eprintln!("riff daemon: {e:#}");
        }
    }

    /// Sets the part lead of the host in the repository of the lead
    /// `record` to `on` (#1643). A fault shows in the log of the daemon.
    fn lead_part(&self, record: &Record, on: bool) {
        let repo = record.me.place().repo_text();
        if let Err(e) = parts::set(&self.dir, &repo, |p| p.lead = on) {
            eprintln!("riff daemon: {e:#}");
        }
    }

    /// [`Daemon::retire`] for each repository that the daemon serves: the
    /// daemon looks again at its start and after each sweep.
    pub fn retire_all(&self) -> Vec<String> {
        let served = remote::read_served(&self.dir).unwrap_or_default();
        served.keys().flat_map(|repo| self.retire(repo)).collect()
    }

    /// When the host has no part in `repo` and no session of it runs, the
    /// daemon stops serving it, and removes the main clone that it made
    /// for it (#1643). It gives a line for each step, and none when the
    /// host has a part, or the daemon does not serve the repository.
    ///
    /// The daemon removes only a main clone in [`remote::CLONES`] of its
    /// own folder, never a clone of a person. Each session clones in its
    /// container, so with no session that runs no clone needs the main
    /// clone (#2139). The task of the session on riff-server ends by
    /// itself at its next look ([`remote::serve`]).
    pub fn retire(&self, repo: &str) -> Vec<String> {
        if !parts::of(&self.dir, repo).none() {
            return Vec::new();
        }
        let served = match remote::read_served(&self.dir) {
            Ok(mut served) => served.remove(repo),
            Err(e) => return vec![format!("{e:#}")],
        };
        let Some(served) = served else {
            return Vec::new();
        };
        let runs = self
            .records()
            .iter()
            .filter(|r| r.me.place().repo_text() == repo)
            .count();
        if runs > 0 {
            return Vec::new();
        }
        let mut lines = Vec::new();
        if let Err(e) = remote::unserve_in_file(&self.dir, repo) {
            return vec![format!("{e:#}")];
        }
        lines.push(text::retire_stops(repo));
        lines.extend(remote::remove_clone(&self.dir, &served.wave));
        lines
    }

    fn lock(&self) -> MutexGuard<'_, BTreeMap<String, Arc<Owned>>> {
        self.live.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn gone_lock(&self) -> MutexGuard<'_, BTreeMap<String, Gone>> {
        self.gone.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Answers each connection of `listener` until `stop` ends. The stop
    /// stops no session (01M4ZDTW00B7N6T9P3MK066KA7).
    pub async fn serve(
        self: Arc<Self>,
        listener: UnixListener,
        stop: impl Future<Output = ()>,
    ) -> Result<()> {
        tokio::pin!(stop);
        loop {
            tokio::select! {
                () = &mut stop => return Ok(()),
                accepted = listener.accept() => match accepted {
                    Ok((conn, _)) => {
                        let daemon = self.clone();
                        tokio::spawn(async move {
                            if let Err(e) = daemon.answer(conn).await {
                                eprintln!("riff daemon: {e:#}");
                            }
                        });
                    }
                    Err(e) => {
                        eprintln!("riff daemon: cannot accept a connection: {e}");
                        // For example no file descriptor is free: wait
                        // a moment, and do not spin.
                        tokio::time::sleep(Duration::from_millis(100)).await;
                    }
                },
            }
        }
    }

    /// Answers one connection.
    async fn answer(self: Arc<Self>, conn: UnixStream) -> Result<()> {
        let (read, write) = conn.into_split();
        let mut lines = BufReader::new(read).lines();
        let (out, written) = writer(write);
        if let Some(first) = lines.next_line().await? {
            match hello(&first) {
                Ok(Ask::Status) => out.say(Say::Status(Box::new(self.status().await))),
                Ok(Ask::Ps) => out.say(Say::Ps(Box::new(self.ps().await))),
                Ok(Ask::Image { image }) => self.image(&image, &out).await,
                Ok(Ask::Start(start)) => self.start(*start, lines, &out).await,
                Ok(Ask::Follow { name, after }) => self.follow(&name, after, lines, &out),
                Ok(Ask::Join { wave, no_lead }) => {
                    let repo = wave.repo.clone();
                    let joined = self.join_repo(wave, no_lead);
                    if joined.is_ok() {
                        println!("{}", text::wave_runs(&repo));
                    }
                    say_lines(&out, joined);
                }
                Ok(Ask::Leave { repo, now }) => {
                    let left = self.leave_repo(&repo, now).await;
                    if let Ok(lines) = &left {
                        lines.iter().for_each(|line| println!("{line}"));
                    }
                    say_lines(&out, left);
                }
                Ok(Ask::StopLead { repo }) => {
                    let stopped = self.stop_lead(&repo).await;
                    if let Ok(lines) = &stopped {
                        lines.iter().for_each(|line| println!("{line}"));
                    }
                    say_lines(&out, stopped);
                }
                Ok(Ask::Takeover { name, at_end }) => {
                    self.takeover(&name, at_end, lines, &out).await;
                }
                Ok(Ask::Sweep) => {
                    let mut swept: Vec<String> =
                        self.sweep(None).await.into_iter().map(|s| s.line).collect();
                    for line in &swept {
                        println!("{line}");
                    }
                    if swept.is_empty() {
                        swept.push(text::SWEPT_NONE.into());
                    }
                    say_lines(&out, Ok(swept));
                }
                Ok(Ask::Remove { name, force, part }) => {
                    let removed = self
                        .remove_one(&name, force, part)
                        .await
                        .map(|line| vec![line]);
                    if let Ok(lines) = &removed {
                        lines.iter().for_each(|line| println!("{line}"));
                    }
                    say_lines(&out, removed);
                }
                Ok(Ask::End { name }) => {
                    let ended = self.end_session(&name).await;
                    if let Ok(lines) = &ended {
                        lines.iter().for_each(|line| println!("{line}"));
                    }
                    say_lines(&out, ended);
                }
                Ok(Ask::Restart) => {
                    let line = self.restart_now().await;
                    println!("{line}");
                    say_lines(&out, Ok(vec![line]));
                }
                Ok(Ask::Restarting) => {
                    let lines = self.tell_leads_restart().await;
                    lines.iter().for_each(|line| println!("{line}"));
                    say_lines(&out, Ok(lines));
                }
                Err(error) => out.say(Say::Failed { error }),
            }
        }
        drop(out);
        let _ = written.await;
        Ok(())
    }

    /// Has the image `image` on this machine: it pulls it when it is not
    /// here (01M4Z81B5A456HDKW7G0WFGCY6).
    async fn image(&self, image: &str, out: &Out) {
        let shown = |text: String| out.say(Say::Line { text });
        out.say(match self.have_image(image, shown).await {
            Ok(()) => Say::Done,
            Err(e) => Say::Failed {
                error: format!("{e:#}"),
            },
        });
    }

    /// Has the image `image` on this machine: it pulls it when it is not
    /// here, and gives `show` the line of the pull. A pull that fails is a
    /// [`PullFailed`].
    pub(crate) async fn have_image(&self, image: &str, show: impl FnOnce(String)) -> Result<()> {
        if !self.runtime.has_image(image).await? {
            show(text::run_pulling(image));
            self.runtime.pull(image).await.map_err(|e| PullFailed {
                image: image.to_owned(),
                reason: format!("{e:#}"),
            })?;
        }
        Ok(())
    }

    /// True when the image `image` has its own `gh` at
    /// [`crate::gh_wrapper::BIND`]. A bind of the wrapper there would hide
    /// that `gh`, so the daemon binds no wrapper in a session of such an
    /// image, and counts no `gh` call of it (#1595). It runs the file in
    /// the image once, and keeps the answer until the daemon stops. An
    /// image that this machine does not have gives false, and the daemon
    /// keeps no answer.
    async fn has_own_gh(&self, image: &str) -> bool {
        let known = self
            .own_gh
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(image)
            .copied();
        if let Some(known) = known {
            return known;
        }
        if !self.runtime.has_image(image).await.unwrap_or(false) {
            return false;
        }
        let command = [crate::gh_wrapper::BIND, "--version"];
        let own = self.runtime.output(image, &command).await.is_ok();
        self.own_gh
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(image.to_owned(), own);
        own
    }

    /// The images with their own `gh` at [`crate::gh_wrapper::BIND`] that
    /// the daemon found ([`Daemon::has_own_gh`]), for `riff daemon status`.
    fn own_gh_images(&self) -> Vec<String> {
        self.own_gh
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter(|(_, own)| **own)
            .map(|(image, _)| image.clone())
            .collect()
    }

    /// Keeps the failed pull `pull` for the wave of `repo`. True when the
    /// lead has not heard of this image yet: the first failure, or the
    /// first one after a pull that worked
    /// ([`Daemon::pull_worked`], 01M5SMSB3H1E9NXMBDN8ZDJ6CD).
    pub(crate) fn pull_failed(&self, repo: &str, pull: &PullFailed) -> bool {
        let mut pulls = self.pulls.lock().unwrap_or_else(PoisonError::into_inner);
        let first = pulls.get(repo).is_none_or(|old| old.image != pull.image);
        pulls.insert(
            repo.to_owned(),
            Pulled {
                image: pull.image.clone(),
                reason: pull.reason.clone(),
                at: std::time::Instant::now(),
            },
        );
        first
    }

    /// The image of the wave of `repo` is on this machine: forgets the
    /// failed pull.
    pub(crate) fn pull_worked(&self, repo: &str) {
        self.pulls
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(repo);
    }

    /// The failed pull of the wave of `repo`, until a pull works. The
    /// wave waits for [`Daemon::look_every`] after a failure, then tries
    /// the pull again (01M5SMSB3H1E9NXMBDN8ZDJ6CD).
    pub(crate) fn failed_pull(&self, repo: &str) -> Option<FailedPull> {
        let pulls = self.pulls.lock().unwrap_or_else(PoisonError::into_inner);
        pulls.get(repo).map(|pulled| FailedPull {
            image: pulled.image.clone(),
            reason: pulled.reason.clone(),
            waits: pulled.at.elapsed() < self.look_every,
        })
    }

    /// A job of the wave of `repo` found no folders of the volumes before
    /// its claim ([`Daemon::guard_volumes`]): the wave waits for
    /// [`Daemon::look_every`], then tries again
    /// (01M7EZCTKYFPS4QDQ1N3K3BT23).
    pub(crate) fn volumes_refused(&self, repo: &str) {
        let now = std::time::Instant::now();
        self.volume_waits_lock().insert(repo.to_owned(), now);
    }

    /// True while the wave of `repo` waits after
    /// [`Daemon::volumes_refused`].
    pub(crate) fn volumes_wait(&self, repo: &str) -> bool {
        self.volume_waits_lock()
            .get(repo)
            .is_some_and(|at| at.elapsed() < self.look_every)
    }

    /// Makes the wait of the wave of `repo` for the folders of the volumes
    /// older `by`, for a test of the wait of the wave.
    #[cfg(test)]
    pub(crate) fn age_volume_wait(&self, repo: &str, by: Duration) {
        if let Some(at) = self.volume_waits_lock().get_mut(repo) {
            *at = at.checked_sub(by).expect("the clock runs long enough");
        }
    }

    /// The waves that wait for the folders of the volumes.
    fn volume_waits_lock(&self) -> MutexGuard<'_, BTreeMap<String, std::time::Instant>> {
        self.volume_waits
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// At the first job of a wave of a repository with the image `image`
    /// after the daemon starts, reads the version of each tool of
    /// [`crate::image_tools::Tool::ALL`] in the image. When one is older
    /// than this riff needs, it tells the lead of the repository one
    /// message with the `riff-base` to build `FROM`
    /// (01M5SNTPHHXP54YBTV09JNRY3F). A tool with no version, or an image
    /// that does not run, gives no message and a line in the log: the job
    /// goes on. Call it after [`Daemon::have_image`].
    pub(crate) async fn check_tools(&self, wave: &Wave, image: &str) {
        let first = self
            .looked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(format!("{} {image}", wave.repo));
        if !first {
            return;
        }
        let mut old = Vec::new();
        for tool in crate::image_tools::Tool::ALL {
            match self.runtime.output(image, &tool.command()).await {
                Ok(printed) => old.extend(tool.old_in(&printed)),
                Err(e) => println!(
                    "riff daemon: {}: cannot read the version of {} in {image}: {e:#}",
                    wave.repo,
                    tool.name()
                ),
            }
        }
        if !old.is_empty() {
            let note = text::image_old_tools(&wave.repo, &old, &crate::session_image::base());
            self.world.tell(wave, &note, None).await;
        }
    }

    /// Refuses to start a session when the binary that the daemon binds
    /// at [`RELAY_BIN`] is not static (01M510NW8YEVMQKD6RWJPW38N3). It
    /// reads the file each time, so a `riff update` needs no restart of
    /// the daemon. [`crate::release::DYNAMIC`] takes each binary.
    pub fn check_relay(&self) -> Result<()> {
        if self.any_relay {
            return Ok(());
        }
        crate::release::check_file(&self.relay_bin)
            .map_err(|why| anyhow!("{}", text::daemon_relay_not_static(&self.relay_bin, &why)))
    }

    /// Refuses a spec that would show the folder of the daemon to the
    /// session: a bind of the folder, of a folder above it, or of a path
    /// in it, or a bind at [`IN_SESSION`], at [`RELAY_BIN`] or at the path of
    /// the `gh` of the container ([`crate::gh_wrapper::BIND`])
    /// (01M4ZDTVQEHD87WD5TSN93XFSS).
    pub fn check(&self, spec: &SessionSpec) -> Result<()> {
        let ours = resolved(&self.dir);
        for bind in &spec.binds {
            if bind.target.starts_with(IN_SESSION) || bind.target.starts_with(RELAY_BIN) {
                bail!("{}", text::daemon_bind_in_session(&bind.target));
            }
            if bind.target.starts_with(crate::gh_wrapper::BIND) {
                bail!("{}", text::daemon_bind_gh(&bind.target));
            }
            if let Source::Path(source) = &bind.source {
                let source = resolved(source);
                if ours.starts_with(&source) || source.starts_with(&ours) {
                    bail!("{}", text::daemon_bind_shows(&source));
                }
            }
        }
        Ok(())
    }

    /// The host runs no git in a folder that the session of `spec` can
    /// write (01M7EAZ9JS8K3TBWG8ZXKV00J9): the guard of the git of the
    /// host ([`crate::host_git::guard_also`]) gets the source of each bind
    /// with write, and with a volume, the folders of the volumes
    /// ([`Daemon::guard_volumes`]). The daemon calls it before the start
    /// of each container. It fails when the spec binds a volume with write
    /// and the runtime cannot say each folder of the volumes: the
    /// container does not start (01M7EW2106JGGTSZKMRG4N9SH0).
    async fn guard_writes(&self, spec: &SessionSpec) -> Result<()> {
        let mut volume = false;
        for bind in spec.binds.iter().filter(|b| b.write) {
            match &bind.source {
                Source::Path(path) => crate::host_git::guard_also(path),
                // The clone of the session is a volume of its container
                // in the folder of the volumes (#2139).
                Source::Volume(_) | Source::Empty => volume = true,
            }
        }
        if volume {
            self.guard_volumes().await?;
        }
        Ok(())
    }

    /// The guard of the git of the host gets the folders of the volumes of
    /// the runtime ([`Runtime::volume_folders`],
    /// 01M7EAZ9JS8K3TBWG8ZXKV00J9): a `riff.toml` can bind each volume
    /// with write. The daemon calls it at its start ([`Daemon::recover`]),
    /// before the claim of an item of a wave with a volume
    /// (01M7EZCTKYFPS4QDQ1N3K3BT23), and before the start of each
    /// container with a volume.
    ///
    /// The guard gets each folder that the runtime said, also with a fault
    /// (01M7EW2106JGGTSZKMRG4N9SH0). A fault fails it: the log of the
    /// daemon gets the cause, and [`Status::volumes`] keeps it until a look
    /// reads each folder. That look writes a line to the log
    /// (01M7EZCTGNFJ4CWN0WYXKJKRYV).
    ///
    /// ```mermaid
    /// flowchart LR
    ///     L["podman info<br/>podman volume inspect --all"] --> G[the guard gets each folder said]
    ///     G --> F{a fault?}
    ///     F -- no --> S[the container starts]
    ///     F -- yes --> N["no container with a volume starts<br/>the log and riff daemon status say why"]
    /// ```
    pub(crate) async fn guard_volumes(&self) -> Result<()> {
        let said = self.runtime.volume_folders().await;
        for folder in &said.folders {
            crate::host_git::guard_also(folder);
        }
        let cause = said.fault();
        let before = {
            let mut unread = self
                .volumes_unread
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            let since_ms = unread.as_ref().map_or_else(now_ms, |u| u.since_ms);
            let now = cause.clone().map(|cause| VolumesUnread { since_ms, cause });
            std::mem::replace(&mut *unread, now)
        };
        let Some(cause) = cause else {
            if before.is_some() {
                println!("{}", text::DAEMON_VOLUMES_READ);
            }
            return Ok(());
        };
        let why = text::daemon_volumes_unread(cause.as_str());
        eprintln!("riff daemon: {why}");
        bail!("{why}")
    }

    fn disk_looks(&self) -> MutexGuard<'_, DiskLooks> {
        self.disk_looks
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// One look at the free disk of the host (01M7G430FB68R1322AT8H94KYR).
    /// From the first look that the runtime says the folder of its
    /// storage, the room watches it ([`Runtime::storage`],
    /// 01M7G43090V1F263GYK3GQEXCZ). The first fault of the storage goes
    /// to the log, and each look asks the runtime again.
    ///
    /// When the free disk falls below its floor, the log gets a line, and
    /// the lead of each repository that the daemon serves gets one note
    /// ([`text::disk_low_note`]): the size of the compile cache, and the
    /// folders of the sessions that do not run. A look that sees the free
    /// disk at or above the floor again writes a line to the log and wakes
    /// the starts that wait for room ([`Room::wake`]). The next fall posts
    /// a new note. The room refuses each start below the floor
    /// ([`Room::admit`]).
    ///
    /// ```mermaid
    /// flowchart LR
    ///     L["each DISK_EVERY: the free disk"] --> F{"below the floor?"}
    ///     F -- "yes, and the last look was not" --> N["one note to each lead,<br/>a line in the log"]
    ///     F -- "no, and the last look was" --> A["a line in the log,<br/>the starts that wait look for room"]
    ///     F -- "same as the last look" --> Q["nothing"]
    /// ```
    pub async fn look_disk(&self) {
        let storage = self.disk_looks().storage;
        if storage != Storage::Watched {
            match self.runtime.storage().await {
                Ok(folder) => {
                    self.room.watch(folder);
                    self.disk_looks().storage = Storage::Watched;
                }
                Err(e) if storage == Storage::Unknown => {
                    let line = text::daemon_no_storage(&format!("{e:#}"));
                    eprintln!("riff daemon: {line}");
                    self.disk_looks().storage = Storage::Told;
                }
                Err(_) => {}
            }
        }
        let limit = self.room.limit();
        let Some(space) = self.room.space() else {
            return;
        };
        let low = space.low(&limit);
        let was = std::mem::replace(&mut self.disk_looks().low, low);
        match (was, low) {
            (false, true) => {}
            (true, false) => {
                println!("{}", text::disk_room_again(&space, &limit));
                self.room.wake();
                return;
            }
            _ => return,
        }
        println!("{}", text::daemon_disk(&space, &limit));
        let cache = self.cache.clone();
        let cache = tokio::task::spawn_blocking(move || cache())
            .await
            .unwrap_or_default();
        let folders = self.idle_folders();
        for (repo, served) in remote::read_served(&self.dir).unwrap_or_default() {
            let note = text::disk_low_note(&served.wave.host, &space, &limit, &cache, &folders);
            self.news.push(&repo, note);
        }
    }

    /// Looks at the free disk at once, then each [`DISK_EVERY`], until the
    /// daemon stops ([`Daemon::look_disk`]).
    pub fn disk_every(self: &Arc<Self>) {
        let daemon = self.clone();
        tokio::spawn(async move {
            loop {
                daemon.look_disk().await;
                tokio::time::sleep(DISK_EVERY).await;
            }
        });
    }

    /// Owns the session of `record`: its log, its record on disk, and
    /// its socket. With `again`, the daemon takes up a session that runs:
    /// it goes on with the log, and binds the socket again in the folder
    /// that the container sees.
    fn own(
        self: &Arc<Self>,
        record: Record,
        scrub: Scrub,
        again: bool,
    ) -> Result<(Arc<Owned>, mpsc::UnboundedReceiver<Note>)> {
        let name = record.live.name.clone();
        let events = record.folder.join(EVENTS);
        // The log comes first: a session that cannot log starts no
        // container.
        let (log, seq, tasks) = if again {
            let log = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&events);
            (log, lines_of(&events), tasks_in(&events))
        } else {
            (std::fs::File::create(&events), 0, 0)
        };
        let log = log.with_context(|| format!("cannot write {}", events.display()))?;
        private_dir(&self.dir.join(LIVE))?;
        let key_open = !again && record.notes_key.is_none();
        let (notes, noted) = mpsc::unbounded_channel();
        let owned = Arc::new(Owned {
            dir: self.dir.clone(),
            socket: session_dir(&self.dir, &name),
            record_path: record_path(&self.dir, &name),
            name: name.clone(),
            scrub,
            state: Mutex::new(SessionState {
                record,
                seq,
                last: tokio::time::Instant::now(),
                tasks,
                log,
                followers: Vec::new(),
                relay: None,
                relay_protocol: 0,
                held: false,
                taker: None,
                last_step: String::new(),
                ended: false,
                end: None,
                waiting: Vec::new(),
                lines: Vec::new(),
                notes: 0,
                key_open,
                gh_token: None,
            }),
            notes,
            stop: Notify::new(),
            look: Notify::new(),
            renewing: std::sync::atomic::AtomicBool::new(false),
            closing: Notify::new(),
            door: Mutex::new(None),
            renewal: Mutex::new(None),
            renew_now: Notify::new(),
        });
        {
            let mut live = self.lock();
            if live.contains_key(&name) {
                bail!("{}", text::daemon_runs_session(&name));
            }
            live.insert(name.clone(), owned.clone());
        }
        let opened = owned
            .save(&owned.lock())
            .and_then(|()| self.door(&owned, again));
        match opened {
            Ok(door) => {
                *owned.door.lock().unwrap_or_else(PoisonError::into_inner) = Some(door);
                Ok((owned, noted))
            }
            Err(e) => {
                self.lock().remove(&name);
                let _ = std::fs::remove_file(&owned.record_path);
                Err(e)
            }
        }
    }

    /// Starts the session of `start` when the host has room
    /// ([`crate::room`]), says its events on `out`, and waits for its
    /// end. A [`Then::Stop`] on `from` stops it. A stop, or the end of
    /// `from`, while the start waits for room starts nothing.
    async fn start(
        self: &Arc<Self>,
        start: Start,
        mut from: Lines<BufReader<OwnedReadHalf>>,
        out: &Out,
    ) {
        let name = start.spec.name.clone();
        // The lead waits for no room: it runs no build of an item.
        if start.terminal {
            self.launch(start, None, None, Some(from), out).await;
            return;
        }
        let Some(slot) = self.room_for(&name, &mut from, out).await else {
            return;
        };
        self.launch(start, None, Some(slot), Some(from), out).await;
    }

    /// Waits for room in the limit of the host for the session `name`,
    /// and says why it waits on `out`. A [`Then::Stop`] on `from`, or the
    /// end of `from`, ends the wait: it says [`Say::Failed`] and gives
    /// `None` (01M4ZV3B6VS0RAR0P7MRHKE8CQ).
    pub(crate) async fn room_for(
        &self,
        name: &str,
        from: &mut Lines<BufReader<OwnedReadHalf>>,
        out: &Out,
    ) -> Option<Slot> {
        let admit = self.room.admit(
            name,
            || self.live_count(),
            |full| {
                out.say(Say::Line {
                    text: text::daemon_waits(name, full),
                });
            },
        );
        tokio::pin!(admit);
        loop {
            tokio::select! {
                slot = &mut admit => return Some(slot),
                line = from.next_line() => match line {
                    Ok(Some(line)) if !matches!(serde_json::from_str::<Then>(&line), Ok(Then::Stop)) => {}
                    _ => {
                        out.say(Say::Failed {
                            error: text::daemon_no_start(name),
                        });
                        return None;
                    }
                },
            }
        }
    }

    /// Ends the session `owned` whose container did not start, and says
    /// why, `error`, on `out`.
    fn start_failed(&self, owned: &Arc<Owned>, out: &Out, error: String) {
        self.close(owned, START_FAILED);
        println!("{}", text::daemon_session_failed(&owned.name));
        out.say(Say::Failed { error });
    }

    /// Starts the session of `start` in the room of `slot`, with the job
    /// `job` of a wave, says its events on `out`, and waits for its end.
    /// A [`Then::Stop`] on `from` stops it. It gives the record of the
    /// session. A session with a terminal takes no slot: it says
    /// [`Say::Done`] when its container runs. The container gets the
    /// caps of the host now (01M56Q4AQ86V99RC8CA1KGCMSZ), and the size of
    /// the compile cache (01M57818168N3AQGE3G5GDYDDD): a later change of
    /// the limit or of the size does not change it.
    pub(crate) async fn launch(
        self: &Arc<Self>,
        start: Start,
        job: Option<Job>,
        slot: Option<Slot>,
        from: Option<Lines<BufReader<OwnedReadHalf>>>,
        out: &Out,
    ) -> Record {
        let no_github = start.no_github();
        let Start {
            session,
            item,
            folder,
            mut spec,
            start,
            mut values,
            mut secrets,
            server,
            me,
            terminal,
            cause,
        } = start;
        let limit = self.room.limit();
        limit.caps(&mut spec);
        limit.effort(&mut spec, &item);
        self.give_mcp(&mut spec, &mut values, &mut secrets);
        let name = spec.name.clone();
        let mut record = Record {
            live: Live {
                digest: String::new(),
                name: name.clone(),
                session: session.clone(),
                item: item.clone(),
                image: spec.image.clone(),
                since_ms: now_ms(),
                phase: Phase::default(),
                last: String::new(),
                lead: terminal,
                cause: cause.filter(|_| terminal),
            },
            folder,
            server,
            me,
            inputs: if terminal {
                Vec::new()
            } else {
                vec![user_line(&start)]
            },
            closed: false,
            failed: false,
            job,
            terminal,
            takeover: false,
            interrupt: false,
            model: crate::session_setup::model_of(&spec.command).map(str::to_owned),
            github: None,
            notes_key: None,
        };
        if let Err(e) = self.check(&spec).and_then(|()| self.check_relay()) {
            out.say(Say::Failed {
                error: format!("{e:#}"),
            });
            return record;
        }
        let scrub = Scrub::new(secrets);
        let (owned, notes) = match self.own(record.clone(), scrub.clone(), false) {
            Ok(owned) => owned,
            Err(e) => {
                out.say(Say::Failed {
                    error: format!("{e:#}"),
                });
                return record;
            }
        };
        // The daemon owns the session now: it counts as live, and its
        // slot goes.
        drop(slot);
        owned.lock().followers.push(out.clone());
        // The token of the session on GitHub (01M6WPMNXN1BSBEH74TG5DDRTF).
        // No worker and no verify starts with no token of an App: no
        // session gets the token of the person (01M6Z87A04EXTT1FFJSJ1EM6TB).
        let refused = match self
            .give_github(&owned, &mut spec, &mut values, no_github)
            .await
        {
            Ok(acts) => {
                let refused = match &acts {
                    gh_token::ActsAs::NoToken { why } if !terminal => {
                        Some(text::daemon_gh_no_start(&name, why))
                    }
                    _ => None,
                };
                record.github = Some(acts);
                refused
            }
            Err(e) => Some(format!("{e:#}")),
        };
        if let Some(error) = refused {
            self.start_failed(&owned, out, error);
            return record;
        }
        // No write: a connect needs none, and no process of the container
        // can rename the socket or put another in its place
        // (01M7GJBEG0S8N30EXD7DWYTKK8).
        spec.binds.push(Bind {
            source: Source::Path(owned.socket.clone()),
            target: IN_SESSION.into(),
            write: false,
        });
        spec.binds.push(Bind {
            source: Source::Path(self.relay_bin.clone()),
            target: RELAY_BIN.into(),
            write: false,
        });
        // The same binary is the `gh` of the container: it counts each
        // call and runs the real `gh` (#1582, [`crate::gh_wrapper`]). An
        // image with its own `gh` there keeps it (#1595).
        if !self.has_own_gh(&spec.image).await {
            spec.binds.push(Bind {
                source: Source::Path(self.relay_bin.clone()),
                target: crate::gh_wrapper::BIND.into(),
                write: false,
            });
        }
        spec.env.push(Env::Value(
            SOCKET_VAR.into(),
            in_session().to_string_lossy().into_owned(),
        ));
        // The riff commands of the session know their user without the
        // keyring, which a container has not.
        spec.env
            .retain(|e| !matches!(e, Env::Value(name, _) if name == "RIFF_USER"));
        spec.env.push(Env::Value(
            "RIFF_USER".into(),
            record.me.who().user().to_owned(),
        ));
        let relay: &[&str] = if terminal {
            &[RELAY_BIN, "relay", "--terminal", "--"]
        } else {
            &[RELAY_BIN, "relay", "--"]
        };
        let mut command: Vec<String> = relay.iter().map(|a| (*a).to_owned()).collect();
        command.append(&mut spec.command);
        spec.command = command;
        // The last step before the start: no container gets the token of
        // the person (01M6Z87A04EXTT1FFJSJ1EM6TB).
        if let Err(e) = gh_token::check_env(&spec) {
            self.start_failed(&owned, out, format!("{e:#}"));
            return record;
        }
        if let Err(e) = self.guard_writes(&spec).await {
            self.start_failed(&owned, out, format!("{e:#}"));
            return record;
        }
        // The line of a lead names what started it (#2099). The lines of
        // the session keep it for a later follower, as `riff daemon
        // events`. The follower of the start gets no copy: in the daemon,
        // it writes each line to the log too.
        let line = match &record.live.cause {
            Some(cause) => {
                let repo = record.me.place().repo_text();
                let line = text::lead_starts(&repo, &name, &session, cause);
                let mut state = owned.lock();
                let seq = state.seq;
                state.lines.push((seq, line.clone()));
                line
            }
            None => text::daemon_session_starts(&name, &item, &session),
        };
        println!("{line}");
        out.say(Say::Started {
            name: name.clone(),
            socket: owned.socket.clone(),
        });
        if terminal {
            let end = match self.runtime.start_terminal(&spec, &values).await {
                Ok(end) => end,
                Err(e) => {
                    self.start_failed(&owned, out, format!("{e:#}"));
                    return record;
                }
            };
            self.world.resume(&record);
            self.lead_part(&record, true);
            self.serve_lead(&record);
            out.say(Say::Done);
            let reader = from.map(|from| stop_on(from, owned.clone()));
            self.clone().watch(owned, notes, Some(end)).await;
            if let Some(reader) = reader {
                reader.abort();
            }
            return record;
        }
        let running = match self.runtime.start(&spec, &values).await {
            Ok(running) => running,
            Err(e) => {
                self.start_failed(&owned, out, format!("{e:#}"));
                return record;
            }
        };
        // The output of the container: the stderr of the relay and of
        // claude, for the followers of now. No line of it is a note of the
        // relay: the relay says each note on the socket of the session
        // ([`SessionAsk::Note`], 01M7G824SYKB3BN2MN9A9JKAG0).
        for output in [running.events, running.errors] {
            let (scrub, owned) = (scrub.clone(), owned.clone());
            tokio::spawn(async move {
                let mut lines = BufReader::new(output).lines();
                while let Ok(Some(line)) = lines.next_line().await {
                    let line = scrub.clean(&line).into_owned();
                    Owned::tell(&mut owned.lock(), &Say::Stderr { line });
                }
            });
        }
        let reader = from.map(|from| stop_on(from, owned.clone()));
        // The input of the container stays open until the end: the relay
        // gives claude its input.
        let input = running.input;
        self.clone().watch(owned, notes, Some(running.end)).await;
        drop(input);
        if let Some(reader) = reader {
            reader.abort();
        }
        record
    }

    /// Follows the live session `name` on `out`: each event after
    /// `after`, then as [`Daemon::start`]. A [`Then::Stop`] on `from`
    /// stops it. A session that ended in the last `keep_end` gives its
    /// end ([`Gone`]).
    fn follow(&self, name: &str, after: u64, from: Lines<BufReader<OwnedReadHalf>>, out: &Out) {
        // A session is in `gone` before it leaves `live` ([`Daemon::close`]).
        let live = self.lock().get(name).cloned();
        let Some(owned) = live else {
            match self.gone_lock().get(name) {
                Some(gone) if gone.at.elapsed() < self.keep_end => gone.follow(out, after),
                _ => out.say(Say::Failed {
                    error: text::daemon_no_session(name),
                }),
            }
            return;
        };
        if let Err(e) = owned.follow(out.clone(), after) {
            out.say(Say::Failed {
                error: format!("{e:#}"),
            });
            return;
        }
        // The reader ends with the connection.
        stop_on(from, owned);
    }

    /// The quiet limit of the session of `record`, with `tasks` background
    /// tasks: the grace of a session of a wave while `claude` runs none,
    /// else [`QUIET_LIMIT`] (01M5P26VPJA73WCPVZY6CPG9HD, 01M5R0QFM265CCKTADK4T5XREQ).
    fn limit_of(&self, record: &Record, tasks: usize) -> Duration {
        if record.job.is_some() && tasks == 0 {
            self.grace
        } else {
            self.quiet
        }
    }

    /// Waits for the end of the session `owned`: the exit of its relay,
    /// the end of its container, or, with no `end` of this daemon, the
    /// end of the relay in a container that does not run. After the
    /// input of `claude` closed, it stops the container when no event
    /// comes for the quiet limit, and says why
    /// (01M4ZSZX77AJDGWNQMGBPV2QXG).
    async fn watch(
        self: Arc<Self>,
        owned: Arc<Owned>,
        mut notes: mpsc::UnboundedReceiver<Note>,
        end: Option<End>,
    ) {
        let mut end = end.map(|end| Box::pin(end.wait()));
        let mut stopped = false;
        // The lead waits for its wakes itself: `riff relay watch`.
        let wakes = (!owned.lock().record.terminal)
            .then(|| tokio::spawn(give_wakes(self.world.clone(), owned.clone())));
        let (code, exited) = loop {
            // Each event moves the end of the quiet: a new turn after a
            // task of claude ended is no quiet.
            let quiet_at = {
                let state = owned.lock();
                (state.record.closed && !state.record.takeover)
                    .then(|| state.last + self.limit_of(&state.record, state.tasks))
            };
            tokio::select! {
                () = owned.closing.notified() => {}
                () = tokio::time::sleep_until(quiet_at.unwrap_or_else(tokio::time::Instant::now)),
                    if quiet_at.is_some() && !stopped =>
                {
                    let (quiet, limit) = {
                        let state = owned.lock();
                        let limit = self.limit_of(&state.record, state.tasks);
                        (state.last.elapsed() >= limit && !state.record.takeover, limit)
                    };
                    if quiet {
                        stopped = true;
                        let line = text::daemon_quiet(&owned.name, limit);
                        println!("{line}");
                        Owned::say_line(&mut owned.lock(), line);
                        let _ = self.runtime.stop(&owned.name).await;
                    }
                }
                note = notes.recv() => match note {
                    Some(Note::Exit(code)) => break (code, true),
                    Some(Note::Gone) if end.is_none() => {
                        tokio::time::sleep(GONE_WAIT).await;
                        let back = owned.lock().relay.is_some();
                        if !back && !self.runtime.running(&owned.name).await.unwrap_or(true) {
                            break (None, false);
                        }
                    }
                    Some(Note::Gone) => {}
                    None => break (None, false),
                },
                // A session that this daemon took up has no end of its
                // own. Its relay can have given up before the daemon
                // came back: then no relay connects.
                () = async {
                    tokio::select! {
                        () = tokio::time::sleep(LOOK_EVERY) => {}
                        () = owned.look.notified() => {}
                    }
                }, if end.is_none() => {
                    let back = owned.lock().relay.is_some();
                    if !back && !self.runtime.running(&owned.name).await.unwrap_or(true) {
                        break (None, false);
                    }
                }
                exit = async { end.as_mut().expect("an end").await }, if end.is_some() => {
                    // The container ended. Its relay may have sent its
                    // exit just before: take it.
                    let code = exit.ok().and_then(|e| e.code);
                    let exit = tokio::time::timeout(GONE_WAIT, async {
                        loop {
                            match notes.recv().await {
                                Some(Note::Exit(code)) => return Some(code),
                                Some(Note::Gone) => {}
                                None => return None,
                            }
                        }
                    });
                    break match exit.await {
                        Ok(Some(code)) => (code, true),
                        _ => (code, false),
                    };
                }
                () = owned.stop.notified(), if !stopped => {
                    stopped = true;
                    println!("{}", text::daemon_stops(&owned.name));
                    let _ = self.runtime.stop(&owned.name).await;
                }
            }
        };
        if let Some(wakes) = wakes {
            wakes.abort();
        }
        let (failed, record) = {
            let state = owned.lock();
            (state.record.failed, state.record.clone())
        };
        let ended = Ended {
            code,
            failed: failed || stopped || !exited,
        };
        println!("{}", text::daemon_session_ends(&owned.name, code));
        // A stop of the lead by the daemon, for example `riff lead restart`,
        // ends its session on riff-server at once, so the claim lead of its
        // project is free. A lead that ends by itself starts again with
        // `claude --resume`, as the same session (#1791,
        // [`Daemon::lead_back`]). A lead that the daemon starts again on a
        // new riff keeps its session on riff-server: the next container is
        // the same lead.
        let lead_ends =
            record.terminal && !owned.renewing.load(std::sync::atomic::Ordering::SeqCst);
        let back = lead_ends && !stopped;
        if lead_ends && !back {
            let (world, record) = (self.world.clone(), record.clone());
            tokio::spawn(async move { world.leave(&record).await });
        } else if !record.terminal {
            self.count_tokens(&record);
            // The build of the clone goes before the end is told: the steps
            // after the end read no build (01M8J1JY9DE593K1RCEXKN7JJ5).
            remove_build(&owned.name, &record.folder).await;
        }
        let followers = self.close(&owned, ended);
        for out in followers {
            out.say(Say::Ended(ended));
        }
        if back {
            let ran = now_ms().saturating_sub(record.live.since_ms);
            let short = u128::try_from(ran).unwrap_or(0) < LEAD_SHORT.as_millis();
            let back = self.lead_back(record, short, LeadCause::Fault);
            tokio::spawn(async move { println!("{}", back.await) });
            return;
        }
        // The lead gave up its part (#1643). A host with no part in the
        // repository stops serving it after its last session.
        if lead_ends {
            self.lead_part(&record, false);
        }
        for line in self.retire(&record.me.place().repo_text()) {
            println!("{line}");
        }
    }

    /// Puts the tokens of the ended container session of `record` on the
    /// issue of its item, from its transcripts in its Claude folder
    /// (01M588N85Z94PX1ZP0BDXTPX83). It sums the claim at once, and
    /// writes the comment in the background: the end of the session never
    /// waits for `gh`, and never fails by the report
    /// (01M3Y1YP39VFX6GH33H7B8A8KR). The comment goes as the daemon
    /// ([`gh_token::writer`], 01M6XZJFE2ZTR5RE3AWM30R704). The line of the
    /// report goes to the log of the daemon.
    fn count_tokens(&self, record: &Record) {
        let Some(thread) = record.me.default_thread().map(|t| t.to_string()) else {
            return;
        };
        let Some(meter) = self.world.meter(&thread) else {
            return;
        };
        let live = record.live.clone();
        let transcripts =
            usage::transcripts_in(&crate::run::claude_in(&record.folder), &live.session);
        let claim = (thread.as_str(), live.item.as_str());
        let from_ms = u64::try_from(live.since_ms).unwrap_or(0);
        let Some(ended) =
            meter.session_ended(&live.session, claim, from_ms, &transcripts, usage::now_ms())
        else {
            return;
        };
        let (world, server) = (self.world.clone(), record.server.clone());
        tokio::spawn(async move {
            let line = match ended {
                Ok(claim) => {
                    let gh = gh_token::writer(&*world, Some(&server), &thread, meter.gh).await;
                    let session = live.session.clone();
                    let reported = tokio::task::spawn_blocking(move || {
                        usage::reported(&claim, &usage::report(&gh, &session, &claim))
                    });
                    reported
                        .await
                        .unwrap_or_else(|e| format!("riff cannot report the tokens: {e}."))
                }
                Err(e) => format!("riff cannot count the tokens of {}: {e}.", live.item),
            };
            println!("riff daemon: {}: {line}", live.name);
        });
    }

    /// Ends the ownership of the session `owned`, which ended as `ended`:
    /// its socket, its folder and its record go. The daemon keeps its end
    /// for `keep_end` ([`Gone`]). It gives the connections that followed
    /// it.
    fn close(&self, owned: &Owned, ended: Ended) -> Vec<Out> {
        // From now on, no step writes its record again.
        owned.lock().ended = true;
        if let Some(door) = owned
            .door
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
        {
            door.abort();
        }
        // The token of the session on GitHub ends with it
        // (01M6WPMNXN1BSBEH74TG5DDRTF).
        let renewal = owned
            .renewal
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(renewal) = renewal {
            renewal.abort();
        }
        let (record, token) = {
            let mut state = owned.lock();
            (state.record.clone(), state.gh_token.take())
        };
        gh_token::remove(&record.folder);
        if let Some(token) = token {
            self.revoke_github(&owned.name, &record, token);
        }
        let _ = std::fs::remove_dir_all(&owned.socket);
        let _ = std::fs::remove_file(&owned.record_path);
        let (gone, followers) = {
            let mut state = owned.lock();
            state.end = Some(ended);
            let events = state.record.folder.join(EVENTS);
            let gone = Gone {
                log: std::fs::read_to_string(events).unwrap_or_default(),
                seq: state.seq,
                lines: state.lines.clone(),
                ended,
                at: tokio::time::Instant::now(),
            };
            (gone, std::mem::take(&mut state.followers))
        };
        {
            let mut kept = self.gone_lock();
            kept.retain(|_, gone| gone.at.elapsed() < self.keep_end);
            kept.insert(owned.name.clone(), gone);
        }
        self.lock().remove(&owned.name);
        self.tell_changed();
        followers
    }

    /// Makes the folder of the socket of the session `owned`, and
    /// answers each connection on its socket. With `again`, the folder
    /// stays: the container sees it. The task ends at its abort, with
    /// each of its connections.
    fn door(self: &Arc<Self>, owned: &Arc<Owned>, again: bool) -> Result<JoinHandle<()>> {
        let dir = &owned.socket;
        if again {
            let _ = std::fs::remove_file(dir.join(SOCKET));
            private_dir(dir)?;
        } else {
            let _ = std::fs::remove_dir_all(dir);
            private_dir(dir)?;
        }
        let listener = bind_in(dir, SOCKET)?;
        let (daemon, owned) = (self.clone(), owned.clone());
        Ok(tokio::spawn(async move {
            let mut connections = JoinSet::new();
            while let Ok((conn, _)) = listener.accept().await {
                while connections.try_join_next().is_some() {}
                connections.spawn(daemon.clone().answer_session(conn, owned.clone()));
            }
        }))
    }

    /// Answers one connection on the socket of the session `owned`.
    async fn answer_session(self: Arc<Self>, conn: UnixStream, owned: Arc<Owned>) {
        let (read, write) = conn.into_split();
        let mut lines = BufReader::new(read).lines();
        let Ok(Some(first)) = lines.next_line().await else {
            return;
        };
        let ask = session_hello(&first);
        // The relay gives its key before each other ask of its container.
        if !matches!(ask, Ok(SessionAsk::NoteKey { .. })) {
            owned.shut_key();
        }
        match ask {
            Ok(SessionAsk::Relay {
                protocol,
                inputs,
                closed,
                held,
            }) => {
                owned
                    .relay(protocol, (inputs, closed, held), lines, write)
                    .await;
            }
            Ok(SessionAsk::Mcp { client, .. }) => self.mcp(&owned, client, lines, write).await,
            Ok(SessionAsk::Denied { denials, .. }) => {
                let (out, written) = writer(write);
                let record = owned.lock().record.clone();
                out.say(match self.post_denials(&record, &denials).await {
                    Ok(count) => Say::Posted { count },
                    Err(e) => Say::Failed {
                        error: format!("{e:#}"),
                    },
                });
                drop(out);
                let _ = written.await;
            }
            Ok(SessionAsk::Prompt { .. }) => {
                let (out, written) = writer(write);
                let record = owned.lock().record.clone();
                out.say(match self.prompted(&record).await {
                    Ok(()) => Say::Done,
                    Err(e) => Say::Failed {
                        error: format!("{e:#}"),
                    },
                });
                drop(out);
                let _ = written.await;
            }
            Ok(SessionAsk::Idle { .. }) => {
                let (out, written) = writer(write);
                let record = owned.lock().record.clone();
                out.say(match self.turn_ended(&record) {
                    Ok(()) => Say::Done,
                    Err(e) => Say::Failed {
                        error: format!("{e:#}"),
                    },
                });
                drop(out);
                let _ = written.await;
            }
            Ok(SessionAsk::GhCalls { calls, .. }) => {
                let name = owned.lock().record.live.name.clone();
                self.tally_calls(&name, calls);
                let (out, written) = writer(write);
                out.say(Say::Done);
                drop(out);
                let _ = written.await;
            }
            Ok(SessionAsk::Note { line, key, .. }) => {
                let kept = owned.note(&line, &key).map(|log| println!("{log}"));
                let (out, written) = writer(write);
                out.say(done_or_failed(kept));
                drop(out);
                let _ = written.await;
            }
            Ok(SessionAsk::NoteKey { key, .. }) => {
                let (out, written) = writer(write);
                out.say(done_or_failed(owned.take_key(&key)));
                drop(out);
                let _ = written.await;
            }
            Ok(SessionAsk::Caller { .. }) => {
                let (out, written) = writer(write);
                let record = owned.lock().record.clone();
                out.say(self.caller_of(&record).await);
                drop(out);
                let _ = written.await;
            }
            Ok(SessionAsk::Server { call, .. }) => {
                let (out, written) = writer(write);
                let record = owned.lock().record.clone();
                let done = match call {
                    ServerCall::Status => {
                        serde_json::to_value(self.status().await).map_err(Into::into)
                    }
                    ServerCall::Ps if !record.terminal => Err(anyhow!(text::DAEMON_PS_ONLY_LEAD)),
                    ServerCall::Ps => serde_json::to_value(self.ps().await).map_err(Into::into),
                    ServerCall::Events { name, after, notes } => {
                        self.events_page(&record, &name, (after, notes)).await
                    }
                    ServerCall::DaemonLog { .. } if !record.terminal => {
                        Err(anyhow!(text::DAEMON_LOG_ONLY_LEAD))
                    }
                    ServerCall::DaemonLog { query } => {
                        remote::log_text(&self.dir, &query).await.map(Value::String)
                    }
                    ServerCall::Run { item } => self.run_item(&record, &item),
                    ServerCall::Watch { op } => self.watch_op(&record, op),
                    ServerCall::Person => self.person(&record).await,
                    _ => server_call(&record, &call).await,
                };
                out.say(match done {
                    Ok(reply) => Say::Served { reply },
                    Err(e) => Say::Failed {
                        error: format!("{e:#}"),
                    },
                });
                drop(out);
                let _ = written.await;
            }
            Ok(SessionAsk::Watch { .. }) => {
                let (out, written) = writer(write);
                let record = owned.lock().record.clone();
                let wake = self.world.wake(&record);
                // The wait ends when the relay leaves.
                let gone = async { while let Ok(Some(_)) = lines.next_line().await {} };
                tokio::select! {
                    woke = wake => out.say(match woke {
                        Ok(text) => Say::Line { text },
                        Err(e) => Say::Failed { error: format!("{e:#}") },
                    }),
                    () = gone => {}
                }
                drop(out);
                let _ = written.await;
            }
            Ok(SessionAsk::Follow { .. }) => {
                let (out, written) = writer(write);
                let record = owned.lock().record.clone();
                let (to, mut wakes) = mpsc::unbounded_channel();
                let watch = self.world.wakes(&record, to);
                tokio::pin!(watch);
                // The wait ends when the relay leaves.
                let gone = async { while let Ok(Some(_)) = lines.next_line().await {} };
                tokio::pin!(gone);
                let mut seen = BTreeSet::new();
                loop {
                    tokio::select! {
                        () = &mut watch => break,
                        () = &mut gone => break,
                        wake = wakes.recv() => match wake {
                            Some(wake) if seen.insert((wake.thread.to_string(), wake.seq)) => {
                                out.say(Say::Line { text: text::wake_line(&wake) });
                            }
                            Some(_) => {}
                            None => break,
                        },
                    }
                }
                drop(out);
                let _ = written.await;
            }
            Ok(SessionAsk::Hello { .. }) => {
                let (out, written) = writer(write);
                let record = owned.lock().record.live.clone();
                let who = Say::Session {
                    session: record.session,
                    item: record.item,
                    name: record.name,
                };
                out.say(who.clone());
                while let Ok(Some(line)) = lines.next_line().await {
                    out.say(match session_hello(&line) {
                        Ok(SessionAsk::Hello { .. }) => who.clone(),
                        Ok(_) => Say::Failed {
                            error: text::DAEMON_NO_HELLO.into(),
                        },
                        Err(error) => Say::Failed { error },
                    });
                }
                drop(out);
                let _ = written.await;
            }
            Err(error) => {
                let (out, written) = writer(write);
                out.say(Say::Failed { error });
                drop(out);
                let _ = written.await;
            }
        }
    }

    /// The riff tools of the session of `record`. They act on the
    /// riff-server of the session, with the sign-in of
    /// the person on this machine (01M4ZHSZV46RF3XDXDTQXWGXRG). That
    /// session is the worker session
    /// of `riff run` or of a wave, which holds the claim of the item. The
    /// session gets only the tools that talk, and act on no folder of the
    /// host and no claim ([`crate::tools::CONTAINER_TOOLS`],
    /// 01M4ZV3B6T2KB09WJ59F07HXET).
    pub fn tools_of(&self, record: &Record) -> Result<crate::tools::Tools> {
        let api =
            riff_client::api::Api::new(&record.server).signed_in(Some(&record.live.session))?;
        let tools = crate::tools::Tools::new(api, record.me.clone()).as_worker(!record.terminal);
        Ok(if record.terminal {
            tools.in_lead_container()
        } else {
            tools.in_container()
        })
    }

    /// The facts of the session of `record` for the commands of the
    /// release cycle: whether it is the lead (the session with a
    /// terminal), and the role of its user in the riff.
    async fn caller_of(&self, record: &Record) -> Say {
        let lead = record.terminal;
        let roster = async {
            let api =
                riff_client::api::Api::new(&record.server).signed_in(Some(&record.live.session))?;
            api.roster(&record.me, false).await
        };
        match roster.await {
            Ok(who) => Say::Caller {
                lead,
                role: (!who.people.is_empty()).then(|| {
                    who.people
                        .iter()
                        .find(|p| p.user == record.me.who().user())
                        .map_or(riff_core::wire::PersonRole::Member, |p| p.role)
                }),
                role_unknown: false,
            },
            Err(_) => Say::Caller {
                lead,
                role: None,
                role_unknown: true,
            },
        }
    }

    /// `riff run ITEM` in the container of the lead of `record` (#1338).
    /// The container has no clone, no `gh` token of the host and no
    /// control socket of the daemon, so the daemon runs the item as a job
    /// of the wave of the repository ([`crate::wave::job`]): the steps of
    /// `riff run` on the host, in the room of the limit. The answer is
    /// the line for the person, at once. A start that fails tells the
    /// lead. A session that is not the lead gets a refusal.
    ///
    /// The job joins the loop of the wave, when it runs, so the loop
    /// does not pick the item at the same time.
    pub(crate) fn run_item(self: &Arc<Self>, record: &Record, item: &str) -> Result<Value> {
        if !record.terminal {
            bail!(text::DAEMON_RUN_ONLY_LEAD);
        }
        let issue = crate::run::issue_of(item)?;
        let repo = record.me.place().repo_text();
        let wave = crate::watches::wave_of(&self.dir, &repo)
            .map_err(|_| anyhow::anyhow!(text::run_no_wave(&repo)))?;
        let (taken, starts) = match self.waves_lock().get(&repo) {
            Some(running) => (running.taken.clone(), running.starts.clone()),
            None => Default::default(),
        };
        let work = crate::wave::Work::Build { issue };
        let runs = self.records().iter().any(|r| r.live.item == item);
        let mut taken_now = taken.lock().unwrap_or_else(PoisonError::into_inner);
        if runs || !taken_now.insert(work.item()) {
            bail!(text::run_already(item));
        }
        drop(taken_now);
        let daemon = self.clone();
        tokio::spawn(async move {
            let slot = daemon
                .room()
                .admit(
                    &text::run_slot(&work.item()),
                    || daemon.live_count(),
                    |_| {},
                )
                .await;
            crate::wave::job(daemon.clone(), wave, work, slot, taken, starts, true).await;
        });
        Ok(Value::String(text::run_asked(item)))
    }

    /// The answer to [`ServerCall::Events`]: the text of one
    /// [`remote::Page`] of the session `name`, as `riff daemon events
    /// --host` gets it from the daemon of another host. Only the lead may.
    async fn events_page(&self, record: &Record, name: &str, after: (u64, u64)) -> Result<Value> {
        if !record.terminal {
            bail!(text::DAEMON_EVENTS_ONLY_LEAD);
        }
        let page = remote::page(&self.dir, name, after, remote::EVENT_HOLD).await?;
        Ok(Value::String(page.to_string()))
    }

    /// The person of the session of `record` on GitHub, with the `gh` of
    /// the person on this host (`gh api user`, 01M6WZ2CG9DFB45E3BQCGQQYNY),
    /// for the line `Co-authored-by:` of `riff pr open`. Its call counts
    /// under the caller `token`.
    async fn person(&self, record: &Record) -> Result<Value> {
        let repo = record.me.place().repo_text();
        let gh = self.world.gh(&repo).as_ref().clone().by("token");
        let person = tokio::task::spawn_blocking(move || crate::pr::read_user(&gh)).await??;
        Ok(serde_json::to_value(person)?)
    }

    /// The person of the session of `record` gave a prompt
    /// (01M5GVQQ8NK3RD9CM3VTGXEHZQ). For the lead, the session with a
    /// terminal, it tells riff-server: the prompt ends the block of the
    /// lead (01M48VDWPDYRPEAXHR1MYDN1M7). A prompt of a worker is a wake
    /// of the daemon, not of a person: it changes nothing. A session that
    /// left the riff makes no call ([`World::marks`]).
    pub async fn prompted(&self, record: &Record) -> Result<()> {
        let session = &record.live.session;
        if !record.terminal
            || (self.world.marks()).is_some_and(|dir| riff_client::marks::left(&dir, session))
        {
            return Ok(());
        }
        let api =
            riff_client::api::Api::new(&record.server).signed_in(Some(&record.live.session))?;
        api.prompted_in_container(&record.me).await?;
        Ok(())
    }

    /// Adds the calls of `gh` that a process in a session made to the
    /// tally of the daemon (#1582, [`crate::ghcalls::Tally`]). A session
    /// cannot write the folder of the daemon, so the daemon writes it.
    /// It cleans the records first: the caller is a name that riff knows,
    /// and a send has at most [`ghcalls::MAX_RECORDS`] of them
    /// ([`ghcalls::clean`]). The time is the time of the daemon, and the
    /// container `session` is the one whose socket sent the records
    /// (#1610): `riff ps` finds the calls of a process by it.
    pub fn tally_calls(&self, session: &str, calls: Vec<ghcalls::Record>) {
        let records: Vec<ghcalls::Record> = calls
            .into_iter()
            .take(ghcalls::MAX_RECORDS)
            .map(ghcalls::clean)
            .collect();
        ghcalls::Tally::in_folder(&self.dir).record_for(session, now_ms(), records);
    }

    /// Posts each refusal of auto mode of `denials` as the session of
    /// `record`, and gives the number that it posted
    /// (01M57XY3Q6HEYQG27FE0CEQ7HB). The session with a terminal is the
    /// lead, with no claim. Each other session is a worker in a
    /// container, with the claim of its item. A session that left the
    /// riff posts none, and gives the number of `denials`: the relay
    /// keeps none of them ([`World::marks`]).
    pub async fn post_denials(
        &self,
        record: &Record,
        denials: &[crate::denied::Denial],
    ) -> Result<usize> {
        use crate::denied::{Role, Where};
        let session = &record.live.session;
        if (self.world.marks()).is_some_and(|dir| riff_client::marks::left(&dir, session)) {
            return Ok(denials.len());
        }
        let api =
            riff_client::api::Api::new(&record.server).signed_in(Some(&record.live.session))?;
        let at = if record.terminal {
            Where::of(&record.me, Role::Lead, None)
        } else {
            Where::of(&record.me, Role::Container, Some(&record.live.item))
        };
        let lines: Vec<String> = denials
            .iter()
            .map(|d| crate::denied::line(d, &at))
            .collect();
        Ok(crate::denied::post(&api, &record.me, &lines).await)
    }

    /// Takes over the live session `name` for the person of `out`
    /// (01M4Z60B83ZH10HYKW7X1C0SSS): see "A takeover" in the design. It
    /// interrupts the turn, or with `at_end` waits for its end. It gives
    /// the session back at a [`Then::GoOn`] on `from`, or at the end of
    /// `from`.
    async fn takeover(
        &self,
        name: &str,
        at_end: bool,
        mut from: Lines<BufReader<OwnedReadHalf>>,
        out: &Out,
    ) {
        let Some(owned) = self.lock().get(name).cloned() else {
            out.say(Say::Failed {
                error: text::daemon_no_session(name),
            });
            return;
        };
        {
            let mut state = owned.lock();
            let refused = if state.record.terminal {
                Some(text::takeover_terminal(name))
            } else if state.taker.as_ref().is_some_and(Out::open) {
                Some(text::takeover_runs(name))
            } else if !state.record.takeover
                && (state.relay.is_none() || state.relay_protocol < TAKEOVER_PROTOCOL)
            {
                Some(text::takeover_no_relay(name))
            } else {
                None
            };
            if let Some(error) = refused {
                out.say(Say::Failed { error });
                return;
            }
            state.taker = Some(out.clone());
            state.followers.push(out.clone());
            if state.held && state.record.takeover {
                out.say(state.held_say());
            } else {
                if !state.record.takeover {
                    state.record.takeover = true;
                    // The relay can interrupt only while the stdin of
                    // claude is open. An interrupt of an earlier takeover
                    // can still run.
                    state.record.interrupt |= !at_end && !state.record.closed;
                    if let Err(e) = owned.save(&state) {
                        eprintln!("riff daemon: {e:#}");
                    }
                    if let Some(relay) = &state.relay {
                        relay.say(Say::Hold {
                            interrupt: state.record.interrupt,
                        });
                    }
                }
                out.say(Say::Line {
                    text: if state.record.interrupt {
                        text::takeover_interrupts(name)
                    } else {
                        text::takeover_waits(name)
                    },
                });
            }
        }
        println!("{}", text::takeover_asked(name));
        loop {
            match from.next_line().await {
                Ok(Some(line)) if matches!(serde_json::from_str::<Then>(&line), Ok(Then::GoOn)) => {
                    break;
                }
                Ok(Some(_)) => {}
                _ => break,
            }
        }
        let mut state = owned.lock();
        if state.taker.as_ref().is_some_and(|t| t.same(out)) {
            state.taker = None;
        }
        // A session that ended has no record to give back.
        if state.ended {
            return;
        }
        state.record.takeover = false;
        state.go_on();
        if let Err(e) = owned.save(&state) {
            eprintln!("riff daemon: {e:#}");
        }
        println!("{}", text::takeover_ended(name));
        out.say(Say::Done);
    }

    /// Serves the riff tools of the session `owned` on one connection.
    /// With `client`, the initialize request of `claude`, it skips the
    /// handshake.
    async fn mcp(
        &self,
        owned: &Owned,
        client: Option<Value>,
        lines: Lines<BufReader<OwnedReadHalf>>,
        write: OwnedWriteHalf,
    ) {
        use rmcp::ServiceExt;
        let record = owned.lock().record.clone();
        let tools = match self.tools_of(&record) {
            Ok(tools) => tools,
            Err(e) => {
                eprintln!("riff daemon: {}: {e:#}", record.live.name);
                return;
            }
        };
        // The reader may hold the first lines of the client already.
        let stream = tokio::io::join(lines.into_inner(), write);
        let client = client.and_then(|c| serde_json::from_value(c).ok());
        let served = match client {
            Some(client) => Ok(rmcp::service::serve_directly(tools, stream, Some(client))),
            None => tools.serve(stream).await,
        };
        if let Ok(service) = served {
            let _ = service.waiting().await;
        }
    }

    /// Looks if the container of the session `record`, that this daemon took
    /// up, reaches the network (01M5SMQBTA3HQXPKKK01ZGFB4H): a container that
    /// an older daemon started has its network process in the cgroup of the
    /// unit, and the restart of the daemon ends it. The container runs on
    /// with no network, and `claude` in it cannot reach its API. A worker or
    /// a verify with no network ends as `riff daemon end` ends it: the daemon
    /// frees its item and stops the container, so the wave starts the item
    /// again. A lead with no network gets one line in riff chat and in
    /// [`Status::lost`]: the person ends it. When podman cannot say, the
    /// session counts as connected.
    async fn lost_network(self: Arc<Self>, record: Record) {
        let name = &record.live.name;
        if self.runtime.reaches(name).await.unwrap_or(true) {
            return;
        }
        if record.terminal {
            self.lost
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(record.live.session.clone());
            let line = text::lead_lost_network(&record.me.place().repo_text(), name);
            println!("{line}");
            self.world.bot(&record, BotFact::LeadNoNetwork).await;
            return;
        }
        println!("{}", text::daemon_no_network(name));
        match self.end_session(name).await {
            Ok(lines) => lines.iter().for_each(|line| println!("{line}")),
            Err(e) => eprintln!("riff daemon: {name}: {e:#}"),
        }
    }

    /// Takes up each session of a record in the folder of the daemon
    /// whose container runs, or when podman cannot say, and removes each
    /// other record
    /// (01M4ZHT01HH88KPA8628M7VBEY). Call it after [`listen`], before
    /// [`Daemon::serve`]. For each session that it took up, a task looks if
    /// the container reaches the network (`lost_network`). First the guard
    /// of the git of the host gets the folders of the volumes
    /// (`Daemon::guard_volumes`, 01M7EAZ9JS8K3TBWG8ZXKV00J9): a session
    /// that ran before wrote them. A fault shows in the log and in the
    /// status (01M7EW2106JGGTSZKMRG4N9SH0).
    ///
    /// The job of a wave whose container does not run, for example after a
    /// restart of the host, gets its steps after the end
    /// (`wave::finish`): they release the item and end the session
    /// on riff-server. On a locked keyring they wait for the unlock. Until
    /// they are done, the item is in `Daemon::ending`, and the wave starts
    /// no session of it: its claim on riff-server still holds (#2114).
    ///
    /// ```mermaid
    /// sequenceDiagram
    ///     participant D as the new daemon
    ///     participant K as the keyring
    ///     participant S as riff-server
    ///     participant W as the wave
    ///     Note over D: the container of issue-12 does not run
    ///     D->>K: the sign-in of the steps after the end
    ///     K-->>D: locked: wait 30 s, and try again
    ///     W->>W: a look: issue-12 ends, no claim
    ///     Note over K: the person unlocks the keyring
    ///     D->>S: release issue-12, end the old session
    ///     D->>W: a change: look now
    ///     W->>S: claim issue-12: granted, one new start
    /// ```
    pub async fn recover(self: &Arc<Self>) {
        // A fault is in the log and in the status: the recover goes on.
        let _ = self.guard_volumes().await;
        let Ok(entries) = std::fs::read_dir(self.dir.join(LIVE)) else {
            return;
        };
        let mut paths: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e == "json"))
            .collect();
        paths.sort();
        for path in paths {
            let record = std::fs::read_to_string(&path)
                .ok()
                .and_then(|text| serde_json::from_str::<Record>(&text).ok());
            let Some(record) = record else {
                let _ = std::fs::remove_file(&path);
                continue;
            };
            let name = record.live.name.clone();
            // When podman cannot say, the daemon takes up the session,
            // as its watch does.
            if !self.runtime.running(&name).await.unwrap_or(true) {
                let _ = std::fs::remove_file(&path);
                let _ = std::fs::remove_dir_all(session_dir(&self.dir, &name));
                println!("{}", text::daemon_session_gone(&name));
                // Its token on GitHub ends with it (01M6WPMNXN1BSBEH74TG5DDRTF).
                if let Some(token) = gh_token::read_token(&record.folder) {
                    self.revoke_github(&name, &record, token);
                }
                gh_token::remove(&record.folder);
                // A lead with no container, for example after a reboot,
                // starts again as the same session while it holds the claim
                // lead of its project, or nobody holds it (#1791).
                if record.terminal {
                    let back = self.lead_back(record.clone(), false, LeadCause::DaemonStart);
                    tokio::spawn(async move { println!("{}", back.await) });
                }
                // The job of a wave does its steps after the end now:
                // the session ended while no daemon ran. The sweep keeps
                // its folder from now on (01M53S7WDPQ2GWHJWJ6SZXZ5PN). The
                // wave starts no session of the item until these steps
                // end its claim, also while they wait for the keyring
                // (01M7CGA8PN39YQ67S3N0MAHR7Y).
                if let Some(job) = &record.job {
                    let ended = Ended {
                        code: None,
                        failed: true,
                    };
                    let key = (job.wave.repo.clone(), record.live.item.clone());
                    self.ending_lock().insert(key.clone());
                    let held = self.in_job(&record.live.item, Some(&record.folder));
                    let daemon = self.clone();
                    tokio::spawn(async move {
                        crate::wave::finish(daemon.clone(), record, ended, held).await;
                        daemon.ending_lock().remove(&key);
                        daemon.tell_changed();
                    });
                }
                continue;
            }
            match self.own(record.clone(), Scrub::default(), true) {
                Ok((owned, notes)) => {
                    println!("{}", text::daemon_takes_up(&name));
                    // The token on GitHub of the session goes on: its file,
                    // and its end in the record (01M6WPMNXN1BSBEH74TG5DDRTF).
                    owned.lock().gh_token = gh_token::read_token(&record.folder);
                    let no_token = matches!(record.github, Some(gh_token::ActsAs::NoToken { .. }));
                    if owned.lock().gh_token.is_some() || no_token {
                        self.renew_github(&owned);
                    }
                    let repo = record.me.place().repo_text();
                    if let Some(gh_token::ActsAs::NoToken { why }) = &record.github {
                        if record.terminal {
                            self.no_tokens_lock().insert(repo, why.clone());
                        } else {
                            self.no_start(&repo, why);
                        }
                    }
                    let looked = record.clone();
                    // The lead keeps its session on riff-server alive.
                    if record.terminal {
                        self.world.resume(&record);
                    }
                    // The job of a wave goes on: the keep-alive of its
                    // claim, and its steps after the end.
                    if record.job.is_some() {
                        let (out, said) = Out::keep();
                        owned.lock().followers.push(out);
                        self.world.resume(&record);
                        let job = self.in_job(&record.live.item, Some(&record.folder));
                        tokio::spawn(crate::wave::after(self.clone(), record, said, job));
                    }
                    tokio::spawn(self.clone().watch(owned, notes, None));
                    tokio::spawn(self.clone().lost_network(looked));
                }
                Err(e) => eprintln!("riff daemon: {name}: {e:#}"),
            }
        }
    }
}

/// Removes the build of the clone of the ended session of the container
/// `name`, in the folder `folder` ([`sweep::remove_build`],
/// 01M8J1JY9DE593K1RCEXKN7JJ5), on a thread for blocking work. A fault
/// stops no step: the log of the daemon says why.
async fn remove_build(name: &str, folder: &Path) {
    let at = folder.to_owned();
    let removed = tokio::task::spawn_blocking(move || sweep::remove_build(&at))
        .await
        .map_err(|e| anyhow!("{e}"))
        .and_then(|removed| removed);
    match removed {
        Ok(Some(build)) => println!("{}", text::daemon_build_removed(name, &build)),
        Ok(None) => {}
        Err(e) => {
            let line = text::daemon_build_stays(name, folder, &format!("{e:#}"));
            eprintln!("riff daemon: {line}");
        }
    }
}

/// Gives the session `owned` each wake of riff-server from `world`, until
/// the task ends: while the input of `claude` is open, as one input
/// each; after the close, as a refusal to the sender, once for each
/// sender (01M5792DP1KZR2XGSCMRWDHCGZ, 01M5792DRA12JD032F3H8JVC0Z,
/// 01M57AVKBHFVYJBRT0W2ZTAJDK). So two closed sessions do not refuse
/// the refusals of each other with no end. A new watch of riff-server
/// gives the newest unread wake again: the session gets it once.
async fn give_wakes(world: Arc<dyn World>, owned: Arc<Owned>) {
    let record = owned.lock().record.clone();
    let (to, mut wakes) = mpsc::unbounded_channel();
    let watch = world.wakes(&record, to);
    tokio::pin!(watch);
    let mut seen = BTreeSet::new();
    let mut refused = BTreeSet::new();
    loop {
        let wake = tokio::select! {
            () = &mut watch => return,
            wake = wakes.recv() => match wake {
                Some(wake) => wake,
                None => return,
            },
        };
        if !seen.insert((wake.thread.to_string(), wake.seq)) {
            continue;
        }
        let given = {
            let mut state = owned.lock();
            let given = state.wake(&wake);
            if let Err(e) = owned.save(&state) {
                eprintln!("riff daemon: {e:#}");
            }
            given
        };
        if !given && refused.insert(wake.from.to_string()) {
            world.refuse(&record, &wake).await;
        }
    }
}

/// Reads each line of `from` until its end: a [`Then::Stop`] asks to
/// stop the session `owned`.
fn stop_on(mut from: Lines<BufReader<OwnedReadHalf>>, owned: Arc<Owned>) -> JoinHandle<()> {
    tokio::spawn(async move {
        while let Ok(Some(line)) = from.next_line().await {
            if matches!(serde_json::from_str::<Then>(&line), Ok(Then::Stop)) {
                owned.stop.notify_one();
            }
        }
    })
}

/// Reads the [`Hello`] of the line `first`: an error when it is of
/// another version, or not a hello. The error shows no part of the
/// line: it can hold a secret.
fn hello(first: &str) -> Result<Ask, String> {
    #[derive(Deserialize)]
    struct Version {
        protocol: u32,
    }
    match serde_json::from_str::<Version>(first) {
        Ok(Version { protocol }) if protocol != PROTOCOL => {
            return Err(text::daemon_protocol(protocol, PROTOCOL));
        }
        Ok(_) => {}
        Err(_) => return Err(text::DAEMON_NO_HELLO.into()),
    }
    serde_json::from_str::<Hello>(first)
        .map(|hello| hello.ask)
        .map_err(|_| text::DAEMON_NO_HELLO.into())
}

/// The answer to an ask of the relay that `done` did: [`Say::Done`], or
/// [`Say::Failed`] with why.
fn done_or_failed(done: Result<(), &str>) -> Say {
    match done {
        Ok(()) => Say::Done,
        Err(why) => Say::Failed {
            error: why.to_owned(),
        },
    }
}

/// Reads the [`SessionAsk`] of the line `first` on the socket of a
/// session: an error when its version is not [`compatible`], or when it
/// is not an ask. The error shows no part of the line.
fn session_hello(first: &str) -> Result<SessionAsk, String> {
    #[derive(Deserialize)]
    struct Version {
        protocol: u32,
    }
    match serde_json::from_str::<Version>(first) {
        Ok(Version { protocol }) if !compatible(protocol) => {
            return Err(text::daemon_protocol(protocol, PROTOCOL));
        }
        Ok(_) => {}
        Err(_) => return Err(text::DAEMON_NO_HELLO.into()),
    }
    serde_json::from_str::<SessionAsk>(first).map_err(|_| text::DAEMON_NO_HELLO.into())
}

/// The longest time that `riff` waits for the daemon of the unit while
/// systemd starts it ([`Client::connect`]).
pub const START_WAIT: Duration = Duration::from_secs(5);

/// True when the state `state` of `systemctl is-active` is of a unit
/// that runs or starts: its daemon answers soon.
///
/// ```
/// assert!(riff::daemon::starts("active\n"));
/// assert!(riff::daemon::starts("activating"));
/// assert!(!riff::daemon::starts("inactive"));
/// assert!(!riff::daemon::starts("failed"));
/// ```
pub fn starts(state: &str) -> bool {
    matches!(state.trim(), "active" | "activating" | "reloading")
}

/// True when the daemon of this machine has a unit that runs or starts.
/// With `RIFF_HOME` or `RIFF_DATA`, the daemon is not the daemon of the
/// unit: false.
fn unit_starts() -> bool {
    use crate::service::ServiceManager;
    crate::run::machine_data()
        && crate::platform::service_manager()
            .and_then(|unit| unit.state())
            .is_ok_and(|state| starts(&state))
}

/// A connection of `riff` to the daemon.
pub struct Client {
    lines: Lines<BufReader<OwnedReadHalf>>,
    write: OwnedWriteHalf,
}

impl Client {
    /// Connects to the daemon in the folder `dir`. While systemd starts
    /// the unit of the daemon, it tries again for [`START_WAIT`]: the
    /// daemon listens a short time after its start (01M5MS2T8VY8NX4VBMQTCKWDKH). With no
    /// daemon, the error says how to start it.
    pub async fn connect(dir: &Path) -> Result<Client> {
        let started = std::time::Instant::now();
        let mut waits: Option<bool> = None;
        let conn = loop {
            match connect_in(dir, SOCKET).await {
                Ok(conn) => break conn,
                Err(_)
                    if started.elapsed() < START_WAIT && *waits.get_or_insert_with(unit_starts) =>
                {
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
                Err(_) => bail!("{}", text::daemon_none(&socket(dir))),
            }
        };
        let (read, write) = conn.into_split();
        Ok(Client {
            lines: BufReader::new(read).lines(),
            write,
        })
    }

    async fn line(&mut self, value: &impl Serialize) -> Result<()> {
        let mut line = serde_json::to_string(value)?;
        line.push('\n');
        self.write.write_all(line.as_bytes()).await?;
        Ok(())
    }

    /// Sends the ask `ask`: the first line of the connection.
    pub async fn ask(&mut self, ask: Ask) -> Result<()> {
        self.line(&Hello {
            protocol: PROTOCOL,
            ask,
        })
        .await
    }

    /// Asks the daemon to stop the session of this connection.
    pub async fn stop(&mut self) -> Result<()> {
        self.line(&Then::Stop).await
    }

    /// Tells the daemon that the terminal of the takeover of this
    /// connection ended: the session goes on.
    pub async fn go_on(&mut self) -> Result<()> {
        self.line(&Then::GoOn).await
    }

    /// The next line of the daemon, or `None` when the daemon closed
    /// the connection. A line that this riff cannot read gives the error
    /// [`Unreadable`].
    pub async fn next(&mut self) -> Result<Option<Say>> {
        match self.lines.next_line().await? {
            Some(line) => match serde_json::from_str(&line) {
                Ok(say) => Ok(Some(say)),
                Err(e) => Err(Unreadable::of(&line, &e).into()),
            },
            None => Ok(None),
        }
    }
}

/// A line of the daemon that this riff cannot read (#1856): the daemon
/// runs, and it answers in another shape, for example a daemon of another
/// riff.
#[derive(Debug)]
pub struct Unreadable {
    /// Why this riff cannot read the line.
    pub fault: String,
    /// The field `build` of the line, when it names one: a status of
    /// another shape names it too.
    pub build: Option<String>,
}

impl Unreadable {
    /// The line `line`, which gave the fault `fault`.
    ///
    /// ```
    /// let line = r#"{"say":"status","pid":"724","build":"4.14.0 aaaa 2026-11-06T10:00:00Z"}"#;
    /// let fault = serde_json::from_str::<riff::daemon::Say>(line).unwrap_err();
    /// let unreadable = riff::daemon::Unreadable::of(line, &fault);
    /// assert_eq!(unreadable.build.as_deref(), Some("4.14.0 aaaa 2026-11-06T10:00:00Z"));
    /// assert!(unreadable.fault.contains("invalid type: string \"724\""), "{}", unreadable.fault);
    /// assert_eq!(riff::daemon::Unreadable::of("{", &fault).build, None);
    /// ```
    pub fn of(line: &str, fault: &serde_json::Error) -> Unreadable {
        let build = serde_json::from_str::<Value>(line)
            .ok()
            .and_then(|value| value.get("build")?.as_str().map(str::to_owned));
        Unreadable {
            fault: fault.to_string(),
            build,
        }
    }
}

impl std::fmt::Display for Unreadable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "the riff daemon said a line that riff cannot read: {}",
            self.fault
        )
    }
}

impl std::error::Error for Unreadable {}

/// Says each line of `done` and [`Say::Done`], or [`Say::Failed`].
fn say_lines(out: &Out, done: Result<Vec<String>>) {
    match done {
        Ok(lines) => {
            for text in lines {
                out.say(Say::Line { text });
            }
            out.say(Say::Done);
        }
        Err(e) => out.say(Say::Failed {
            error: format!("{e:#}"),
        }),
    }
}

/// The state of the daemon in the folder `dir`. `riff daemon status`,
/// `riff lead start`, and the loop of the daemon that sets its status and
/// sends its facts ([`remote::serve`]) read it here. So a line that riff
/// cannot read stops each of them (01M74BVSFDAE67FA1PRYK7E2PN).
pub async fn status(dir: &Path) -> Result<Status> {
    let mut client = Client::connect(dir).await?;
    client.ask(Ask::Status).await?;
    match client.next().await? {
        Some(Say::Status(status)) => Ok(*status),
        Some(Say::Failed { error }) => bail!("{error}"),
        _ => bail!("{}", text::DAEMON_GONE),
    }
}

/// The status line of a daemon whose wave waits (#1855): the verify of
/// item 724 waits for the pull request #728. The lead of
/// `como-technologies/riff` runs on the host.
#[cfg(test)]
pub(crate) const A_WAIT: &str = concat!(
    r#"{"say":"status","pid":4242,"build":"b","since_ms":0,"dir":"/d","#,
    r#""sessions":[{"name":"riff-lead-como-technologies-riff","session":"l1","#,
    r#""item":"lead","image":"img","since_ms":0,"phase":"terminal","lead":true}],"#,
    r#""waves":[{"repo":"como-technologies/strata","word":"no free work now","#,
    r#""waits":{"724":728}}]}"#,
);

/// A daemon in the folder `dir` that answers one connection with the
/// line `line` after the hello, for a test of a reader of the daemon.
#[cfg(test)]
pub(crate) async fn says_once(dir: &Path, line: &'static str) -> JoinHandle<()> {
    let listener = listen(dir).await.unwrap();
    tokio::spawn(async move {
        let (conn, _) = listener.accept().await.unwrap();
        let (read, mut write) = conn.into_split();
        let _hello = BufReader::new(read).lines().next_line().await;
        write
            .write_all(format!("{line}\n").as_bytes())
            .await
            .unwrap();
    })
}

/// The longest wait of the look of the rollout for the status of the
/// daemon ([`status_within`], 01M558EY88CACNZ55FWMRT8RP7).
pub const STATUS_WAIT: Duration = Duration::from_secs(5);

/// The variable that gives [`answer_wait`] in milliseconds. Only a test
/// sets it.
///
/// ```
/// assert_eq!(riff::daemon::ANSWER_VAR, "RIFF_DAEMON_ANSWER_MS");
/// ```
pub const ANSWER_VAR: &str = "RIFF_DAEMON_ANSWER_MS";

/// The longest wait of `riff ps` and `riff daemon status` for each
/// answer of the daemon, on the host and in a container (#1923,
/// 01M7AZENPBNJ530XH0TNZPNSM9): [`facts::DAEMON_WAIT`], or the
/// milliseconds of [`ANSWER_VAR`].
///
/// ```
/// assert_eq!(riff::daemon::answer_wait(), riff::daemon::facts::DAEMON_WAIT);
/// ```
pub fn answer_wait() -> Duration {
    std::env::var(ANSWER_VAR)
        .ok()
        .and_then(|ms| ms.parse().ok())
        .map_or(facts::DAEMON_WAIT, Duration::from_millis)
}

/// The answer `answer` of the daemon, with the time limit `limit`. At
/// the limit, it gives the error [`text::daemon_silent`].
///
/// ```
/// use std::time::Duration;
///
/// # tokio::runtime::Runtime::new().unwrap().block_on(async {
/// let limit = Duration::from_millis(10);
/// let silent = std::future::pending::<anyhow::Result<()>>();
/// let error = riff::daemon::within(limit, silent).await.unwrap_err();
/// assert_eq!(error.to_string(), "The riff daemon gave no answer in 0.01 s.");
/// assert_eq!(riff::daemon::within(limit, async { Ok(7) }).await.unwrap(), 7);
/// # });
/// ```
pub async fn within<T>(limit: Duration, answer: impl Future<Output = Result<T>>) -> Result<T> {
    tokio::time::timeout(limit, answer)
        .await
        .map_err(|_| anyhow!("{}", text::daemon_silent(limit)))?
}

/// [`status`], with the time limit `limit`. A daemon that takes the
/// connection and gives no answer in `limit`, for example a status that
/// waits on a lock, gives an error: it stops no caller.
pub async fn status_within(dir: &Path, limit: Duration) -> Result<Status> {
    within(limit, status(dir)).await
}

/// The riff processes of the daemon in the folder `dir`, as `riff ps`
/// asks them (#1610).
pub async fn ps(dir: &Path) -> Result<crate::ps::Ps> {
    let mut client = Client::connect(dir).await?;
    client.ask(Ask::Ps).await?;
    match client.next().await? {
        Some(Say::Ps(ps)) => Ok(*ps),
        Some(Say::Failed { error }) => bail!("{error}"),
        _ => bail!("{}", text::DAEMON_GONE),
    }
}

/// [`ps`], with the time limit `limit` (#1923).
pub async fn ps_within(dir: &Path, limit: Duration) -> Result<crate::ps::Ps> {
    within(limit, ps(dir)).await
}

/// The line of the state `state` of the unit of `manager`, with the way
/// to start it and to see its log (01M6Z4A521PMRBK1R1E7NNADCQ).
fn unit_state(manager: &impl crate::service::ServiceManager, state: &str) -> String {
    text::daemon_unit_state(&manager.unit_name(), state, &manager.log_command())
}

/// The build of the daemon in the folder `dir`, as its status names it.
/// A status of another shape names it too ([`Unreadable`]). `None` when
/// the daemon does not answer in `limit`, or names no build.
async fn daemon_build(dir: &Path, limit: Duration) -> Option<String> {
    match status_within(dir, limit).await {
        Ok(status) => Some(status.build),
        Err(e) => e.downcast::<Unreadable>().ok()?.build,
    }
}

/// The lines of `riff daemon status` and `riff ps` when the daemon in
/// the folder `dir` gave no answer that this riff can read, with the
/// error `e`. A daemon that runs and answers in a shape that this riff
/// cannot read gives one line, [`text::daemon_unreadable`], with the
/// build of the daemon from its status (#1856,
/// 01M74BPK605BKMRRBQAFJE6CZZ). It waits for that status at most
/// `limit` (#1923). Else the lines are `e`, and the state of the unit of
/// `manager` with the way to start it.
pub async fn no_answer(
    dir: &Path,
    e: &anyhow::Error,
    manager: &impl crate::service::ServiceManager,
    limit: Duration,
) -> Vec<String> {
    if let Some(unreadable) = e.downcast_ref::<Unreadable>() {
        let theirs = match &unreadable.build {
            Some(build) => Some(build.clone()),
            None => daemon_build(dir, limit).await,
        };
        return vec![text::daemon_unreadable(
            &unreadable.fault,
            &Build::this(),
            theirs.as_deref(),
            &manager.log_command(),
        )];
    }
    let state = match manager.state() {
        Ok(state) => unit_state(manager, &state),
        Err(e) => format!("{e:#}"),
    };
    vec![format!("{e:#}"), state]
}

/// `riff ps` on the host: prints the tree of the processes in `width`
/// columns, and gives the exit code. When no daemon answers in `limit`,
/// it says so, shows the state of the unit with the way to start it,
/// and gives 1 ([`no_answer`], #1923).
pub async fn show_ps(
    dir: &Path,
    manager: &impl crate::service::ServiceManager,
    width: usize,
    limit: Duration,
) -> i32 {
    match ps_within(dir, limit).await {
        Ok(ps) => {
            print!("{}", crate::ps::draw(&ps, width));
            0
        }
        Err(e) => {
            for line in no_answer(dir, &e, manager, limit).await {
                eprintln!("{line}");
            }
            1
        }
    }
}

/// Asks the daemon in the folder `dir` to have the image `image`. It
/// shows each line of the daemon with `show`.
pub async fn image(dir: &Path, image: &str, show: impl FnMut(&str)) -> Result<()> {
    let ask = Ask::Image {
        image: image.into(),
    };
    ask_done(dir, ask, show).await
}

/// Sends `ask` to the daemon in the folder `dir`, shows each line of
/// the daemon with `show`, and waits for [`Say::Done`].
pub async fn ask_done(dir: &Path, ask: Ask, mut show: impl FnMut(&str)) -> Result<()> {
    let mut client = Client::connect(dir).await?;
    client.ask(ask).await?;
    loop {
        match client.next().await? {
            Some(Say::Line { text }) => show(&text),
            Some(Say::Done) => return Ok(()),
            Some(Say::Failed { error }) => bail!("{error}"),
            _ => bail!("{}", text::DAEMON_GONE),
        }
    }
}

/// `riff daemon sweep`: asks the daemon in the folder `dir` to sweep the
/// folders of its sessions now ([`Ask::Sweep`],
/// 01M53NJ5Y2CMY5MWF9328KW7DE). It prints each line of the daemon.
pub async fn ask_sweep(dir: &Path) -> Result<()> {
    ask_done(dir, Ask::Sweep, |line| println!("{line}")).await
}

/// `riff daemon events NAME`: shows each event of the live session in
/// the container `name` from its start, as `riff run` does, and each new
/// one until the end of the session (01M4ZKX0KMS58NR2E9AF8229A8). A
/// Ctrl-C ends the view: the session goes on. It gives the exit code: 1
/// when the session failed.
pub async fn show_events(dir: &Path, name: &str) -> Result<i32> {
    let failed = follow_events(
        dir,
        name,
        |line| println!("{line}"),
        |line| eprintln!("{line}"),
    )
    .await?;
    Ok(i32::from(failed))
}

/// Follows the live session in the container `name` of the daemon in
/// the folder `dir` from its start, up to its end
/// (01M4ZKX0KMS58NR2E9AF8229A8): the code of `riff daemon events NAME`
/// and of the Session log of the TUI. It gives each line of its events
/// as `riff run` shows them, each line of the daemon about the session
/// and the line of its end to `out`, and each line of the stderr of the
/// session to `err`. It gives true when the session failed.
pub async fn follow_events(
    dir: &Path,
    name: &str,
    mut out: impl FnMut(&str),
    mut err: impl FnMut(&str),
) -> Result<bool> {
    let mut client = Client::connect(dir).await?;
    client
        .ask(Ask::Follow {
            name: name.into(),
            after: 0,
        })
        .await?;
    let mut view = crate::run::View::default();
    loop {
        match client.next().await? {
            Some(Say::Event { line, .. }) => {
                for shown in view.shown(&line) {
                    out(&shown);
                }
            }
            Some(Say::Stderr { line }) => err(&line),
            Some(Say::Line { text }) => out(&text),
            Some(Say::Ended(ended)) => {
                out(&text::daemon_session_ends(name, ended.code));
                return Ok(ended.failed);
            }
            Some(Say::Failed { error }) => bail!("{error}"),
            Some(_) => {}
            None => bail!("{}", text::DAEMON_GONE),
        }
    }
}

/// `riff daemon`: runs the daemon of this machine until a SIGTERM or a
/// SIGINT. It takes up each session that runs ([`Daemon::recover`]).
/// The stop stops no session (01M4ZDTVH57VE77YT20G65A4BQ). Its runtime
/// is the runtime of this OS ([`crate::runtime::here`]): on macOS, it
/// starts no session (01M6Z49R87D50VD4RS0BP641MM). It asks the OS keyring
/// for no unlock prompt, also for its `gh` (01M77AB7XZV8KG8RRZ8C6R5A8X),
/// and for the `gh` that its `git` starts for a credential
/// ([`crate::git_credential`], 01M78TSH2VNHA75RR1HXC5Z27G).
pub async fn serve_here() -> Result<()> {
    // Only a command that a person types asks for the prompt.
    riff_client::secrets::ask_no_prompt();
    // Its working folder can be the work tree of another repository
    // (01M58AW5SBG3ZP7149ZY66VTYW).
    crate::auto_update::no_place();
    let dir = dir()?;
    let listener = listen(&dir).await?;
    // A log file of its own, with a size cap, where the journal can
    // rotate (#1858). Only the daemon that holds the socket writes it.
    let tee = if crate::platform::service_manager()
        .is_ok_and(|m| crate::service::ServiceManager::keeps_log(&m))
    {
        log::tee(&dir)
            .inspect_err(|e| eprintln!("riff daemon: {e:#}"))
            .ok()
    } else {
        None
    };
    let served = serve_on(dir, listener).await;
    if let Some(tee) = tee {
        tee.end();
    }
    served
}

/// The body of [`serve_here`]: the daemon in the folder `dir`, on
/// `listener`, until a SIGTERM or a SIGINT.
async fn serve_on(dir: PathBuf, listener: UnixListener) -> Result<()> {
    use tokio::signal::unix::{SignalKind, signal};
    let mut term = signal(SignalKind::terminate())?;
    let mut int = signal(SignalKind::interrupt())?;
    let daemon = Daemon::new(crate::runtime::here(), dir.clone())?.with_again(again_here());
    let daemon = Arc::new(daemon);
    let status = daemon.status().await;
    println!(
        "{}",
        text::daemon_listens(&socket(&dir), status.pid, &status.build)
    );
    daemon.parts_start();
    daemon.recover().await;
    daemon.run_waves();
    daemon.serve_repos();
    daemon.sweep_every();
    daemon.disk_every();
    daemon.stale_every();
    daemon.leads_again_every();
    daemon.watch_every(crate::watches::every());
    // The steps of an update of this release: the rules of Claude
    // Code, the unit, the images (01M51QFPJAABDP1V7WFY8NQR60).
    let steps = dir.clone();
    tokio::spawn(async move {
        crate::update_steps::at_start(&crate::runtime::here(), &steps).await;
    });
    // A new riff on disk (01M517BTP6BAGTRBYWPX9GPVE0).
    if let Ok(manager) = crate::platform::service_manager() {
        let daemon = daemon.clone();
        tokio::spawn(async move {
            let old = || old_here(&manager);
            let restart = || crate::service::ServiceManager::try_restart(&manager);
            daemon.restart_when_old(old, restart).await;
        });
    }
    let stop = async move {
        tokio::select! {
            _ = term.recv() => {}
            _ = int.recv() => {}
        }
    };
    daemon.clone().serve(listener, stop).await?;
    let _ = std::fs::remove_file(socket(&dir));
    println!("{}", text::DAEMON_STOPS);
    Ok(())
}

/// The new start of the daemon of this machine on a new riff, for
/// `riff daemon restart` ([`remote::Again`]): the service manager, as
/// [`Daemon::restart_when_old`] does. With no service manager, for
/// example with no home, it never runs an old riff.
fn again_here() -> remote::Again {
    match crate::platform::service_manager() {
        Ok(manager) => {
            let manager = Arc::new(manager);
            let old = manager.clone();
            remote::Again {
                old: Box::new(move || old_here(&*old)),
                restart: Box::new(move || crate::service::ServiceManager::try_restart(&*manager)),
            }
        }
        Err(e) => {
            let why = format!("{e:#}");
            remote::Again {
                old: Box::new(|| false),
                restart: Box::new(move || bail!("{why}")),
            }
        }
    }
}

/// `riff daemon end NAME`: asks the daemon in the folder `dir` to free
/// the item of the session in the container `name` and to stop it
/// (01M579Z9VRD12FRK6DSYVKDHQB). It gives each line of the daemon to
/// `show`: the CLI prints it, and the Sessions tab of the TUI shows it in
/// its note line.
pub async fn ask_end(dir: &Path, name: &str, show: impl FnMut(&str)) -> Result<()> {
    ask_done(dir, Ask::End { name: name.into() }, show).await
}

/// `riff daemon status`: shows the daemon in the folder `dir` and its
/// sessions, or, with no daemon, the state of its unit ([`no_answer`]).
/// It gives the exit code: 1 when no daemon answers in `limit` (#1923),
/// or when this riff cannot read its answer (01M4ZDTVNBKDM64043GGWQEV4S).
pub async fn show_status(
    dir: &Path,
    manager: &impl crate::service::ServiceManager,
    limit: Duration,
) -> i32 {
    match status_within(dir, limit).await {
        Ok(status) => {
            print!("{}", text::daemon_status(&status, now_ms()));
            println!("{}", crate::compile_cache::shown());
            0
        }
        Err(e) => {
            for line in no_answer(dir, &e, manager, limit).await {
                println!("{line}");
            }
            1
        }
    }
}

/// `riff daemon install`: installs the unit of the daemon with
/// `manager`, starts it again, and waits up to `wait` for the daemon in
/// the folder `dir` to answer (01M4ZDTVK74596M0ZA46N51NKV). On a host with
/// a desktop ([`ServiceManager::desktop`](crate::service::ServiceManager::desktop)),
/// the unit starts after the desktop of each login
/// (01M77AB12JTJAEEAND02DNK9NG).
pub async fn install(
    manager: &impl crate::service::ServiceManager,
    unit: &crate::service::Unit,
    dir: &Path,
    wait: Duration,
) -> Result<()> {
    if !crate::run::machine_data() {
        bail!("{}", text::DAEMON_INSTALL_RIFF_HOME);
    }
    let unit = crate::service::Unit {
        desktop: manager.desktop(),
        ..unit.clone()
    };
    let path = manager.install(&unit)?;
    println!("{}", text::daemon_installed(&path));
    let start = std::time::Instant::now();
    loop {
        if let Ok(status) = status(dir).await {
            println!("{}", text::daemon_runs(&status));
            return Ok(());
        }
        if start.elapsed() >= wait {
            let state = manager.state().unwrap_or_else(|e| format!("{e:#}"));
            bail!(
                "{}",
                text::daemon_no_answer(
                    &manager.unit_name(),
                    &state,
                    &socket(dir),
                    &manager.log_command()
                )
            );
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// `riff daemon uninstall`: stops the daemon, and removes its unit with
/// `manager` (01M501M0T0JBWGMMHCT7HT95T9). It keeps the folder of the
/// daemon and each container. It gives the line for the person.
pub fn uninstall(
    manager: &impl crate::service::ServiceManager,
    unit_path: &Path,
) -> Result<String> {
    if !crate::run::machine_data() {
        bail!("{}", text::DAEMON_UNINSTALL_RIFF_HOME);
    }
    Ok(match manager.uninstall()? {
        Some(path) => text::daemon_uninstalled(&path),
        None => text::daemon_not_installed(unit_path),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::HIDDEN;
    use crate::runtime::{Exit, Fake};
    use crate::service::{ServiceManager, Unit};
    use tokio::sync::oneshot;

    pub(super) const IMAGE: &str = "localhost/riff-session:latest";

    /// The events of one turn of a fake `claude`, with a token in a
    /// tool result.
    const TURN: [&str; 3] = [
        r#"{"type":"system","subtype":"init","model":"m","permissionMode":"auto"}"#,
        r#"{"type":"user","message":{"content":[{"type":"tool_result","is_error":true,"content":"gho_secret1"}]}}"#,
        r#"{"type":"result","subtype":"success","is_error":false,"num_turns":1}"#,
    ];

    pub(super) fn me(name: &str) -> SessionUri {
        format!("riff://mike@thelio/como-technologies/riff?session={name}-session#issue-1")
            .parse()
            .unwrap()
    }

    /// The person of the session `me`: its user in its place, with no
    /// session ID.
    fn person_of(me: &SessionUri) -> SessionUri {
        let user = riff_core::name::Who::new(me.who().user(), None).unwrap();
        SessionUri::new(user, me.place().clone())
    }

    fn spec(name: &str, clone: &Path) -> SessionSpec {
        SessionSpec {
            name: name.into(),
            image: IMAGE.into(),
            home: "/home/mike".into(),
            workdir: clone.to_owned(),
            binds: vec![Bind {
                source: Source::Path(clone.to_owned()),
                target: clone.to_owned(),
                write: true,
            }],
            env: vec![Env::Host(crate::claude_token::VAR.into())],
            memory: "8g".into(),
            cpus: 4,
            command: vec!["claude".into()],
        }
    }

    /// `spec` with the plan of the clone at `clone` of a session of `riff
    /// run --no-github`: the daemon asks for no token ([`Start::no_github`]).
    fn no_github(mut spec: SessionSpec, clone: &Path) -> SessionSpec {
        use crate::session_clone::{Checkout, Origin, Plan, REFS, VAR};
        let plan = Plan {
            path: clone.to_owned(),
            origin: Origin::github("o/r").unwrap(),
            main: "/src/r/.git".into(),
            refs: clone.with_file_name(REFS),
            base: "main".parse().unwrap(),
            checkout: Checkout::Branch {
                name: "worktree-issue-12".parse().unwrap(),
                earlier: false,
                no_github: true,
            },
        };
        spec.env
            .push(Env::Value(VAR.into(), plan.to_var().unwrap()));
        spec
    }

    /// A daemon on `fake` in a temp folder, with a session folder for
    /// each session.
    pub(super) struct Here {
        pub(super) root: tempfile::TempDir,
        pub(super) dir: PathBuf,
        pub(super) fake: Fake,
        quiet: Duration,
        keep_end: Duration,
        grace: Option<Duration>,
        world: Option<Arc<dyn World>>,
        /// True when `riff update` replaced the binary of the daemon
        /// (01M6WBX2FT7Y9FV9VGGPDBKAHM).
        replaced: Arc<std::sync::atomic::AtomicBool>,
        pub(super) daemon: Arc<Daemon<Fake>>,
        stop: Option<oneshot::Sender<()>>,
        served: JoinHandle<Result<()>>,
    }

    /// A daemon on `fake` in the folder `dir`, which serves until its
    /// stop.
    type Served = (
        Arc<Daemon<Fake>>,
        oneshot::Sender<()>,
        JoinHandle<Result<()>>,
    );

    /// A static riff beside the folder `dir` of a daemon, for its
    /// sessions: the riff of a test is not static.
    fn static_riff(dir: &Path) -> PathBuf {
        crate::release::fake_riff(&dir.with_file_name("static-riff"), None)
    }

    /// The time between two tries of a step that failed in the daemon of a
    /// test ([`Daemon::retry_every`]).
    const RETRY: Duration = Duration::from_millis(100);

    /// The riff-server of the daemon is `world` when it is given, else
    /// the riff-server of this machine.
    async fn serve_in(
        fake: &Fake,
        dir: &Path,
        (quiet, keep_end, grace): (Duration, Duration, Option<Duration>),
        world: Option<Arc<dyn World>>,
        replaced: Arc<std::sync::atomic::AtomicBool>,
    ) -> Served {
        let listener = listen(dir).await.unwrap();
        riff_client::secrets::mock_store();
        let mut daemon = Daemon::new(fake.clone(), dir.to_owned())
            .unwrap()
            .with_quiet(quiet)
            .with_keep_end(keep_end)
            .with_retry_every(RETRY)
            .with_relay(static_riff(dir))
            // The free memory and the free disk of the host that runs the
            // test do not count: a Mac of the CI has less than the floor.
            .with_memory(Arc::new(|| None))
            .with_disk(Arc::new(|_| None))
            .with_own_replaced(Arc::new(move || {
                replaced.load(std::sync::atomic::Ordering::SeqCst)
            }));
        if let Some(world) = world {
            daemon = daemon.with_world(world);
        }
        if let Some(grace) = grace {
            daemon = daemon.with_grace(grace);
        }
        let daemon = Arc::new(daemon);
        let (stop, stopped) = oneshot::channel::<()>();
        let served = tokio::spawn(daemon.clone().serve(listener, async {
            let _ = stopped.await;
        }));
        (daemon, stop, served)
    }

    impl Here {
        pub(super) async fn new(fake: Fake) -> Here {
            Here::with_quiet(fake, QUIET_LIMIT).await
        }

        /// A daemon on `fake` with the quiet limit `quiet`.
        async fn with_quiet(fake: Fake, quiet: Duration) -> Here {
            Here::with_world(fake, quiet, None).await
        }

        /// A daemon on `fake` with the quiet limit `quiet` and the
        /// riff-server of `world`.
        pub(super) async fn with_world(
            fake: Fake,
            quiet: Duration,
            world: Option<Arc<dyn World>>,
        ) -> Here {
            Here::with_keep_end(fake, (quiet, KEEP_END), world).await
        }

        /// A daemon on `fake` with the quiet limit and the keep of the
        /// end of a session of `times`, and the riff-server of `world`.
        async fn with_keep_end(
            fake: Fake,
            times: (Duration, Duration),
            world: Option<Arc<dyn World>>,
        ) -> Here {
            let (quiet, keep_end) = times;
            Here::with_times(fake, (quiet, keep_end, None), world).await
        }

        /// A daemon on `fake` with the quiet limit `quiet` and the grace
        /// `grace` of the sessions of a wave.
        async fn with_grace(fake: Fake, quiet: Duration, grace: Duration) -> Here {
            Here::with_times(fake, (quiet, KEEP_END, Some(grace)), None).await
        }

        /// A daemon on `fake` with the quiet limit, the keep of the end
        /// of a session and the grace of `times`, and the riff-server of
        /// `world`.
        async fn with_times(
            fake: Fake,
            times: (Duration, Duration, Option<Duration>),
            world: Option<Arc<dyn World>>,
        ) -> Here {
            let root = tempfile::tempdir().unwrap();
            let dir = dir_in(root.path());
            let replaced = Arc::default();
            let (daemon, stop, served) =
                serve_in(&fake, &dir, times, world.clone(), Arc::clone(&replaced)).await;
            let (quiet, keep_end, grace) = times;
            Here {
                root,
                dir,
                fake,
                quiet,
                keep_end,
                grace,
                world,
                replaced,
                daemon,
                stop: Some(stop),
                served,
            }
        }

        /// Stops the daemon, when it runs, and starts a new one in the same
        /// folder.
        async fn restart(&mut self) {
            if self.stop.is_some() {
                self.stop().await;
            }
            let times = (self.quiet, self.keep_end, self.grace);
            let (daemon, stop, served) = serve_in(
                &self.fake,
                &self.dir,
                times,
                self.world.clone(),
                self.replaced.clone(),
            )
            .await;
            self.daemon = daemon;
            self.stop = Some(stop);
            self.served = served;
        }

        /// The [`Start`] of the session `name` of `item`.
        pub(super) fn start(&self, name: &str, item: &str) -> Start {
            start_in(self.root.path(), name, item)
        }

        /// Starts `start` as the daemon starts the session of a wave: with
        /// a job. Gives the name of the session, the task that ends with it,
        /// and what the daemon says, after the line `Started`.
        async fn launched(
            &self,
            start: Start,
        ) -> (String, JoinHandle<Record>, mpsc::UnboundedReceiver<Say>) {
            let job = Job {
                wave: Wave {
                    repo: "o/r".into(),
                    main: self.root.path().to_owned(),
                    server: start.server.clone(),
                    host: "h".into(),
                },
                work: crate::wave::Work::Build { issue: 12 },
            };
            let (out, mut said) = Out::keep();
            let daemon = self.daemon.clone();
            let task =
                tokio::spawn(
                    async move { daemon.launch(start, Some(job), None, None, &out).await },
                );
            loop {
                match said.recv().await {
                    Some(Say::Started { name, .. }) => return (name, task, said),
                    Some(Say::Failed { error }) => panic!("{error}"),
                    other => assert!(other.is_some(), "no start"),
                }
            }
        }

        /// Asks the daemon to start `start`. Gives the client after the
        /// line `Started`.
        pub(super) async fn started(&self, start: Start) -> (Client, String) {
            let mut client = Client::connect(&self.dir).await.unwrap();
            client.ask(Ask::Start(Box::new(start))).await.unwrap();
            loop {
                match client.next().await.unwrap() {
                    // A lead with no token on GitHub hears the fix first
                    // (01M6Z87JTXW0Y99X08VHA2SSSR).
                    Some(Say::Line { .. }) => {}
                    Some(Say::Started { name, socket }) => {
                        assert_eq!(socket, session_dir(&self.dir, &name));
                        return (client, name);
                    }
                    other => panic!("{other:?}"),
                }
            }
        }

        /// [`Here::start`], for a session that asks riff-server for its
        /// token on GitHub ([`World::github_token`]).
        pub(super) fn start_asking(&self, name: &str, item: &str) -> Start {
            let mut start = self.start(name, item);
            let plan = |e: &Env| matches!(e, Env::Value(n, _) if n == crate::session_clone::VAR);
            start.spec.env.retain(|e| !plan(e));
            start
        }

        pub(super) async fn stop(&mut self) {
            let _ = self.stop.take().unwrap().send(());
            (&mut self.served).await.unwrap().unwrap();
        }
    }

    /// The [`Start`] of the session `name` of `item`, with its folder in
    /// `root`.
    fn start_in(root: &Path, name: &str, item: &str) -> Start {
        let folder = root.join("sessions").join(name);
        let clone = folder.join("clone");
        std::fs::create_dir_all(&clone).unwrap();
        Start {
            session: format!("{name}-session"),
            item: item.into(),
            folder,
            // No ask for a token: the tests of the token take the plan out.
            spec: no_github(spec(name, &clone), &clone),
            start: "Do it.".into(),
            // A secret of the host, for example the token of claude.
            values: vec![(crate::claude_token::VAR.into(), "gho_secret1".into())],
            secrets: vec!["gho_secret1".into()],
            server: "http://127.0.0.1:1".into(),
            me: me(name),
            terminal: false,
            cause: None,
        }
    }

    /// The relay of a session, as the test plays it.
    struct Relay {
        lines: Lines<BufReader<OwnedReadHalf>>,
        write: OwnedWriteHalf,
    }

    impl Relay {
        /// Connects to the socket of the session in the folder `dir` as
        /// its relay, and gives the resume.
        async fn connect(dir: &Path, inputs: u64, closed: bool) -> (Relay, u64) {
            Relay::connect_as(
                dir,
                SessionAsk::Relay {
                    protocol: PROTOCOL,
                    inputs,
                    closed,
                    held: false,
                },
            )
            .await
        }

        /// Connects with the hello `hello`, and gives the resume.
        async fn connect_as(dir: &Path, hello: SessionAsk) -> (Relay, u64) {
            let conn = connect_in(dir, SOCKET).await.unwrap();
            let (read, write) = conn.into_split();
            let mut relay = Relay {
                lines: BufReader::new(read).lines(),
                write,
            };
            relay.send(&hello).await;
            match relay.next().await {
                Say::Resume { events } => (relay, events),
                other => panic!("{other:?}"),
            }
        }

        async fn send(&mut self, value: &impl Serialize) {
            let line = serde_json::to_string(value).unwrap();
            self.write
                .write_all(format!("{line}\n").as_bytes())
                .await
                .unwrap();
        }

        async fn next(&mut self) -> Say {
            let line = self.lines.next_line().await.unwrap().unwrap();
            serde_json::from_str(&line).unwrap()
        }

        /// Sends the event `seq`, and waits for its ack.
        async fn event(&mut self, seq: u64, line: &str) {
            self.send(&Up::Event {
                seq,
                line: line.into(),
            })
            .await;
            loop {
                match self.next().await {
                    Say::Ack { seq: acked } if acked >= seq => return,
                    Say::Ack { .. } | Say::Close => {}
                    other => panic!("{other:?}"),
                }
            }
        }

        /// Sends the exit, and waits for its ack.
        async fn exit(&mut self, seq: u64, code: i32) {
            self.exit_at(seq, code, None).await;
        }

        /// Sends the exit with the head `head` of the clone, and waits for
        /// its ack.
        async fn exit_at(&mut self, seq: u64, code: i32, head: Option<&str>) {
            self.send(&Up::Exit {
                seq,
                code: Some(code),
                head: head.map(str::to_owned),
            })
            .await;
            loop {
                match self.next().await {
                    Say::Ack { seq: acked } if acked == seq => return,
                    Say::Close | Say::Ack { .. } => {}
                    other => panic!("{other:?}"),
                }
            }
        }
    }

    /// Each line of `client` up to the end of the session.
    async fn to_the_end(client: &mut Client) -> (Vec<Say>, Option<Say>) {
        let mut said = Vec::new();
        while let Some(say) = client.next().await.unwrap() {
            match say {
                Say::Ended(_) | Say::Failed { .. } => return (said, Some(say)),
                say => said.push(say),
            }
        }
        (said, None)
    }

    /// Asks the socket of a session in the folder `dir` who it is, with
    /// the version `protocol`.
    async fn who_in(dir: &Path, protocol: u32) -> Say {
        let conn = connect_in(dir, SOCKET).await.unwrap();
        let (read, mut write) = conn.into_split();
        let hello = serde_json::to_string(&SessionAsk::Hello { protocol }).unwrap();
        write
            .write_all(format!("{hello}\n").as_bytes())
            .await
            .unwrap();
        let line = BufReader::new(read)
            .lines()
            .next_line()
            .await
            .unwrap()
            .unwrap();
        serde_json::from_str(&line).unwrap()
    }

    /// Asks `ask` on the socket of a session in the folder `dir`, and
    /// gives the answer, in at most [`LINE_WAIT`].
    async fn ask_in(dir: &Path, ask: &SessionAsk) -> Say {
        let asked = async {
            let conn = connect_in(dir, SOCKET).await.unwrap();
            let (read, mut write) = conn.into_split();
            let ask = serde_json::to_string(ask).unwrap();
            write
                .write_all(format!("{ask}\n").as_bytes())
                .await
                .unwrap();
            let line = BufReader::new(read)
                .lines()
                .next_line()
                .await
                .unwrap()
                .unwrap();
            serde_json::from_str(&line).unwrap()
        };
        tokio::time::timeout(LINE_WAIT, asked)
            .await
            .expect("no answer of the daemon in time")
    }

    /// Asks the socket of a session in the folder `dir` whether it is the
    /// lead, for the release cycle.
    async fn lead_in(dir: &Path) -> bool {
        let conn = connect_in(dir, SOCKET).await.unwrap();
        let (read, mut write) = conn.into_split();
        let ask = serde_json::to_string(&SessionAsk::Caller { protocol: PROTOCOL }).unwrap();
        write
            .write_all(format!("{ask}\n").as_bytes())
            .await
            .unwrap();
        let line = BufReader::new(read)
            .lines()
            .next_line()
            .await
            .unwrap()
            .unwrap();
        match serde_json::from_str(&line).unwrap() {
            Say::Caller { lead, .. } => lead,
            other => panic!("{other:?}"),
        }
    }

    /// The events of `said`.
    fn events(said: &[Say]) -> Vec<(u64, String)> {
        said.iter()
            .filter_map(|s| match s {
                Say::Event { seq, line } => Some((*seq, line.clone())),
                _ => None,
            })
            .collect()
    }

    /// The caps of a container: `--cpus` and `--memory`, as the daemon
    /// gives them to the runtime.
    fn caps(spec: &SessionSpec) -> (u32, &str) {
        (spec.cpus, spec.memory.as_str())
    }

    #[tokio::test]
    async fn each_new_container_gets_the_caps_of_the_host_and_keeps_them() {
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let (_first, first) = here
            .started(here.start("riff-issue-12-1a2b3c4d", "issue-12"))
            .await;
        let spec = here.fake.spec(&first).unwrap();
        assert_eq!(caps(&spec), (8, "8g"));
        // riff sets no build jobs (01M5SMW28KT5D5HPRH7KAZ8TVC).
        assert!(
            !spec
                .env
                .iter()
                .any(|e| matches!(e, Env::Value(n, _) if n == "CARGO_BUILD_JOBS"))
        );

        let change = crate::room::Change {
            cpus: Some(6),
            memory_gb: Some(12),
            ..crate::room::Change::default()
        };
        crate::room::set(&here.dir, change).unwrap();
        let (_second, second) = here
            .started(here.start("riff-issue-13-2b3c4d5e", "issue-13"))
            .await;
        let spec = here.fake.spec(&second).unwrap();
        assert_eq!(caps(&spec), (6, "12g"));
        // The session that runs keeps the caps of its start.
        let spec = here.fake.spec(&first).unwrap();
        assert_eq!(caps(&spec), (8, "8g"));
    }

    /// The claude command of the lead, of a work item and of a verify has
    /// `--effort xhigh` by default, and the level that `riff daemon limit`
    /// set for its role. A session that runs keeps its effort.
    #[tokio::test]
    async fn each_new_session_gets_the_effort_of_its_role() {
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let effort = |spec: &SessionSpec| {
            let at = spec.command.iter().position(|a| a == "--effort").unwrap();
            assert_eq!(spec.command[at - 1], "claude");
            spec.command[at + 1].clone()
        };
        let mut first = Vec::new();
        for (name, item) in [
            ("riff-lead-o-r", "lead"),
            ("riff-issue-12-1a2b3c4d", "issue-12"),
            ("riff-verify-issue-12-1a2b3c4d", "verify-issue-12"),
        ] {
            let (_c, id) = here.started(here.start(name, item)).await;
            first.push(id);
        }
        for id in &first {
            assert_eq!(effort(&here.fake.spec(id).unwrap()), "xhigh");
        }

        let change = crate::room::Change {
            sessions: Some(9),
            effort: Some(crate::room::Effort::High),
            effort_lead: Some(crate::room::Effort::Max),
            effort_verify: Some(crate::room::Effort::Low),
            ..crate::room::Change::default()
        };
        crate::room::set(&here.dir, change).unwrap();
        let mut levels = Vec::new();
        for (name, item) in [
            ("riff-lead-o-x", "lead"),
            ("riff-issue-13-2b3c4d5e", "issue-13"),
            ("riff-verify-issue-13-2b3c4d5e", "verify-issue-13"),
        ] {
            let (_c, id) = here.started(here.start(name, item)).await;
            levels.push(effort(&here.fake.spec(&id).unwrap()));
        }
        assert_eq!(levels, ["max", "high", "low"]);
        assert_eq!(effort(&here.fake.spec(&first[0]).unwrap()), "xhigh");
    }

    /// 01M57840K7SNPS243CYMYNYVFX, 01M57840R2HNXGP9B2ENSKTWD3.
    #[tokio::test]
    async fn an_added_mcp_server_is_in_the_mcp_config_of_each_new_session() {
        use crate::session_mcp::{self, VAR};
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let (_first, first) = here
            .started(here.start("riff-issue-12-1a2b3c4d", "issue-12"))
            .await;
        let spec = here.fake.spec(&first).unwrap();
        assert!(!spec.env.contains(&Env::Host(VAR.into())));
        assert_eq!(status(&here.dir).await.unwrap().mcp, ["riff"]);

        let person = serde_json::json!({
            "docs": {"type": "http", "url": "https://d", "headers": {"Authorization": "Bearer t1"}},
        });
        let names =
            session_mcp::add(&here.dir, "docs", person.as_object().unwrap(), |_| Ok(true)).unwrap();
        assert_eq!(names, ["riff", "docs"]);
        assert!(session_mcp::remove(&here.dir, "riff").is_err());
        let (_second, second) = here
            .started(here.start("riff-issue-13-2b3c4d5e", "issue-13"))
            .await;
        // The servers go beside the spec, as a token does.
        let spec = here.fake.spec(&second).unwrap();
        assert!(spec.env.contains(&Env::Host(VAR.into())));
        assert!(!format!("{spec:?}").contains("https://d"));
        let values = here.fake.values(&second);
        let (_, value) = values.iter().find(|(name, _)| name == VAR).unwrap();
        let config = crate::session_relay::mcp_config(
            RELAY_BIN.as_ref(),
            &session_mcp::from_var(Some(value)),
        );
        assert_eq!(config["mcpServers"]["docs"]["url"], "https://d");
        assert_eq!(
            config["mcpServers"]["riff"]["args"],
            serde_json::json!(["relay", "mcp"])
        );
        assert_eq!(status(&here.dir).await.unwrap().mcp, ["riff", "docs"]);
        // The session that runs keeps the servers of its start.
        assert!(here.fake.values(&first).iter().all(|(name, _)| name != VAR));
    }

    #[tokio::test]
    async fn a_session_runs_through_its_relay_and_ends_at_the_exit_of_the_relay() {
        let here = Here::new(Fake::default().with_image(IMAGE).with_events(["a note"])).await;
        let start = here.start("riff-issue-12-1a2b3c4d", "issue-12");
        let log = start.folder.join(EVENTS);
        let (mut client, name) = here.started(start).await;
        let socket = session_dir(&here.dir, &name);

        // The relay gets the start text, and the close after the result.
        let (mut relay, had) = Relay::connect(&socket, 0, false).await;
        assert_eq!(had, 0);
        assert_eq!(
            relay.next().await,
            Say::Input {
                line: user_line("Do it.")
            }
        );
        for (seq, line) in (1..).zip(TURN) {
            relay.event(seq, line).await;
        }
        assert!(
            serde_json::from_str::<Record>(
                &std::fs::read_to_string(record_path(&here.dir, &name)).unwrap()
            )
            .unwrap()
            .closed
        );
        relay.exit(4, 0).await;

        let (said, end) = to_the_end(&mut client).await;
        assert_eq!(
            end,
            Some(Say::Ended(Ended {
                code: Some(0),
                failed: false
            }))
        );
        // Each event, with no secret and its number, to riff and to the
        // log. The output of the container is a line of stderr.
        let lines = events(&said);
        assert_eq!(lines.len(), 3, "{said:?}");
        assert_eq!(lines.iter().map(|l| l.0).collect::<Vec<_>>(), [1, 2, 3]);
        assert!(lines[1].1.contains(HIDDEN) && !lines[1].1.contains("gho_secret1"));
        assert!(said.contains(&Say::Stderr {
            line: "a note".into()
        }));
        let logged: Vec<String> = lines.into_iter().map(|l| l.1).collect();
        assert_eq!(
            std::fs::read_to_string(&log).unwrap(),
            logged.join("\n") + "\n"
        );
        // The relay is the entrypoint: the riff of the daemon, with no
        // write, and the command of the spec after it. The riff of the
        // test daemon is a static fake.
        let spec = here.fake.spec(&name).unwrap();
        assert_eq!(
            spec.command,
            [
                "/opt/riff/riff",
                "relay",
                "--",
                "claude",
                "--effort",
                "xhigh"
            ]
        );
        assert!(spec.binds.contains(&Bind {
            source: Source::Path(static_riff(&here.dir)),
            target: RELAY_BIN.into(),
            write: false,
        }));
        // A secret of the host goes to the runtime beside the spec.
        assert_eq!(
            here.fake.values(&name),
            [(
                crate::claude_token::VAR.to_owned(),
                "gho_secret1".to_owned()
            )]
        );
        // The daemon owns the session no more: its socket and its record
        // are gone, and the input of the container closed.
        assert!(status(&here.dir).await.unwrap().sessions.is_empty());
        assert!(!socket.exists());
        assert!(!record_path(&here.dir, &name).exists());
        assert_eq!(here.fake.exit(&name), Some(Exit::SUCCESS));
    }

    /// 01M7GA96FQS4PR0X6RNPMCT2V5: the daemon writes the head of the clone
    /// that the exit of the relay gives in the file `head` of the folder of
    /// the session. A head that is no commit gives no file.
    #[tokio::test]
    async fn the_daemon_writes_the_head_of_the_exit_in_the_folder_of_the_session() {
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let commit = "1a2b3c4d5e6f7a8b9c0d1e2f3a4b5c6d7e8f9a0b";
        for (n, head, kept) in [(1, commit, Some(commit)), (2, "main", None)] {
            let start = here.start(&format!("riff-issue-{n}-1a2b3c4d"), &format!("issue-{n}"));
            let folder = start.folder.clone();
            let (mut client, name) = here.started(start).await;
            let socket = session_dir(&here.dir, &name);
            let (mut relay, _) = Relay::connect(&socket, 0, false).await;
            assert!(matches!(relay.next().await, Say::Input { .. }));
            relay.exit_at(1, 0, Some(head)).await;
            let (_, end) = to_the_end(&mut client).await;
            assert!(matches!(end, Some(Say::Ended(_))), "{end:?}");
            assert_eq!(sweep::head_of(&folder).as_deref(), kept);
        }
    }

    /// 01M8J1JY9DE593K1RCEXKN7JJ5: at the end of a work session and of a
    /// verify, the daemon removes the build `clone/target` of the folder
    /// of the session before it tells the end. The clone, the transcripts
    /// and the event log stay.
    #[tokio::test]
    async fn the_end_of_a_session_removes_the_build_of_its_clone() {
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let sessions = [
            ("riff-issue-1-1a2b3c4d", "issue-1"),
            ("riff-verify-issue-1-5e6f7a8b", "verify-issue-1"),
        ];
        for (name, item) in sessions {
            let start = here.start(name, item);
            let folder = start.folder.clone();
            let build = folder.join("clone/target/debug");
            std::fs::create_dir_all(&build).unwrap();
            std::fs::write(build.join("riff"), "a build").unwrap();
            std::fs::write(folder.join("clone/main.rs"), "fn main() {}\n").unwrap();
            std::fs::create_dir_all(folder.join("claude")).unwrap();
            std::fs::write(folder.join("claude/t.jsonl"), "{}\n").unwrap();
            let (mut client, name) = here.started(start).await;
            let socket = session_dir(&here.dir, &name);
            let (mut relay, _) = Relay::connect(&socket, 0, false).await;
            assert!(matches!(relay.next().await, Say::Input { .. }));
            relay.event(1, r#"{"type":"result"}"#).await;
            relay.exit(2, 0).await;
            let (_, end) = to_the_end(&mut client).await;
            assert!(matches!(end, Some(Say::Ended(_))), "{end:?}");
            assert!(!folder.join("clone/target").exists(), "{name}");
            for kept in ["clone/main.rs", "claude/t.jsonl", EVENTS] {
                assert!(folder.join(kept).is_file(), "{name}: {kept}");
            }
        }
    }

    /// A daemon on `fake` in a temp folder whose free disk is 400 GB, and 5
    /// GB in the folder `low` (01M7G43090V1F263GYK3GQEXCZ). It serves `o/r`
    /// on the host `thelio`.
    fn on_disk(fake: &Fake, root: &Path, low: &Path) -> Arc<Daemon<Fake>> {
        let low = low.to_owned();
        let disk: crate::room::DiskOf = Arc::new(move |folder: &Path| {
            let free_gb = if folder == low { 5 } else { 400 };
            Some(riff_client::machines::Disk {
                free_gb,
                total_gb: 500,
            })
        });
        let daemon = Daemon::new(fake.clone(), dir_in(root))
            .unwrap()
            .with_disk(disk)
            .with_cache(Arc::new(|| text::daemon_cache(Some(Ok(40 << 30)))));
        let wave = Wave {
            repo: "o/r".into(),
            main: root.into(),
            server: "http://127.0.0.1:1".into(),
            host: "thelio".into(),
        };
        remote::serve_in_file(daemon.dir(), &wave).unwrap();
        Arc::new(daemon)
    }

    /// 01M7G43090V1F263GYK3GQEXCZ: the disk of the storage of the runtime
    /// counts for the floor of free disk from the first look that the
    /// runtime says it. Until then, only the folders of the daemon count,
    /// and each look asks the runtime again.
    #[tokio::test]
    async fn the_disk_of_the_storage_of_podman_counts_for_the_floor() {
        let root = tempfile::tempdir().unwrap();
        let storage = root.path().join("containers/storage");
        let fake = Fake::default().with_image(IMAGE);
        let daemon = on_disk(&fake, root.path(), &storage);
        daemon.look_disk().await;
        let space = daemon.status().await.disk.unwrap();
        assert_eq!(space.disk.free_gb, 400, "no storage yet");
        assert!(daemon.news().take("o/r").is_empty());
        let limit = daemon.room().limit();
        assert_eq!(limit.room(0, None, Some(&space.disk)), Ok(()));

        // The runtime says its storage: its disk has the least free space.
        let _ = fake.with_storage(&storage);
        daemon.look_disk().await;
        let space = daemon.status().await.disk.unwrap();
        assert_eq!((space.folder, space.disk.free_gb), (storage, 5));
        let full = crate::room::Full::Disk {
            free_gb: 5,
            floor_gb: limit.disk_gb,
        };
        assert_eq!(limit.room(0, None, Some(&space.disk)), Err(full));
        assert_eq!(daemon.news().take("o/r").len(), 1, "one note");
    }

    /// 01M7G430FB68R1322AT8H94KYR: the daemon looks at the free disk by
    /// itself, at once: the lead gets the note of a low disk with no ask.
    #[tokio::test]
    async fn the_daemon_looks_at_the_free_disk_by_itself() {
        let root = tempfile::tempdir().unwrap();
        let daemon = on_disk(&Fake::default(), root.path(), &dir_in(root.path()));
        daemon.disk_every();
        let mut notes = Vec::new();
        until(|| {
            notes.extend(daemon.news().take("o/r"));
            !notes.is_empty()
        })
        .await;
        assert!(
            notes[0].starts_with("The disk of thelio is almost full: 5 GB free of 500 GB"),
            "{notes:?}"
        );
    }

    /// The longest wait of a test for a line of the daemon.
    const LINE_WAIT: Duration = Duration::from_secs(10);

    /// The next line of `client`, in [`LINE_WAIT`].
    async fn next_in_time(client: &mut Client) -> Say {
        tokio::time::timeout(LINE_WAIT, client.next())
            .await
            .expect("no line of the daemon in time")
            .unwrap()
            .expect("the daemon went away")
    }

    /// #2139, 01M7G824SYKB3BN2MN9A9JKAG0, 01M7GE3KYR7JZHDV5S7PKAZX57: the
    /// relay gives its key, then says its notes on the socket of the
    /// session. The daemon keeps each one as a line of the session: one
    /// line, with no control character and no secret, also a secret that a
    /// control character splits, and cut to [`NOTE_MAX`] characters. It
    /// keeps at most [`NOTES`], and gives the line of its log for each kept
    /// one. Past them, it says that it keeps no more. A note with a second
    /// key is no line, and the daemon says so. The same key again is done
    /// (01M7GJBESDBCHWB7SAT60JETEJ), and the record on disk has its seal
    /// before the answer. The hello of the relay after its key closes
    /// nothing: a note after it counts, as the note of the bundle after
    /// `claude`. The
    /// follower of the start gets the notes, and so does a follower after
    /// the end, as `riff daemon events NAME` shows them. A line of the
    /// output of the container is a line of stderr for the followers of
    /// now only, also one that reads as a note.
    #[tokio::test]
    async fn the_notes_of_the_relay_on_its_socket_are_lines_of_the_session_also_after_its_end() {
        let forged = text::relay(text::RELAY_BACK);
        let output = [forged.as_str(), "a line of claude"];
        let here = Here::new(Fake::default().with_image(IMAGE).with_events(output)).await;
        let start = here.start("riff-issue-12-1a2b3c4d", "issue-12");
        let (mut client, name) = here.started(start).await;
        let dir = session_dir(&here.dir, &name);
        let note = |line: &str, key: &NoteKey| SessionAsk::Note {
            protocol: PROTOCOL,
            line: line.into(),
            key: key.clone(),
        };
        let give = |key: &NoteKey| SessionAsk::NoteKey {
            protocol: PROTOCOL,
            key: key.clone(),
        };
        let failed = |error: &str| Say::Failed {
            error: error.into(),
        };
        let refused = failed(text::DAEMON_NOTE_REFUSED);

        // The relay gives its key as the first ask: its notes count, and
        // the record on disk has the seal. The same key again is done. A
        // second key does not count, and its notes are no lines.
        let key = NoteKey::random();
        assert_eq!(ask_in(&dir, &give(&key)).await, Say::Done);
        let record: Record =
            serde_json::from_slice(&std::fs::read(record_path(&here.dir, &name)).unwrap()).unwrap();
        assert_eq!(record.notes_key, Some(key.seal()));
        assert_eq!(ask_in(&dir, &give(&key)).await, Say::Done);
        let other = NoteKey::random();
        assert_eq!(
            ask_in(&dir, &give(&other)).await,
            failed(text::DAEMON_NOTE_KEY_TAKEN)
        );
        assert_eq!(
            ask_in(&dir, &note("riff relay: forged", &other)).await,
            refused
        );
        let clone = text::relay_clone_failed("git fetch -q --prune origin: fatal: no repo");
        assert_eq!(ask_in(&dir, &note(&clone, &key)).await, Say::Done);

        // The line of the log of the daemon, and the scrub of a secret
        // that a control character splits.
        let owned = here.daemon.lock().get(&name).cloned().unwrap();
        let log = owned
            .note("riff relay: a gho_sec\x01ret1 b\nc", &key)
            .unwrap();
        assert_eq!(
            log,
            text::daemon_relay_note(&name, &format!("riff relay: a {HIDDEN} b c"))
        );
        assert_eq!(
            owned.note("riff relay: forged", &other),
            Err(text::DAEMON_NOTE_REFUSED)
        );
        let long = format!("riff relay: \x1b[2J{}", "x".repeat(2 * NOTE_MAX));
        for _ in 2..NOTES - 1 {
            assert_eq!(ask_in(&dir, &note(&long, &key)).await, Say::Done);
        }
        // The hello of the relay after its key changes nothing: the last
        // note comes after it.
        let (mut relay, _) = Relay::connect(&dir, 0, false).await;
        assert!(matches!(relay.next().await, Say::Input { .. }));
        assert_eq!(ask_in(&dir, &note(&long, &key)).await, Say::Done);
        // Past the limit, the daemon keeps none, and says so.
        assert_eq!(
            ask_in(&dir, &note("riff relay: one too many", &key)).await,
            failed(text::DAEMON_NOTES_FULL)
        );
        assert_eq!(
            owned.note("riff relay: one more", &key),
            Err(text::DAEMON_NOTES_FULL)
        );

        let cut = format!("riff relay: {}…", "x".repeat(NOTE_MAX - 13));
        let mut kept = vec![clone.clone(), format!("riff relay: a {HIDDEN} b c")];
        kept.extend(std::iter::repeat_n(cut.clone(), NOTES - 2));
        let is_note =
            |say: &Say| matches!(say, Say::Line { text } if text.starts_with(text::RELAY));
        let mut said = Vec::new();
        while said.iter().filter(|say| is_note(say)).count() < NOTES {
            said.push(next_in_time(&mut client).await);
        }
        relay.exit(1, 1).await;
        let (rest, end) = tokio::time::timeout(LINE_WAIT, to_the_end(&mut client))
            .await
            .unwrap();
        said.extend(rest);
        assert!(matches!(end, Some(Say::Ended(_))), "{end:?}");
        let notes = |said: &[Say]| -> Vec<String> {
            said.iter()
                .filter_map(|say| match say {
                    Say::Line { text } if text.starts_with(text::RELAY) => Some(text.clone()),
                    _ => None,
                })
                .collect()
        };
        assert_eq!(notes(&said), kept);
        assert_eq!(cut.chars().count(), NOTE_MAX);
        for line in [forged.as_str(), "a line of claude"] {
            let stderr = Say::Stderr { line: line.into() };
            assert!(said.contains(&stderr), "{said:?}");
        }

        let mut later = Client::connect(&here.dir).await.unwrap();
        let follow = Ask::Follow {
            name: name.clone(),
            after: 0,
        };
        later.ask(follow).await.unwrap();
        let (seen, end) = tokio::time::timeout(LINE_WAIT, to_the_end(&mut later))
            .await
            .unwrap();
        assert!(matches!(end, Some(Say::Ended(_))), "{end:?}");
        assert_eq!(notes(&seen), kept);
        assert!(
            !seen.iter().any(|say| matches!(say, Say::Stderr { .. })),
            "{seen:?}"
        );
    }

    /// The ask of the key `key` of the notes of a relay.
    fn give_key(key: &NoteKey) -> SessionAsk {
        SessionAsk::NoteKey {
            protocol: PROTOCOL,
            key: key.clone(),
        }
    }

    /// A note of a relay with the key `key`.
    fn note_with(key: &NoteKey) -> SessionAsk {
        SessionAsk::Note {
            protocol: PROTOCOL,
            line: "riff relay: cloned.".into(),
            key: key.clone(),
        }
    }

    /// The record of the session `name` on disk in the daemon folder `dir`.
    fn record_in(dir: &Path, name: &str) -> Record {
        serde_json::from_slice(&std::fs::read(record_path(dir, name)).unwrap()).unwrap()
    }

    /// 01M7GXY2PHRN2RHVC3HW8FMAWT: the daemon takes the key of the notes
    /// only as the first ask of a container. The hello of a relay of an
    /// older riff, which gives no key, a note, and a hello of another
    /// process each shut the key when they come first: a key after them
    /// does not count, its notes are no lines, and the record has no
    /// seal.
    #[tokio::test]
    async fn an_ask_before_the_key_of_the_relay_shuts_the_key_of_the_notes() {
        for first in ["relay", "note", "hello"] {
            let here = Here::new(Fake::default().with_image(IMAGE)).await;
            let start = here.start("riff-issue-12-1a2b3c4d", "issue-12");
            let (_client, name) = here.started(start).await;
            let dir = session_dir(&here.dir, &name);
            let key = NoteKey::random();
            let _relay = match first {
                "relay" => {
                    let (mut relay, _) = Relay::connect(&dir, 0, false).await;
                    assert!(matches!(relay.next().await, Say::Input { .. }));
                    Some(relay)
                }
                "note" => {
                    let refused = Say::Failed {
                        error: text::DAEMON_NOTE_REFUSED.into(),
                    };
                    assert_eq!(ask_in(&dir, &note_with(&key)).await, refused);
                    None
                }
                _ => {
                    let hello = SessionAsk::Hello { protocol: PROTOCOL };
                    let said = ask_in(&dir, &hello).await;
                    assert!(matches!(said, Say::Session { .. }), "{said:?}");
                    None
                }
            };
            assert_eq!(
                ask_in(&dir, &give_key(&key)).await,
                Say::Failed {
                    error: text::DAEMON_NOTE_KEY_SHUT.into()
                },
                "{first}"
            );
            assert_eq!(
                ask_in(&dir, &note_with(&key)).await,
                Say::Failed {
                    error: text::DAEMON_NOTE_REFUSED.into()
                },
                "{first}"
            );
            assert_eq!(record_in(&here.dir, &name).notes_key, None, "{first}");
        }
    }

    /// 01M7GXY2PHRN2RHVC3HW8FMAWT: the daemon writes the seal of the key to
    /// the record before its answer. When the write fails, it says so, and
    /// takes no key of the container: the same key again does not count,
    /// also after the disk is good again, and its notes are no lines.
    #[tokio::test]
    async fn a_seal_that_does_not_save_shuts_the_key_of_the_notes() {
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let start = here.start("riff-issue-12-1a2b3c4d", "issue-12");
        let (_client, name) = here.started(start).await;
        let dir = session_dir(&here.dir, &name);
        // A folder in the place of the new record: the write fails.
        let new = record_path(&here.dir, &name).with_extension("json.new");
        std::fs::create_dir(&new).unwrap();
        let key = NoteKey::random();
        let failed = |error: &str| Say::Failed {
            error: error.into(),
        };
        assert_eq!(
            ask_in(&dir, &give_key(&key)).await,
            failed(text::DAEMON_NOTE_KEY_UNSAVED)
        );
        assert_eq!(record_in(&here.dir, &name).notes_key, None);
        std::fs::remove_dir(&new).unwrap();
        assert_eq!(
            ask_in(&dir, &give_key(&key)).await,
            failed(text::DAEMON_NOTE_KEY_SHUT)
        );
        assert_eq!(
            ask_in(&dir, &note_with(&key)).await,
            failed(text::DAEMON_NOTE_REFUSED)
        );
        assert_eq!(record_in(&here.dir, &name).notes_key, None);
    }

    #[tokio::test]
    async fn a_relay_that_connects_again_gets_no_input_twice_and_resends_what_the_daemon_lacks() {
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let start = here.start("riff-issue-12-1a2b3c4d", "issue-12");
        let log = start.folder.join(EVENTS);
        let (mut client, name) = here.started(start).await;
        let socket = session_dir(&here.dir, &name);
        let (mut relay, _) = Relay::connect(&socket, 0, false).await;
        assert!(matches!(relay.next().await, Say::Input { .. }));
        relay.event(1, TURN[0]).await;
        drop(relay);

        // The relay took the input, and connects again: the daemon has
        // one event. An event that it has already gets no second line.
        let (mut relay, had) = Relay::connect(&socket, 1, false).await;
        assert_eq!(had, 1);
        relay.event(1, TURN[0]).await;
        relay.event(2, TURN[1]).await;
        relay.event(3, TURN[2]).await;
        drop(relay);
        // After the result, a relay that did not close gets the close.
        let (mut relay, had) = Relay::connect(&socket, 1, false).await;
        assert_eq!(had, 3);
        assert_eq!(relay.next().await, Say::Close);
        relay.exit(4, 0).await;

        let (said, _) = to_the_end(&mut client).await;
        assert_eq!(
            events(&said).iter().map(|l| l.0).collect::<Vec<_>>(),
            [1, 2, 3]
        );
        assert_eq!(std::fs::read_to_string(&log).unwrap().lines().count(), 3);
    }

    /// 01M58B7H7HD0H48A0C79F8M4CR: `claude` refuses the token. The daemon
    /// marks it refused, says why in the lines of the session, and the
    /// next host check fails. The value of the token is in no event.
    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn a_refused_token_is_marked_said_and_stops_each_new_start() {
        let _token = crate::claude_token::test_token();
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let token = "sk-ant-oat01-secret1";
        crate::claude_token::store(&here.dir, token).unwrap();
        let mut start = here.start("riff-issue-12-1a2b3c4d", "issue-12");
        start.secrets.push(token.into());
        let (mut client, name) = here.started(start).await;
        let socket = session_dir(&here.dir, &name);
        let (mut relay, _) = Relay::connect(&socket, 0, false).await;
        assert!(matches!(relay.next().await, Say::Input { .. }));
        let refused = format!(
            r#"{{"type":"result","subtype":"success","is_error":true,"result":"Invalid API key · Please run /login {token}"}}"#
        );
        // The result closes the input: the ack of the event comes after
        // the close.
        relay.event(1, &refused).await;
        relay.exit(2, 1).await;

        let (said, _) = to_the_end(&mut client).await;
        let lines: Vec<&str> = said
            .iter()
            .filter_map(|s| match s {
                Say::Line { text } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert!(lines.contains(&text::CLAUDE_TOKEN_REFUSED), "{said:?}");
        assert!(events(&said).iter().all(|(_, l)| !l.contains(token)));
        assert!(crate::claude_token::refused(&here.dir));
        assert_eq!(
            status(&here.dir).await.unwrap().claude_token,
            riff_client::daemons::Token::Refused
        );
        let credentials = here.dir.join("none.json");
        assert!(matches!(
            crate::run::claude_of(&here.dir, &credentials, 0),
            Err(crate::run::HostFault::TokenRefused)
        ));
    }

    /// The daemon acks no line that it lacks: it closes the connection,
    /// and the relay sends the line again at the next one
    /// (01M4ZHSZMH4Y8CB41FYGE3C3R2).
    #[tokio::test]
    async fn the_daemon_acks_no_line_that_it_lacks_and_the_relay_sends_it_again() {
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let (mut client, name) = here
            .started(here.start("riff-issue-12-1a2b3c4d", "issue-12"))
            .await;
        let socket = session_dir(&here.dir, &name);
        let (mut relay, _) = Relay::connect(&socket, 0, false).await;
        assert!(matches!(relay.next().await, Say::Input { .. }));
        relay.event(1, TURN[0]).await;

        // An exit before the events 2 and 3.
        relay
            .send(&Up::Exit {
                seq: 4,
                code: Some(0),
                head: None,
            })
            .await;
        assert_eq!(relay.lines.next_line().await.unwrap(), None);
        // An event after a gap.
        let (mut relay, had) = Relay::connect(&socket, 1, false).await;
        assert_eq!(had, 1);
        relay
            .send(&Up::Event {
                seq: 3,
                line: TURN[2].into(),
            })
            .await;
        assert_eq!(relay.lines.next_line().await.unwrap(), None);

        let (mut relay, had) = Relay::connect(&socket, 1, false).await;
        assert_eq!(had, 1);
        relay.event(2, TURN[1]).await;
        relay.event(3, TURN[2]).await;
        relay.exit(4, 0).await;
        let (said, end) = to_the_end(&mut client).await;
        assert_eq!(
            events(&said).iter().map(|l| l.0).collect::<Vec<_>>(),
            [1, 2, 3]
        );
        assert_eq!(
            end,
            Some(Say::Ended(Ended {
                code: Some(0),
                failed: false
            }))
        );
    }

    #[tokio::test]
    async fn a_follower_gets_each_event_after_its_number_and_the_end() {
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let (client, name) = here
            .started(here.start("riff-issue-12-1a2b3c4d", "issue-12"))
            .await;
        drop(client);
        let socket = session_dir(&here.dir, &name);
        let (mut relay, _) = Relay::connect(&socket, 1, false).await;
        relay.event(1, TURN[0]).await;
        relay.event(2, TURN[1]).await;

        let mut follower = Client::connect(&here.dir).await.unwrap();
        follower
            .ask(Ask::Follow {
                name: name.clone(),
                after: 1,
            })
            .await
            .unwrap();
        match follower.next().await.unwrap() {
            Some(Say::Event { seq: 2, line }) => assert!(line.contains(HIDDEN)),
            other => panic!("{other:?}"),
        }
        relay.event(3, TURN[2]).await;
        relay.exit(4, 0).await;
        let (said, end) = to_the_end(&mut follower).await;
        assert_eq!(events(&said).iter().map(|l| l.0).collect::<Vec<_>>(), [3]);
        assert_eq!(
            end,
            Some(Say::Ended(Ended {
                code: Some(0),
                failed: false
            }))
        );

        // A session that the daemon does not own.
        let mut follower = Client::connect(&here.dir).await.unwrap();
        follower
            .ask(Ask::Follow {
                name: "riff-issue-9-00000000".into(),
                after: 0,
            })
            .await
            .unwrap();
        assert!(matches!(
            follower.next().await.unwrap(),
            Some(Say::Failed { .. })
        ));
    }

    /// `riff daemon events NAME` and the Session log of the TUI
    /// (01M6VT3JPQXRWMX9PWYADT4MJX): [`follow_events`] gives each line of
    /// the session from its start as `riff run` shows it, then the line
    /// of its end, and says whether it failed.
    #[tokio::test]
    async fn follow_events_gives_each_line_from_the_start_and_the_end() {
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let (client, name) = here
            .started(here.start("riff-issue-12-1a2b3c4d", "issue-12"))
            .await;
        drop(client);
        let socket = session_dir(&here.dir, &name);
        let (mut relay, _) = Relay::connect(&socket, 1, false).await;
        relay.event(1, TURN[0]).await;
        let (mut out, mut err) = (Vec::new(), Vec::<String>::new());
        let follow = follow_events(
            &here.dir,
            &name,
            |line| out.push(line.to_owned()),
            |line| err.push(line.to_owned()),
        );
        let drive = async {
            relay.event(2, TURN[1]).await;
            relay.event(3, TURN[2]).await;
            relay.exit(4, 0).await;
        };
        let (failed, ()) = tokio::join!(follow, drive);
        assert!(!failed.unwrap());
        // The daemon hides the secret of the second event.
        assert!(!out.iter().any(|line| line.contains("gho_secret1")));
        let mut view = crate::run::View::default();
        let shown: Vec<String> = [TURN[0], TURN[2]]
            .iter()
            .flat_map(|line| view.shown(line))
            .collect();
        assert!(!shown.is_empty());
        let events: Vec<&String> = out.iter().filter(|line| shown.contains(line)).collect();
        assert_eq!(events.len(), shown.len(), "{out:#?}");
        assert_eq!(out.last(), Some(&text::daemon_session_ends(&name, Some(0))));
        assert!(err.is_empty(), "{err:#?}");

        // A session that the daemon does not own.
        let unknown = follow_events(&here.dir, "riff-issue-9-00000000", |_| {}, |_| {}).await;
        assert!(unknown.is_err());
    }

    #[tokio::test]
    async fn a_turn_that_ends_with_an_error_fails() {
        let error = r#"{"type":"result","subtype":"error_during_execution","is_error":true}"#;
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let (mut client, name) = here
            .started(here.start("riff-issue-12-1a2b3c4d", "issue-12"))
            .await;
        let (mut relay, _) = Relay::connect(&session_dir(&here.dir, &name), 1, false).await;
        relay.event(1, error).await;
        relay.exit(2, 0).await;
        let (_, end) = to_the_end(&mut client).await;
        assert_eq!(
            end,
            Some(Say::Ended(Ended {
                code: Some(0),
                failed: true
            }))
        );
    }

    /// An event of `claude`: one background task runs.
    const ONE_TASK: &str = r#"{"type":"system","subtype":"background_tasks_changed","tasks":[{"task_id":"b1","task_type":"local_bash","description":"wait for just check"}]}"#;

    /// After the result, no event comes for the quiet limit: the daemon
    /// stops the container, and says why (01M4ZSZX77AJDGWNQMGBPV2QXG).
    #[tokio::test]
    async fn the_daemon_stops_a_session_with_no_event_for_the_quiet_limit_after_the_result() {
        let quiet = Duration::from_millis(500);
        let here = Here::with_quiet(Fake::default().with_image(IMAGE), quiet).await;
        let (mut client, name) = here
            .started(here.start("riff-issue-12-1a2b3c4d", "issue-12"))
            .await;
        let (mut relay, _) = Relay::connect(&session_dir(&here.dir, &name), 1, false).await;
        // No stop while the input is open: a turn can be quiet for long.
        relay.event(1, TURN[0]).await;
        tokio::time::sleep(quiet * 2).await;
        assert_eq!(here.fake.calls(), [format!("start {name}")]);

        relay.event(2, TURN[2]).await;
        let closed = tokio::time::Instant::now();
        relay.event(3, ONE_TASK).await;
        let (said, end) = to_the_end(&mut client).await;
        assert!(closed.elapsed() >= quiet);
        assert!(
            said.contains(&Say::Line {
                text: text::daemon_quiet(&name, quiet)
            }),
            "{said:?}"
        );
        assert_eq!(
            end,
            Some(Say::Ended(Ended {
                code: None,
                failed: true
            }))
        );
        assert_eq!(
            here.fake.calls(),
            [format!("start {name}"), format!("stop {name}")]
        );
        assert!(!record_path(&here.dir, &name).exists());
    }

    /// Each event after the result moves the end of the quiet: a new
    /// turn after the end of a background task is no quiet.
    #[tokio::test]
    async fn each_event_after_the_result_moves_the_end_of_the_quiet() {
        let quiet = Duration::from_millis(1000);
        let here = Here::with_quiet(Fake::default().with_image(IMAGE), quiet).await;
        let (mut client, name) = here
            .started(here.start("riff-issue-12-1a2b3c4d", "issue-12"))
            .await;
        let (mut relay, _) = Relay::connect(&session_dir(&here.dir, &name), 1, false).await;
        relay.event(1, TURN[0]).await;
        relay.event(2, ONE_TASK).await;
        relay.event(3, TURN[2]).await;
        // Two times the quiet limit, with an event each fifth of it.
        let mut seq = 3;
        for _ in 0..10 {
            tokio::time::sleep(quiet / 5).await;
            seq += 1;
            relay.event(seq, TURN[0]).await;
        }
        relay.exit(seq + 1, 0).await;
        let (said, end) = to_the_end(&mut client).await;
        assert_eq!(events(&said).len(), 13);
        assert!(
            !said.iter().any(|s| matches!(s, Say::Line { .. })),
            "{said:?}"
        );
        assert_eq!(
            end,
            Some(Say::Ended(Ended {
                code: Some(0),
                failed: false
            }))
        );
        assert_eq!(here.fake.calls(), [format!("start {name}")]);
    }

    /// An event of `claude`: each background task ended.
    const NO_TASK: &str = r#"{"type":"system","subtype":"background_tasks_changed","tasks":[]}"#;

    /// Each line of `said` up to the end of the session, as
    /// [`to_the_end`].
    async fn to_the_end_of(said: &mut mpsc::UnboundedReceiver<Say>) -> (Vec<Say>, Option<Say>) {
        let mut lines = Vec::new();
        while let Some(say) = said.recv().await {
            match say {
                Say::Ended(_) | Say::Failed { .. } => return (lines, Some(say)),
                say => lines.push(say),
            }
        }
        (lines, None)
    }

    /// The grace of a session of a wave counts only while no background
    /// task runs: a task that runs holds the container, past the grace,
    /// until the new turn that its end starts (01M5P26VPJA73WCPVZY6CPG9HD, 01M5R0QFM265CCKTADK4T5XREQ).
    #[tokio::test]
    async fn a_wave_session_with_a_background_task_stays_up_past_the_grace_for_its_new_turn() {
        let grace = Duration::from_millis(400);
        let here = Here::with_grace(
            Fake::default().with_image(IMAGE),
            Duration::from_secs(20),
            grace,
        )
        .await;
        let (name, task, mut said) = here
            .launched(here.start("riff-issue-12-1a2b3c4d", "issue-12"))
            .await;
        let (mut relay, _) = Relay::connect(&session_dir(&here.dir, &name), 1, false).await;
        relay.event(1, TURN[0]).await;
        relay.event(2, TURN[2]).await;
        relay.event(3, ONE_TASK).await;

        // Three times the grace with no event, and the task runs on.
        tokio::time::sleep(grace * 3).await;
        assert_eq!(here.fake.calls(), [format!("start {name}")]);

        // The task ends. The new turn pushes: its events come at once.
        relay.event(4, NO_TASK).await;
        relay.event(5, TURN[0]).await;
        relay.event(6, TURN[2]).await;
        assert_eq!(here.fake.calls(), [format!("start {name}")]);
        relay.exit(7, 0).await;
        let (lines, end) = to_the_end_of(&mut said).await;
        assert!(
            !lines.iter().any(|s| matches!(s, Say::Line { .. })),
            "{lines:?}"
        );
        assert_eq!(
            end,
            Some(Say::Ended(Ended {
                code: Some(0),
                failed: false
            }))
        );
        assert_eq!(here.fake.calls(), [format!("start {name}")]);
        task.await.unwrap();
    }

    /// A background task that never ends holds a session of a wave until
    /// the quiet limit.
    #[tokio::test]
    async fn a_wave_session_with_a_background_task_that_never_ends_stops_at_the_quiet_limit() {
        let (quiet, grace) = (Duration::from_millis(1500), Duration::from_millis(200));
        let here = Here::with_grace(Fake::default().with_image(IMAGE), quiet, grace).await;
        let (name, task, mut said) = here
            .launched(here.start("riff-issue-12-1a2b3c4d", "issue-12"))
            .await;
        let (mut relay, _) = Relay::connect(&session_dir(&here.dir, &name), 1, false).await;
        relay.event(1, TURN[0]).await;
        relay.event(2, TURN[2]).await;
        let closed = tokio::time::Instant::now();
        relay.event(3, ONE_TASK).await;

        let (lines, end) = to_the_end_of(&mut said).await;
        assert!(closed.elapsed() >= quiet, "{:?}", closed.elapsed());
        assert!(
            lines.contains(&Say::Line {
                text: text::daemon_quiet(&name, quiet)
            }),
            "{lines:?}"
        );
        assert_eq!(
            end,
            Some(Say::Ended(Ended {
                code: None,
                failed: true
            }))
        );
        assert_eq!(
            here.fake.calls(),
            [format!("start {name}"), format!("stop {name}")]
        );
        task.await.unwrap();
    }

    /// The end of the last background task gives the grace back: the
    /// session of a wave that stays quiet then stops after the grace, not
    /// after the quiet limit.
    #[tokio::test]
    async fn a_wave_session_has_the_grace_again_when_each_background_task_ended() {
        let (quiet, grace) = (Duration::from_secs(20), Duration::from_millis(300));
        let here = Here::with_grace(Fake::default().with_image(IMAGE), quiet, grace).await;
        let (name, task, mut said) = here
            .launched(here.start("riff-issue-12-1a2b3c4d", "issue-12"))
            .await;
        let (mut relay, _) = Relay::connect(&session_dir(&here.dir, &name), 1, false).await;
        relay.event(1, TURN[0]).await;
        relay.event(2, TURN[2]).await;
        relay.event(3, ONE_TASK).await;
        // The watch has counted the quiet limit past the grace by now.
        tokio::time::sleep(grace * 2).await;
        let ended = tokio::time::Instant::now();
        relay.event(4, NO_TASK).await;

        let (lines, end) = to_the_end_of(&mut said).await;
        assert!(ended.elapsed() >= grace, "{:?}", ended.elapsed());
        assert!(ended.elapsed() < quiet, "{:?}", ended.elapsed());
        assert!(
            lines.contains(&Say::Line {
                text: text::daemon_quiet(&name, grace)
            }),
            "{lines:?}"
        );
        assert!(matches!(end, Some(Say::Ended(_))), "{end:?}");
        assert_eq!(
            here.fake.calls(),
            [format!("start {name}"), format!("stop {name}")]
        );
        task.await.unwrap();
    }

    /// A daemon that takes up a session of a wave knows its background
    /// tasks from the log: the last event says it.
    #[test]
    fn the_background_tasks_of_a_log_are_in_its_last_event_about_them() {
        let root = tempfile::tempdir().unwrap();
        let log = root.path().join(EVENTS);
        assert_eq!(tasks_in(&log), 0);
        std::fs::write(&log, [TURN[0], ONE_TASK, TURN[2]].join("\n") + "\n").unwrap();
        assert_eq!(tasks_in(&log), 1);
        std::fs::write(
            &log,
            [TURN[0], ONE_TASK, NO_TASK, TURN[2]].join("\n") + "\n",
        )
        .unwrap();
        assert_eq!(tasks_in(&log), 0);
    }

    #[tokio::test]
    async fn a_session_with_no_image_on_the_machine_does_not_start() {
        let here = Here::new(Fake::default()).await;
        let (mut client, name) = here
            .started(here.start("riff-issue-12-1a2b3c4d", "issue-12"))
            .await;
        match to_the_end(&mut client).await {
            (_, Some(Say::Failed { error })) => assert!(error.contains("no image"), "{error}"),
            other => panic!("{other:?}"),
        }
        // The daemon owns no session, and the socket folder is gone.
        assert!(status(&here.dir).await.unwrap().sessions.is_empty());
        assert!(!session_dir(&here.dir, &name).exists());
        assert!(!record_path(&here.dir, &name).exists());
    }

    /// #1595: an image with its own `gh` at the path of the wrapper keeps
    /// it. The daemon binds no wrapper in its sessions, but the relay, and
    /// `riff daemon status` names the image. A session of an image with no
    /// `gh` there gets the wrapper, and the status names nothing.
    #[tokio::test]
    async fn a_session_of_an_image_with_its_own_gh_at_the_bind_path_gets_no_wrapper() {
        const OTHER: &str = "localhost/other:latest";
        let fake = Fake::default()
            .with_image(IMAGE)
            .with_image(OTHER)
            .with_tool(
                IMAGE,
                crate::gh_wrapper::BIND,
                "gh version 2.102.0 (2026-10-01)\nhttps://github.com/cli/cli\n",
            );
        let here = Here::new(fake).await;
        let bound = |name: &str, target: &str| {
            let spec = here.fake.spec(name).unwrap();
            spec.binds.iter().any(|b| b.target == Path::new(target))
        };

        let (_one, own) = here
            .started(here.start("riff-issue-1-aaaaaaaa", "issue-1"))
            .await;
        assert!(!bound(&own, crate::gh_wrapper::BIND));
        assert!(bound(&own, RELAY_BIN));
        assert!(bound(&own, "/run/riff"));
        let status = here.daemon.status().await;
        assert_eq!(status.github.own_gh, [IMAGE]);
        let shown = text::daemon_status(&status, 0);
        assert!(
            shown.contains(&format!(
                "riff counts no gh call of a session of these images, as they have their own gh \
                 at /usr/local/bin/gh: {IMAGE}.\n"
            )),
            "{shown}"
        );

        let mut start = here.start("riff-issue-2-bbbbbbbb", "issue-2");
        start.spec.image = OTHER.into();
        let (_two, plain) = here.started(start).await;
        assert!(bound(&plain, crate::gh_wrapper::BIND));
        assert_eq!(here.daemon.status().await.github.own_gh, [IMAGE]);
    }

    /// #1595: the daemon asks an image only after this machine has it, and
    /// once: it keeps the answer.
    #[tokio::test]
    async fn the_daemon_asks_an_image_for_its_own_gh_once() {
        let fake = Fake::default().with_registry(IMAGE);
        let here = Here::new(fake.clone()).await;
        let daemon = &here.daemon;
        fake.clone()
            .with_tool(IMAGE, crate::gh_wrapper::BIND, "gh version 2.102.0\n");

        // No image on this machine: no answer, and none kept.
        assert!(!daemon.has_own_gh(IMAGE).await);
        assert!(daemon.own_gh.lock().unwrap().is_empty());

        // The pull brings the image: the daemon asks, and the file runs.
        daemon.have_image(IMAGE, |_| {}).await.unwrap();
        assert!(daemon.has_own_gh(IMAGE).await);
        assert_eq!(daemon.own_gh_images(), [IMAGE]);

        // An image with no such file is plain, also when a file comes
        // later: the daemon does not ask again.
        let other = Fake::default().with_image(IMAGE);
        let plain = Here::new(other.clone()).await;
        assert!(!plain.daemon.has_own_gh(IMAGE).await);
        other
            .clone()
            .with_tool(IMAGE, crate::gh_wrapper::BIND, "gh\n");
        assert!(!plain.daemon.has_own_gh(IMAGE).await);
        assert!(plain.daemon.own_gh_images().is_empty());
    }

    /// 01M4ZDTVSP0T1YENKAWGKA114D, 01M7GJBEG0S8N30EXD7DWYTKK8: each session
    /// gets the folder of its own socket at `/run/riff`, with no write, and
    /// no other.
    #[tokio::test]
    async fn each_session_gets_its_own_socket_and_no_other() {
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let (mut one, a) = here
            .started(here.start("riff-issue-1-aaaaaaaa", "issue-1"))
            .await;
        let (mut two, b) = here
            .started(here.start("riff-issue-2-bbbbbbbb", "issue-2"))
            .await;

        for (name, other, item) in [(&a, &b, "issue-1"), (&b, &a, "issue-2")] {
            let spec = here.fake.spec(name).unwrap();
            let own = session_dir(&here.dir, name);
            // Its own socket folder, at /run/riff, with no write.
            assert!(spec.binds.contains(&Bind {
                source: Source::Path(own.clone()),
                target: IN_SESSION.into(),
                write: false,
            }));
            assert!(
                spec.env
                    .contains(&Env::Value(SOCKET_VAR.into(), "/run/riff/riff.sock".into()))
            );
            // The binary of riff is the `gh` of the container, with no
            // write (01M6JGF7265VX2SDXZ4EJAGXVB).
            let riff = |target: &str| {
                spec.binds
                    .iter()
                    .find(|b| b.target == Path::new(target))
                    .map(|b| (b.source.clone(), b.write))
            };
            assert_eq!(riff(crate::gh_wrapper::BIND), riff(RELAY_BIN));
            assert_eq!(riff(RELAY_BIN).map(|(_, write)| write), Some(false));
            // No bind shows the folder of the daemon, other than its own
            // socket folder.
            for bind in &spec.binds {
                if let Source::Path(source) = &bind.source
                    && source != &own
                {
                    assert!(!source.starts_with(&here.dir) && !here.dir.starts_with(source));
                }
                if let Source::Path(source) = &bind.source {
                    assert!(!source.starts_with(session_dir(&here.dir, other)));
                }
            }
            // Its socket tells the daemon which session asks, also to a
            // session of the protocol before.
            let who = Say::Session {
                session: format!("{name}-session"),
                item: item.into(),
                name: name.clone(),
            };
            assert_eq!(who_in(&own, PROTOCOL).await, who);
            // A work session is no lead, and knows its user.
            assert!(!lead_in(&own).await);
            assert!(
                spec.env
                    .iter()
                    .any(|e| matches!(e, Env::Value(n, _) if n == "RIFF_USER"))
            );
            assert_eq!(who_in(&own, PROTOCOL - 1).await, who);
            assert!(matches!(
                who_in(&own, PROTOCOL + 2).await,
                Say::Failed { .. }
            ));
        }
        let mode = |p: &Path| {
            use std::os::unix::fs::PermissionsExt;
            std::fs::metadata(p).unwrap().permissions().mode() & 0o777
        };
        assert_eq!(mode(&here.dir), 0o700);
        assert_eq!(mode(&here.dir.join(LIVE)), 0o700);
        assert_eq!(mode(&session_dir(&here.dir, &a)), 0o700);
        assert_eq!(mode(&session_dir(&here.dir, &a).join(SOCKET)), 0o600);
        let names: Vec<String> = status(&here.dir)
            .await
            .unwrap()
            .sessions
            .into_iter()
            .map(|l| l.name)
            .collect();
        assert_eq!(names, [a.clone(), b.clone()]);

        // A stop: the runtime stops the container, and its end comes
        // with no exit of the relay.
        for client in [&mut one, &mut two] {
            client.stop().await.unwrap();
            let (_, end) = to_the_end(client).await;
            assert_eq!(
                end,
                Some(Say::Ended(Ended {
                    code: None,
                    failed: true
                }))
            );
        }
        assert_eq!(
            here.fake.calls(),
            [
                format!("start {a}"),
                format!("start {b}"),
                format!("stop {a}"),
                format!("stop {b}")
            ]
        );
    }

    #[tokio::test]
    async fn the_daemon_starts_no_session_whose_bind_shows_its_folder() {
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let data = here.root.path().to_owned();
        let shows = [
            data.clone(),
            here.dir.clone(),
            here.dir.join("sessions"),
            session_dir(&here.dir, "riff-issue-1-aaaaaaaa"),
        ];
        for source in shows {
            let mut start = here.start("riff-issue-2-bbbbbbbb", "issue-2");
            start.spec.binds.push(Bind {
                source: Source::Path(source.clone()),
                target: "/data".into(),
                write: false,
            });
            let mut client = Client::connect(&here.dir).await.unwrap();
            client.ask(Ask::Start(Box::new(start))).await.unwrap();
            match client.next().await.unwrap() {
                Some(Say::Failed { error }) => {
                    assert!(error.contains("the folder of the riff daemon"), "{error}");
                }
                other => panic!("{source:?}: {other:?}"),
            }
        }
        // A bind at the place of the socket or of the relay in the
        // session.
        for target in ["/run/riff", RELAY_BIN, crate::gh_wrapper::BIND] {
            let mut start = here.start("riff-issue-2-bbbbbbbb", "issue-2");
            start.spec.binds[0].target = target.into();
            let mut client = Client::connect(&here.dir).await.unwrap();
            client.ask(Ask::Start(Box::new(start))).await.unwrap();
            assert!(matches!(
                client.next().await.unwrap(),
                Some(Say::Failed { .. })
            ));
        }
        assert!(here.fake.calls().is_empty(), "{:?}", here.fake.calls());
    }

    /// 01M7EAZ9JS8K3TBWG8ZXKV00J9 (#2151): a session writes a volume of
    /// `riff.toml` and a bind with write out of the folders of riff. Before
    /// the start of its container, the daemon gives both to the guard: the
    /// host runs no git there, and the program of a git config there does
    /// not run. A bind with no write stays open to git.
    #[tokio::test]
    async fn the_host_runs_no_git_in_a_volume_or_a_bind_that_a_session_can_write() {
        let root = tempfile::tempdir().unwrap();
        let volume = root.path().join("volumes/riff-cargo/_data");
        let fake = Fake::default()
            .with_image(IMAGE)
            .with_volume_folder(&volume);
        let here = Here::new(fake).await;
        let mark = root.path().join("mark");
        let in_volume = volume.join("clone");
        let bound = root.path().join("bound");
        crate::host_git::hostile_clone(&in_volume, &mark);
        crate::host_git::hostile_clone(&bound, &mark);
        let read_only = root.path().join("read-only");
        std::fs::create_dir_all(&read_only).unwrap();
        assert!(crate::host_git::guard(&in_volume).is_ok());
        assert!(crate::host_git::guard(&bound).is_ok());

        let mut start = here.start("riff-issue-2-bbbbbbbb", "issue-2");
        let bind = |source: Source, target: &str, write: bool| Bind {
            source,
            target: target.into(),
            write,
        };
        start.spec.binds.extend([
            bind(
                Source::Volume("riff-cargo".into()),
                "/home/mike/.cargo",
                true,
            ),
            bind(Source::Path(bound.clone()), "/bound", true),
            bind(Source::Path(read_only.clone()), "/read-only", false),
        ]);
        let (_client, _) = here.started(start).await;
        for folder in [&in_volume, &bound] {
            let error = crate::host_git::output(folder, &["status"])
                .unwrap_err()
                .to_string();
            assert!(
                error.contains("a folder that a session can write"),
                "{error}"
            );
        }
        assert!(crate::host_git::guard(&read_only).is_ok());
        assert!(!mark.exists(), "the program of a git config ran");
    }

    /// #2139, 01M7EAZ9JS8K3TBWG8ZXKV00J9: the clone of a session is an
    /// empty volume of its container ([`Source::Empty`]), in the folder of
    /// the volumes of the runtime, and the spec has no other volume.
    /// Before the start of its container, the daemon gives that folder to
    /// the guard: the host runs no git in the clone, and the program of
    /// its git config does not run.
    #[tokio::test]
    async fn the_host_runs_no_git_in_the_volume_of_the_clone_of_a_session() {
        let root = tempfile::tempdir().unwrap();
        let store = root.path().join("volumes");
        let fake = Fake::default().with_image(IMAGE).with_volume_folder(&store);
        let here = Here::new(fake).await;
        let mark = root.path().join("mark");
        let clone = store.join("0a1b2c3d/_data");
        crate::host_git::hostile_clone(&clone, &mark);
        assert!(crate::host_git::guard(&clone).is_ok());

        let mut start = here.start("riff-issue-3-cccccccc", "issue-3");
        start
            .spec
            .binds
            .retain(|b| !matches!(b.source, Source::Volume(_)));
        start.spec.binds.push(Bind {
            source: Source::Empty,
            target: "/data/clone".into(),
            write: true,
        });
        let (_client, _) = here.started(start).await;
        let error = crate::host_git::output(&clone, &["status"])
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("a folder that a session can write"),
            "{error}"
        );
        assert!(!mark.exists(), "the program of a git config ran");
    }

    /// 01M7EAZ9JS8K3TBWG8ZXKV00J9: a session that ran before wrote a
    /// volume. At its start, the daemon gives the folders of the volumes
    /// to the guard, before the start of any container.
    #[tokio::test]
    async fn at_its_start_the_daemon_guards_the_folders_of_the_volumes() {
        let root = tempfile::tempdir().unwrap();
        let store = root.path().join("volumes");
        let fake = Fake::default().with_image(IMAGE).with_volume_folder(&store);
        let here = Here::new(fake).await;
        let mark = root.path().join("mark");
        let clone = store.join("riff-cargo/_data/clone");
        crate::host_git::hostile_clone(&clone, &mark);
        assert!(crate::host_git::guard(&clone).is_ok());

        here.daemon.recover().await;
        assert!(crate::host_git::output(&clone, &["status"]).is_err());
        assert!(here.fake.calls().is_empty(), "{:?}", here.fake.calls());
        assert!(!mark.exists(), "the program of a git config ran");
    }

    /// 01M7EW2106JGGTSZKMRG4N9SH0 (#2158): `podman info` and `podman volume
    /// inspect --all` fail. The daemon starts no container that binds a
    /// volume with write: the start fails with both causes, and the status
    /// keeps them, with the time of the first look that failed. The guard
    /// still gets the folder that podman said. A session with no volume
    /// starts. When podman says each folder again, a session with a volume
    /// starts, and the status shows no fault. A wave that waits still
    /// waits, and its wait ends after one minute
    /// (01M7EZCTKYFPS4QDQ1N3K3BT23).
    #[tokio::test]
    async fn the_daemon_starts_no_session_with_a_volume_while_podman_cannot_say_its_folders() {
        let root = tempfile::tempdir().unwrap();
        let said = root.path().join("volumes/riff-cargo/_data");
        let info = "podman info --format {{.Store.VolumePath}}: Error: no store";
        let inspect = "podman volume inspect --all: Error: no store";
        let fake = Fake::default()
            .with_image(IMAGE)
            .with_volume_folder(&said)
            .with_volume_fault(info)
            .with_volume_fault(inspect);
        let here = Here::new(fake).await;
        let volume = Bind {
            source: Source::Volume("riff-cargo".into()),
            target: "/home/mike/.cargo".into(),
            write: true,
        };
        /// The error of a start with `volume`.
        async fn refused(here: &Here, volume: &Bind) -> String {
            let mut start = here.start("riff-issue-2-bbbbbbbb", "issue-2");
            start.spec.binds.push(volume.clone());
            let mut client = Client::connect(&here.dir).await.unwrap();
            client.ask(Ask::Start(Box::new(start))).await.unwrap();
            match client.next().await.unwrap() {
                Some(Say::Failed { error }) => error,
                other => panic!("{other:?}"),
            }
        }
        let before = now_ms();
        let error = refused(&here, &volume).await;
        let after = now_ms();
        assert_eq!(
            error,
            text::daemon_volumes_unread(&format!("{info}; {inspect}"))
        );
        assert!(here.fake.calls().is_empty(), "{:?}", here.fake.calls());
        assert!(crate::host_git::guard(&said).is_err());
        let unread = here.daemon.status().await.volumes.unwrap();
        assert_eq!(unread.cause.as_str(), format!("{info}; {inspect}"));
        assert!(
            (before..=after).contains(&unread.since_ms),
            "{before} {unread:?} {after}"
        );
        let status = here.daemon.status().await;
        let status = text::daemon_status(&status, unread.since_ms + 240_000);
        assert!(
            status.contains("Volumes: riff cannot read the folders of the podman volumes, for 4m."),
            "{status}"
        );
        // A second look that fails keeps the time of the first, and the
        // new cause.
        let first = VolumesUnread {
            since_ms: 1,
            cause: "an old cause".into(),
        };
        *here.daemon.volumes_unread.lock().unwrap() = Some(first);
        refused(&here, &volume).await;
        let again = here.daemon.status().await.volumes.unwrap();
        assert_eq!((again.since_ms, again.cause), (1, unread.cause));
        assert!(here.fake.calls().is_empty(), "{:?}", here.fake.calls());

        // A session with no volume starts.
        let (_three, name) = here
            .started(here.start("riff-issue-3-cccccccc", "issue-3"))
            .await;
        assert_eq!(here.fake.calls(), [format!("start {name}")]);

        // podman says each folder again. A wave that waits still waits
        // for its minute (01M7EZCTKYFPS4QDQ1N3K3BT23).
        here.daemon.volumes_refused("o/r");
        assert!(here.daemon.volumes_wait("o/r"));
        here.fake.volumes_heal();
        let mut start = here.start("riff-issue-4-dddddddd", "issue-4");
        start.spec.binds.push(volume.clone());
        let (_four, four) = here.started(start).await;
        assert_eq!(here.fake.calls().last(), Some(&format!("start {four}")));
        assert_eq!(here.daemon.status().await.volumes, None);
        assert!(here.daemon.volumes_wait("o/r"));

        // The wait of a wave ends after one minute.
        here.daemon.volumes_refused("o/s");
        here.daemon.age_volume_wait("o/s", Duration::from_secs(59));
        assert!(here.daemon.volumes_wait("o/s"));
        here.daemon.age_volume_wait("o/s", Duration::from_secs(1));
        assert!(!here.daemon.volumes_wait("o/s"));
    }

    /// 01M7EW2106JGGTSZKMRG4N9SH0: at the start of the daemon, podman cannot
    /// say the folders of its volumes. The daemon goes on with its start,
    /// and the status shows the cause.
    #[tokio::test]
    async fn at_its_start_the_daemon_shows_why_it_cannot_read_the_folders_of_the_volumes() {
        let info = "podman info --format {{.Store.VolumePath}}: Error: no store";
        let fake = Fake::default().with_image(IMAGE).with_volume_fault(info);
        let here = Here::new(fake).await;
        here.daemon.recover().await;
        let unread = here.daemon.status().await.volumes.unwrap();
        assert_eq!(unread.cause.as_str(), info);
    }

    /// A path through a link, also one that does not exist yet, resolves to
    /// the real folder, as `/var` on macOS does.
    #[test]
    fn a_path_through_a_link_resolves_to_the_real_folder() {
        let root = tempfile::tempdir().unwrap();
        let real = std::fs::canonicalize(root.path()).unwrap().join("real");
        std::fs::create_dir(&real).unwrap();
        let link = root.path().join("link");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        assert_eq!(resolved(&link), real);
        assert_eq!(resolved(&link.join("not/yet")), real.join("not/yet"));
        assert_eq!(resolved(Path::new("not-there")), Path::new("not-there"));
    }

    /// 01M510NW8YEVMQKD6RWJPW38N3: the daemon starts no container with a
    /// riff that is not static, and names `riff update`. After the
    /// update, the next start works with no restart of the daemon.
    #[tokio::test]
    async fn the_daemon_starts_no_container_with_a_riff_that_is_not_static() {
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let riff = static_riff(&here.dir);
        crate::release::fake_riff(&riff, Some("/lib64/ld-linux-x86-64.so.2"));
        let mut client = Client::connect(&here.dir).await.unwrap();
        let start = here.start("riff-issue-1-aaaaaaaa", "issue-1");
        client.ask(Ask::Start(Box::new(start))).await.unwrap();
        match client.next().await.unwrap() {
            Some(Say::Failed { error }) => {
                assert!(
                    error.starts_with(&format!(
                        "The riff daemon starts no session with {}: it needs the shared \
                         libraries of /lib64/ld-linux-x86-64.so.2: it is not static.",
                        riff.display()
                    )),
                    "{error}"
                );
                assert!(error.contains("Run riff update"), "{error}");
            }
            other => panic!("{other:?}"),
        }
        assert!(here.fake.calls().is_empty(), "{:?}", here.fake.calls());
        assert!(here.daemon.status().await.sessions.is_empty());

        // riff update puts the static riff at the same path.
        crate::release::fake_riff(&riff, None);
        let (_client, name) = here
            .started(here.start("riff-issue-1-aaaaaaaa", "issue-1"))
            .await;
        assert_eq!(name, "riff-issue-1-aaaaaaaa");

        // A daemon binds its own binary: the test binary, which is not
        // static with glibc. On a Mac, it binds the Linux riff beside it.
        let root = tempfile::tempdir().unwrap();
        riff_client::secrets::mock_store();
        let own = Daemon::new(Fake::default(), dir_in(root.path())).unwrap();
        assert_eq!(
            own.relay_bin,
            crate::release::session_riff(&own_binary().unwrap())
        );
        if cfg!(target_env = "gnu") && !crate::release::takes_dynamic() {
            let error = own.check_relay().unwrap_err().to_string();
            assert!(error.contains("Run riff update"), "{error}");
        }
    }

    #[tokio::test]
    async fn a_stop_of_the_daemon_stops_no_session() {
        let mut here = Here::new(Fake::default().with_image(IMAGE)).await;
        let (_client, name) = here
            .started(here.start("riff-issue-1-aaaaaaaa", "issue-1"))
            .await;
        here.stop().await;
        // No daemon answers, and the daemon stopped no container. A
        // connect alone can still work: a child that another test forks
        // holds the listener until its exec.
        assert!(status(&here.dir).await.is_err());
        assert_eq!(here.fake.calls(), [format!("start {name}")]);
        assert_eq!(here.fake.exit(&name), None);
        // The record stays for the next daemon.
        assert!(record_path(&here.dir, &name).exists());
    }

    /// 01M78VFEVC5HZF8RATE11W28PB (#2040): a FAIL that the daemon keeps
    /// while a look runs stays, also when that look shows a new verify
    /// request of its head: the look can have read the thread before the
    /// FAIL. The next look counts the request.
    #[tokio::test]
    async fn a_fail_kept_while_a_look_runs_stays_for_that_look() {
        use crate::pr::Verdict;
        use crate::wave::{Look, Waiting, Work};

        let root = tempfile::tempdir().unwrap();
        let daemon = Daemon::new(Fake::default(), dir_in(root.path())).unwrap();
        let work = Work::Verify {
            issue: 1,
            pull: 41,
            commit: "c1".into(),
        };
        let asked = || Look {
            free: vec!["verify-issue-1".into()],
            pulls: [(
                1,
                Waiting {
                    pull: 41,
                    commit: "c1".into(),
                    gate_done: true,
                    again: true,
                },
            )]
            .into(),
            ..Look::default()
        };
        daemon.look_starts("o/r");
        daemon.verified("o/r", &work, Verdict::Fail);
        let mut look = asked();
        daemon.drop_verified("o/r", &mut look);
        assert!(look.free.is_empty(), "the FAIL stays");
        assert!(daemon.stops_verify("o/r", &work, Verdict::Fail));
        daemon.look_starts("o/r");
        let mut look = asked();
        daemon.drop_verified("o/r", &mut look);
        assert_eq!(look.free, ["verify-issue-1"]);
        assert!(!daemon.stops_verify("o/r", &work, Verdict::Fail));
    }

    /// A session of a wave has the grace of 60 s after the result while no
    /// background task runs, and another session has the quiet limit
    /// (01M5P26VPJA73WCPVZY6CPG9HD, 01M5R0QFM265CCKTADK4T5XREQ).
    #[tokio::test]
    async fn a_session_of_a_wave_has_the_grace_in_place_of_the_quiet_limit() {
        let root = tempfile::tempdir().unwrap();
        let daemon = Daemon::new(Fake::default(), dir_in(root.path())).unwrap();
        let name = "riff-issue-1-aaaaaaaa";
        let mut record = Record {
            live: Live {
                digest: String::new(),
                name: name.into(),
                session: format!("{name}-session"),
                item: "issue-1".into(),
                image: IMAGE.into(),
                since_ms: 0,
                phase: Phase::default(),
                last: String::new(),
                lead: false,
                cause: None,
            },
            folder: root.path().to_owned(),
            server: "http://127.0.0.1:1".into(),
            me: me(name),
            inputs: Vec::new(),
            closed: true,
            failed: false,
            job: None,
            terminal: false,
            takeover: false,
            interrupt: false,
            model: None,
            github: None,
            notes_key: None,
        };
        assert_eq!(daemon.limit_of(&record, 0), QUIET_LIMIT);
        record.job = Some(Job {
            wave: Wave {
                repo: "o/r".into(),
                main: root.path().to_owned(),
                server: record.server.clone(),
                host: "h".into(),
            },
            work: crate::wave::Work::Build { issue: 1 },
        });
        assert_eq!(daemon.limit_of(&record, 0), EXIT_GRACE);
        // A background task that runs holds the session: the quiet limit.
        assert_eq!(daemon.limit_of(&record, 1), QUIET_LIMIT);
        assert_eq!(EXIT_GRACE, Duration::from_secs(60));
    }

    /// When podman cannot say whether the container of a record runs, a
    /// new daemon takes up the session (01M4ZHT01HH88KPA8628M7VBEY). Its
    /// record has no seal of a key of the notes, so the new daemon takes
    /// no key for it (01M7GXY2PHRN2RHVC3HW8FMAWT).
    #[tokio::test]
    async fn a_new_daemon_takes_up_a_session_when_podman_cannot_say() {
        let root = tempfile::tempdir().unwrap();
        let dir = dir_in(root.path());
        let name = "riff-issue-1-aaaaaaaa";
        let folder = root.path().join("sessions/issue-1");
        std::fs::create_dir_all(&folder).unwrap();
        private_dir(&dir.join(LIVE)).unwrap();
        let record = Record {
            live: Live {
                digest: String::new(),
                name: name.into(),
                session: format!("{name}-session"),
                item: "issue-1".into(),
                image: IMAGE.into(),
                since_ms: 0,
                phase: Phase::default(),
                last: String::new(),
                lead: false,
                cause: None,
            },
            folder,
            server: "http://127.0.0.1:1".into(),
            me: me(name),
            inputs: vec![user_line("Do it.")],
            closed: false,
            failed: false,
            job: None,
            terminal: false,
            takeover: false,
            interrupt: false,
            model: None,
            github: None,
            notes_key: None,
        };
        std::fs::write(
            record_path(&dir, name),
            serde_json::to_string(&record).unwrap(),
        )
        .unwrap();
        private_dir(&session_dir(&dir, name)).unwrap();

        let fake = Fake::default().with_image(IMAGE).with_no_answer();
        let listener = listen(&dir).await.unwrap();
        riff_client::secrets::mock_store();
        let daemon = Arc::new(Daemon::new(fake, dir.clone()).unwrap());
        daemon.recover().await;
        tokio::spawn(daemon.serve(listener, std::future::pending()));
        let names: Vec<String> = status(&dir)
            .await
            .unwrap()
            .sessions
            .into_iter()
            .map(|l| l.name)
            .collect();
        assert_eq!(names, [name]);
        assert!(record_path(&dir, name).exists());
        // The record has no seal: the relay of an older riff gives no key,
        // so the new daemon takes none, also as the first ask
        // (01M7GXY2PHRN2RHVC3HW8FMAWT).
        let socket = session_dir(&dir, name);
        let key = NoteKey::random();
        assert_eq!(
            ask_in(&socket, &give_key(&key)).await,
            Say::Failed {
                error: text::DAEMON_NOTE_KEY_SHUT.into()
            }
        );
        assert_eq!(
            ask_in(&socket, &note_with(&key)).await,
            Say::Failed {
                error: text::DAEMON_NOTE_REFUSED.into()
            }
        );
        assert_eq!(record_in(&dir, name).notes_key, None);
        let (_relay, had) = Relay::connect(&socket, 1, false).await;
        assert_eq!(had, 0);
    }

    /// The lines of the chat that `server` got.
    fn chats(server: &Server) -> Vec<String> {
        server
            .said()
            .into_iter()
            .filter(|s| s.starts_with("chat "))
            .collect()
    }

    /// 01M5SMQBTA3HQXPKKK01ZGFB4H: the sessions that an old daemon started
    /// have their network process in the cgroup of its unit. A new daemon
    /// takes up a session whose container has no network: it stops a
    /// worker and frees its item, and tells the person of a lead one time.
    #[tokio::test]
    async fn a_new_daemon_stops_a_worker_with_no_network_and_tells_the_person_of_a_lead() {
        let server = Arc::new(Server::default());
        let world: Arc<dyn World> = server.clone();
        let mut here =
            Here::with_world(Fake::default().with_image(IMAGE), QUIET_LIMIT, Some(world)).await;
        let (_lost, worker) = here
            .started(here.start("riff-issue-12-1a2b3c4d", "issue-12"))
            .await;
        let (_kept, kept) = here
            .started(here.start("riff-issue-13-5e6f7a8b", "issue-13"))
            .await;
        let mut leads = Vec::new();
        for name in ["riff-lead-como-technologies-riff", "riff-lead-o-r"] {
            let mut start = here.start(name, "lead");
            start.terminal = true;
            let (mut client, name) = here.started(start).await;
            assert_eq!(client.next().await.unwrap(), Some(Say::Done));
            leads.push(name);
        }
        let [lost, good] = [leads[0].clone(), leads[1].clone()];

        // The restart of the daemon ended the network of two containers.
        here.fake
            .clone()
            .with_no_network(&worker)
            .with_no_network(&lost);
        here.restart().await;
        here.daemon.recover().await;

        // The worker: its item is free, and its container is stopped.
        until(|| server.said().contains(&"free issue-12".to_owned())).await;
        until(|| here.fake.calls().contains(&format!("stop {worker}"))).await;
        // The lead: one line in riff chat, and one in the status.
        let line = text::lead_lost_network("como-technologies/riff", &lost);
        until(|| chats(&server) == [format!("chat {lost}: {:?}", BotFact::LeadNoNetwork)]).await;
        let shown = status(&here.dir).await.unwrap();
        assert_eq!(
            shown.lost,
            [LostShown {
                repo: "como-technologies/riff".into(),
                name: lost.clone()
            }]
        );
        assert!(text::daemon_status(&shown, now_ms()).contains(&format!("{line}\n")));
        // The others have their network: no stop, no free, no line. A lead
        // is never stopped.
        let calls = here.fake.calls();
        for name in [&kept, &good, &lost] {
            assert!(!calls.contains(&format!("stop {name}")), "{calls:?}");
        }
        assert!(!server.said().contains(&"free issue-13".to_owned()));
        assert_eq!(chats(&server).len(), 1);
    }

    /// 01M5SMQBTA3HQXPKKK01ZGFB4H: when podman cannot say whether a
    /// container reaches the network, the session counts as connected.
    #[tokio::test]
    async fn a_new_daemon_leaves_a_session_when_podman_cannot_say_if_it_has_a_network() {
        let server = Arc::new(Server::default());
        let world: Arc<dyn World> = server.clone();
        let mut here =
            Here::with_world(Fake::default().with_image(IMAGE), QUIET_LIMIT, Some(world)).await;
        let (_worker, worker) = here
            .started(here.start("riff-issue-12-1a2b3c4d", "issue-12"))
            .await;
        let mut start = here.start("riff-lead-o-r", "lead");
        start.terminal = true;
        let (mut client, _) = here.started(start).await;
        assert_eq!(client.next().await.unwrap(), Some(Say::Done));

        here.fake.clone().with_no_answer();
        here.restart().await;
        here.daemon.recover().await;
        tokio::time::sleep(Duration::from_millis(200)).await;

        assert!(!here.fake.calls().contains(&format!("stop {worker}")));
        assert!(server.said().iter().all(|s| s.starts_with("resume ")));
        assert!(status(&here.dir).await.unwrap().lost.is_empty());
    }

    /// 01M5R56GN3DC09GAPAF69GENEZ (#1404): the live record of a wave job
    /// that an older build wrote has a wave of four fields, with no default
    /// branch. A new daemon reads it and takes the session up: its job
    /// goes on with the keep-alive of its claim. It does not remove the
    /// record as one that does not parse.
    #[tokio::test]
    async fn a_new_daemon_takes_up_a_session_with_a_wave_job_of_an_older_build() {
        let root = tempfile::tempdir().unwrap();
        let dir = dir_in(root.path());
        let name = "riff-issue-1-aaaaaaaa";
        let folder = root.path().join("sessions/issue-1");
        std::fs::create_dir_all(&folder).unwrap();
        private_dir(&dir.join(LIVE)).unwrap();
        let record = Record {
            live: Live {
                digest: String::new(),
                name: name.into(),
                session: format!("{name}-session"),
                item: "issue-1".into(),
                image: IMAGE.into(),
                since_ms: 0,
                phase: Phase::default(),
                last: String::new(),
                lead: false,
                cause: None,
            },
            folder,
            server: "http://127.0.0.1:1".into(),
            me: me(name),
            inputs: vec![user_line("Do it.")],
            closed: false,
            failed: false,
            job: Some(Job {
                wave: Wave {
                    repo: "o/r".into(),
                    main: root.path().join("r"),
                    server: "http://127.0.0.1:1".into(),
                    host: "thelio".into(),
                },
                work: crate::wave::Work::Build { issue: 1 },
            }),
            terminal: false,
            takeover: false,
            interrupt: false,
            model: None,
            github: None,
            notes_key: None,
        };
        // The wave of an older build had these four fields, and no more.
        let old = serde_json::to_value(&record).unwrap();
        let mut fields: Vec<&str> = old["job"]["wave"]
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        fields.sort_unstable();
        assert_eq!(fields, ["host", "main", "repo", "server"]);
        std::fs::write(record_path(&dir, name), old.to_string()).unwrap();
        private_dir(&session_dir(&dir, name)).unwrap();

        let fake = Fake::default().with_image(IMAGE).with_no_answer();
        let listener = listen(&dir).await.unwrap();
        riff_client::secrets::mock_store();
        let server = Arc::new(Server::default());
        let world: Arc<dyn World> = server.clone();
        let daemon = Arc::new(Daemon::new(fake, dir.clone()).unwrap().with_world(world));
        daemon.recover().await;
        tokio::spawn(daemon.serve(listener, std::future::pending()));
        let names: Vec<String> = status(&dir)
            .await
            .unwrap()
            .sessions
            .into_iter()
            .map(|l| l.name)
            .collect();
        assert_eq!(names, [name]);
        assert!(record_path(&dir, name).exists());
        assert_eq!(server.said(), [format!("resume {name}-session")]);
    }

    /// 01M53S7WDPQ2GWHJWJ6SZXZ5PN, 01M7GCESN7RY3GW6ZPP9PBM87D: a new daemon
    /// takes up a session of a job that runs. The session ends, and the
    /// daemon has no record of it: the sweep keeps its folder until the
    /// last step after the end, as the folder of the session of the job.
    #[tokio::test]
    async fn a_job_that_a_new_daemon_took_up_keeps_its_folder_to_its_last_step() {
        let gate = Arc::new(tokio::sync::Semaphore::new(0));
        let fates = [(12, sweep::Fate::Closed { pull: 40 })];
        let server = Arc::new(Server::with_fates(&fates).with_gate(gate.clone()));
        let world: Arc<dyn World> = server.clone();
        let mut here =
            Here::with_world(Fake::default().with_image(IMAGE), QUIET_LIMIT, Some(world)).await;
        let start = here.start("issue-12-9f8e7d6c", "issue-12");
        sweep::note_repo(&start.folder, "o/r").unwrap();
        let folder = start.folder.clone();
        let (name, _task, _said) = here.launched(start).await;

        here.restart().await;
        here.daemon.recover().await;
        let (mut relay, _) = Relay::connect(&session_dir(&here.dir, &name), 1, false).await;
        relay.exit(1, 0).await;
        until(|| server.said().contains(&"finish issue-12".to_owned())).await;
        until(|| here.daemon.records().is_empty()).await;
        assert!(here.daemon.sweep(None).await.is_empty());
        assert!(folder.exists(), "the steps after the end run");

        gate.add_permits(1);
        until(|| server.said().contains(&"finished issue-12".to_owned())).await;
        let start = std::time::Instant::now();
        while folder.exists() {
            assert!(start.elapsed() < isolated::HANG, "the job did not end");
            here.daemon.sweep(None).await;
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    /// 01M7GE3KYR7JZHDV5S7PKAZX57: the record of the old daemon has the
    /// seal of the key of the relay, so the new daemon keeps the notes of
    /// that relay, and of no other key.
    #[tokio::test]
    async fn a_new_daemon_takes_up_a_session_that_runs_and_drops_one_that_ended() {
        let root = tempfile::tempdir().unwrap();
        let dir = dir_in(root.path());
        let key = NoteKey::random();
        let fake = Fake::default().with_image(IMAGE);
        let run = |start: &Start| {
            let mut spec = start.spec.clone();
            spec.env.clear();
            spec
        };
        // Two records of an old daemon: one container runs, one ended.
        let folder = root.path().join("sessions/issue-1");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(EVENTS), format!("{}\n{}\n", TURN[0], TURN[1])).unwrap();
        private_dir(&dir.join(LIVE)).unwrap();
        for (name, item) in [
            ("riff-issue-1-aaaaaaaa", "issue-1"),
            ("riff-issue-2-bbbbbbbb", "issue-2"),
        ] {
            let start = Start {
                session: format!("{name}-session"),
                item: item.into(),
                folder: folder.clone(),
                spec: spec(name, &folder),
                start: "Do it.".into(),
                values: vec![],
                secrets: vec![],
                server: "http://127.0.0.1:1".into(),
                me: me(name),
                terminal: false,
                cause: None,
            };
            let record = Record {
                live: Live {
                    digest: String::new(),
                    name: name.into(),
                    session: start.session.clone(),
                    item: item.into(),
                    image: IMAGE.into(),
                    since_ms: 0,
                    phase: Phase::default(),
                    last: String::new(),
                    lead: false,
                    cause: None,
                },
                folder: folder.clone(),
                server: start.server.clone(),
                me: start.me.clone(),
                inputs: vec![user_line("Do it.")],
                closed: false,
                failed: false,
                job: None,
                terminal: false,
                takeover: false,
                interrupt: false,
                model: None,
                github: None,
                notes_key: Some(key.seal()),
            };
            std::fs::write(
                record_path(&dir, name),
                serde_json::to_string(&record).unwrap(),
            )
            .unwrap();
            private_dir(&session_dir(&dir, name)).unwrap();
            if name.contains("issue-1") {
                let _running = fake.start(&run(&start), &[]).await.unwrap();
                std::mem::forget(_running);
            }
        }

        let listener = listen(&dir).await.unwrap();
        riff_client::secrets::mock_store();
        let daemon = Arc::new(Daemon::new(fake.clone(), dir.clone()).unwrap());
        daemon.recover().await;
        tokio::spawn(daemon.serve(listener, std::future::pending()));
        let names: Vec<String> = status(&dir)
            .await
            .unwrap()
            .sessions
            .into_iter()
            .map(|l| l.name)
            .collect();
        assert_eq!(names, ["riff-issue-1-aaaaaaaa"]);
        assert!(!record_path(&dir, "riff-issue-2-bbbbbbbb").exists());
        assert!(!session_dir(&dir, "riff-issue-2-bbbbbbbb").exists());

        // The key of the relay counts for the new daemon too, and a new
        // key does not.
        let socket = session_dir(&dir, "riff-issue-1-aaaaaaaa");
        let note = |key: &NoteKey| SessionAsk::Note {
            protocol: PROTOCOL,
            line: "riff relay: the bundle.".into(),
            key: key.clone(),
        };
        assert_eq!(ask_in(&socket, &note(&key)).await, Say::Done);
        let other = NoteKey::random();
        let give = SessionAsk::NoteKey {
            protocol: PROTOCOL,
            key: other.clone(),
        };
        assert_eq!(
            ask_in(&socket, &give).await,
            Say::Failed {
                error: text::DAEMON_NOTE_KEY_TAKEN.into()
            }
        );
        assert_eq!(
            ask_in(&socket, &note(&other)).await,
            Say::Failed {
                error: text::DAEMON_NOTE_REFUSED.into()
            }
        );

        // The relay connects again: the daemon has two events, and gives
        // the input that the relay did not take.
        let (mut relay, had) = Relay::connect(&socket, 0, false).await;
        assert_eq!(had, 2);
        assert!(matches!(relay.next().await, Say::Input { .. }));
        let mut follower = Client::connect(&dir).await.unwrap();
        follower
            .ask(Ask::Follow {
                name: "riff-issue-1-aaaaaaaa".into(),
                after: 0,
            })
            .await
            .unwrap();
        relay.event(3, TURN[2]).await;
        relay.exit(4, 0).await;
        let (said, end) = to_the_end(&mut follower).await;
        assert_eq!(
            events(&said).iter().map(|l| l.0).collect::<Vec<_>>(),
            [1, 2, 3]
        );
        assert_eq!(
            end,
            Some(Say::Ended(Ended {
                code: Some(0),
                failed: false
            }))
        );
        assert_eq!(
            std::fs::read_to_string(folder.join(EVENTS))
                .unwrap()
                .lines()
                .count(),
            3
        );
        assert!(!record_path(&dir, "riff-issue-1-aaaaaaaa").exists());
    }

    #[tokio::test]
    async fn a_taken_up_session_whose_relay_and_container_end_ends() {
        assert_eq!(
            take_up_and_end(true).await,
            Some(Say::Ended(Ended {
                code: None,
                failed: true
            }))
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_taken_up_session_whose_relay_never_comes_ends_with_its_container() {
        assert_eq!(
            take_up_and_end(false).await,
            Some(Say::Ended(Ended {
                code: None,
                failed: true
            }))
        );
    }

    /// A new daemon takes up a session whose container runs. With
    /// `relay`, its relay connects. Then the container ends with no exit
    /// of the relay. It gives the last line that a follower got.
    async fn take_up_and_end(relay: bool) -> Option<Say> {
        let root = tempfile::tempdir().unwrap();
        let dir = dir_in(root.path());
        let fake = Fake::default().with_image(IMAGE);
        let folder = root.path().join("sessions/issue-1");
        std::fs::create_dir_all(&folder).unwrap();
        let name = "riff-issue-1-aaaaaaaa";
        let record = Record {
            live: Live {
                digest: String::new(),
                name: name.into(),
                session: "s".into(),
                item: "issue-1".into(),
                image: IMAGE.into(),
                since_ms: 0,
                phase: Phase::default(),
                last: String::new(),
                lead: false,
                cause: None,
            },
            folder: folder.clone(),
            server: "http://127.0.0.1:1".into(),
            me: me(name),
            inputs: vec![],
            closed: false,
            failed: false,
            job: None,
            terminal: false,
            takeover: false,
            interrupt: false,
            model: None,
            github: None,
            notes_key: None,
        };
        private_dir(&dir.join(LIVE)).unwrap();
        std::fs::write(
            record_path(&dir, name),
            serde_json::to_string(&record).unwrap(),
        )
        .unwrap();
        let mut spec = spec(name, &folder);
        spec.env.clear();
        let running = fake.start(&spec, &[]).await.unwrap();

        let listener = listen(&dir).await.unwrap();
        riff_client::secrets::mock_store();
        let daemon = Arc::new(Daemon::new(fake.clone(), dir.clone()).unwrap());
        daemon.recover().await;
        tokio::spawn(daemon.serve(listener, std::future::pending()));
        let mut follower = Client::connect(&dir).await.unwrap();
        follower
            .ask(Ask::Follow {
                name: name.into(),
                after: 0,
            })
            .await
            .unwrap();
        let relay = match relay {
            true => Some(Relay::connect(&session_dir(&dir, name), 0, false).await),
            false => None,
        };
        fake.stop(name).await.unwrap();
        drop((relay, running));
        to_the_end(&mut follower).await.1
    }

    #[tokio::test]
    async fn the_daemon_pulls_only_an_image_that_the_machine_does_not_have() {
        let (local, remote, missing) = ("img-local", "img-remote", "img-missing");
        let here = Here::new(Fake::default().with_image(local).with_registry(remote)).await;
        let mut shown = Vec::new();
        image(&here.dir, local, |l| shown.push(l.to_owned()))
            .await
            .unwrap();
        assert!(shown.is_empty());
        image(&here.dir, remote, |l| shown.push(l.to_owned()))
            .await
            .unwrap();
        assert_eq!(shown, [text::run_pulling(remote)]);
        let error = image(&here.dir, missing, |_| {})
            .await
            .unwrap_err()
            .to_string();
        assert!(error.contains(&text::run_no_image(missing)), "{error}");
        assert_eq!(
            here.fake.calls(),
            [format!("pull {remote}"), format!("pull {missing}")]
        );
    }

    #[tokio::test]
    async fn the_daemon_refuses_another_protocol_and_a_second_daemon() {
        let here = Here::new(Fake::default()).await;
        let conn = connect_in(&here.dir, SOCKET).await.unwrap();
        let (read, mut write) = conn.into_split();
        write
            .write_all(b"{\"protocol\":99,\"ask\":{\"ask\":\"status\"}}\n")
            .await
            .unwrap();
        let line = BufReader::new(read)
            .lines()
            .next_line()
            .await
            .unwrap()
            .unwrap();
        let said: Say = serde_json::from_str(&line).unwrap();
        assert_eq!(
            said,
            Say::Failed {
                error: text::daemon_protocol(99, PROTOCOL)
            }
        );
        // A line that is not a hello: the error shows no part of it.
        let mut client = Client::connect(&here.dir).await.unwrap();
        client
            .line(&serde_json::json!({"gho_secret1": 1}))
            .await
            .unwrap();
        match client.next().await.unwrap() {
            Some(Say::Failed { error }) => assert!(!error.contains("gho_secret1"), "{error}"),
            other => panic!("{other:?}"),
        }

        let error = listen(&here.dir).await.unwrap_err().to_string();
        assert!(error.contains("A riff daemon runs already"), "{error}");
    }

    #[tokio::test]
    async fn a_new_daemon_takes_the_place_of_a_socket_that_no_daemon_answers() {
        let root = tempfile::tempdir().unwrap();
        let dir = dir_in(root.path());
        drop(listen(&dir).await.unwrap());
        // The socket file stays, and no daemon answers on it. A connect
        // alone can still work: a child that another test forks holds
        // the listener until its exec.
        assert!(socket(&dir).exists());
        assert!(status(&dir).await.is_err());
        listen(&dir).await.unwrap();
    }

    /// A daemon in the folder `dir` that runs, and answers each ask in a
    /// shape that this riff cannot read: `status` to a status, and
    /// `other` to each other ask (#1856). With no `status`, it never
    /// answers a status, and holds the connection (#1923).
    async fn unreadable_daemon(dir: &Path, status: Option<Value>, other: Value) {
        let listener = listen(dir).await.unwrap();
        tokio::spawn(async move {
            let mut held = Vec::new();
            while let Ok((conn, _)) = listener.accept().await {
                let (read, mut write) = conn.into_split();
                let mut lines = BufReader::new(read).lines();
                let Ok(Some(first)) = lines.next_line().await else {
                    continue;
                };
                let hello: Value = serde_json::from_str(&first).unwrap();
                let say = match &status {
                    Some(status) if hello["ask"]["ask"] == "status" => status,
                    None if hello["ask"]["ask"] == "status" => {
                        held.push((lines, write));
                        continue;
                    }
                    _ => &other,
                };
                write
                    .write_all(format!("{say}\n").as_bytes())
                    .await
                    .unwrap();
            }
        });
    }

    /// #1856, 01M74BPK605BKMRRBQAFJE6CZZ: a daemon that runs and answers a
    /// status that this riff cannot read gives one line: the daemon runs,
    /// this riff cannot read its answer, and why. It does not say to
    /// install the daemon.
    #[tokio::test]
    async fn a_status_that_riff_cannot_read_says_that_the_daemon_runs_and_not_to_install_it() {
        let root = tempfile::tempdir().unwrap();
        let dir = dir_in(root.path());
        let ours = Build::this().to_string();
        let line = serde_json::json!({"say": "status", "pid": "724", "build": ours});
        unreadable_daemon(&dir, Some(line.clone()), line.clone()).await;

        let e = status(&dir).await.unwrap_err();
        let lines = no_answer(&dir, &e, &Units::of(Path::new("/r")), STATUS_WAIT).await;
        let fault = serde_json::from_str::<Say>(&line.to_string())
            .unwrap_err()
            .to_string();
        assert!(fault.contains("invalid type: string \"724\""), "{fault}");
        let log = "journalctl --user -u riff";
        assert_eq!(
            lines,
            [text::daemon_unreadable(
                &fault,
                &Build::this(),
                Some(&ours),
                log
            )]
        );
        assert!(
            lines[0].starts_with("The riff daemon runs, but this riff cannot read its answer: "),
            "{}",
            lines[0]
        );
        assert!(!lines[0].contains("riff daemon install"), "{}", lines[0]);
    }

    /// #1856: the answer of `riff ps` of an older daemon names no build:
    /// riff takes the build from the status of the daemon, which it cannot
    /// read either, and names the two builds and the step.
    #[tokio::test]
    async fn a_ps_that_riff_cannot_read_names_the_build_of_the_status_and_the_step() {
        let root = tempfile::tempdir().unwrap();
        let dir = dir_in(root.path());
        let old = "0.1.0 aaaa 2020-01-01T00:00:00Z";
        unreadable_daemon(
            &dir,
            Some(serde_json::json!({"say": "status", "pid": "7", "build": old})),
            serde_json::json!({"say": "ps", "daemon": "812"}),
        )
        .await;

        let e = ps(&dir).await.unwrap_err();
        let lines = no_answer(&dir, &e, &Units::of(Path::new("/r")), STATUS_WAIT).await;
        assert_eq!(lines.len(), 1, "{lines:?}");
        let line = &lines[0];
        assert!(
            line.contains(&format!(
                "The riff daemon runs the build {old}, and this riff is the build {}.",
                Build::this()
            )),
            "{line}"
        );
        assert!(
            line.contains("Start it at once: riff daemon restart."),
            "{line}"
        );
        assert!(!line.contains("riff daemon install"), "{line}");
    }

    /// #1856: a daemon that does not answer gives the lines of today: no
    /// daemon answers, and the state of the unit with the way to start it.
    #[tokio::test]
    async fn a_daemon_that_does_not_answer_gives_the_state_of_the_unit_and_how_to_start_it() {
        let root = tempfile::tempdir().unwrap();
        let dir = dir_in(root.path());
        let e = status(&dir).await.unwrap_err();
        let lines = no_answer(&dir, &e, &Units::of(Path::new("/r")), STATUS_WAIT).await;
        assert_eq!(
            lines,
            [
                text::daemon_none(&socket(&dir)),
                text::daemon_unit_state(
                    crate::service::UNIT,
                    "active",
                    "journalctl --user -u riff"
                ),
            ]
        );
        assert!(
            lines[1].contains("Start it: riff daemon install."),
            "{}",
            lines[1]
        );
    }

    /// A daemon in the folder `dir` that takes each connection and never
    /// answers (#1923). It holds each connection.
    async fn silent_daemon(dir: &Path) {
        let listener = listen(dir).await.unwrap();
        tokio::spawn(async move {
            let mut held = Vec::new();
            while let Ok((conn, _)) = listener.accept().await {
                held.push(conn);
            }
        });
    }

    /// 01M7AZENPBNJ530XH0TNZPNSM9 (#1923): a daemon that takes the
    /// connection and never answers. `riff ps` and `riff daemon status`
    /// end at the time limit with the hint of a daemon that does not
    /// answer: no answer in that time, and the state of the unit with the
    /// way to start it and to see its log.
    #[tokio::test]
    async fn a_daemon_that_never_answers_ends_riff_ps_and_riff_daemon_status_at_the_limit() {
        let root = tempfile::tempdir().unwrap();
        let dir = dir_in(root.path());
        silent_daemon(&dir).await;
        let units = Units::of(Path::new("/r"));
        let limit = Duration::from_millis(200);
        let hint = [
            text::daemon_silent(limit),
            text::daemon_unit_state(crate::service::UNIT, "active", "journalctl --user -u riff"),
        ];
        let started = std::time::Instant::now();

        let e = ps_within(&dir, limit).await.unwrap_err();
        assert_eq!(no_answer(&dir, &e, &units, limit).await, hint);
        let e = status_within(&dir, limit).await.unwrap_err();
        assert_eq!(no_answer(&dir, &e, &units, limit).await, hint);
        assert_eq!(show_ps(&dir, &units, 80, limit).await, 1);
        assert_eq!(show_status(&dir, &units, limit).await, 1);

        let took = started.elapsed();
        assert!(took >= 4 * limit, "{took:?}");
        assert!(took < Duration::from_secs(10), "{took:?}");
    }

    /// 01M7AZENPBNJ530XH0TNZPNSM9 (#1923): the answer of `riff ps` names
    /// no build, and the status of the daemon never comes. riff waits for
    /// that status at most the limit, and says that the daemon names no
    /// build.
    #[tokio::test]
    async fn a_ps_that_riff_cannot_read_waits_for_the_status_at_most_the_limit() {
        let root = tempfile::tempdir().unwrap();
        let dir = dir_in(root.path());
        let ps_line = serde_json::json!({"say": "ps", "daemon": "812"});
        unreadable_daemon(&dir, None, ps_line.clone()).await;
        let limit = Duration::from_millis(200);

        let e = ps_within(&dir, limit).await.unwrap_err();
        let fault = serde_json::from_str::<Say>(&ps_line.to_string())
            .unwrap_err()
            .to_string();
        let started = std::time::Instant::now();
        let lines = no_answer(&dir, &e, &Units::of(Path::new("/r")), limit).await;
        let took = started.elapsed();
        assert!(took >= limit && took < Duration::from_secs(10), "{took:?}");
        let log = "journalctl --user -u riff";
        assert_eq!(
            lines,
            [text::daemon_unreadable(&fault, &Build::this(), None, log)]
        );
    }

    /// 01M7AZENRZY9YGYVJ6FYYZ1TKK (#1923): the daemon asks for the
    /// processes of each container at the same time. When the list of
    /// each container hangs, the answer of `riff ps` comes in about one
    /// wait, not in one wait for each container. The three containers are
    /// the most sessions of the default limit.
    #[tokio::test(flavor = "multi_thread")]
    async fn the_hung_lists_of_the_containers_take_one_wait() {
        let names = [
            ("riff-issue-12-1a2b3c4d", "issue-12"),
            ("riff-issue-13-2b3c4d5e", "issue-13"),
            ("riff-issue-14-3c4d5e6f", "issue-14"),
        ];
        assert_eq!(names.len(), crate::room::Limit::default().sessions as usize);
        let fake = names
            .iter()
            .fold(Fake::default().with_image(IMAGE), |fake, (name, _)| {
                fake.with_hung_processes(name)
            });
        let here = Here::new(fake).await;
        let mut clients = Vec::new();
        for (name, item) in names {
            clients.push(here.started(here.start(name, item)).await);
        }
        let wait = Duration::from_secs(2);

        let started = std::time::Instant::now();
        let ps = here.daemon.ps_within(Vec::new, wait).await;
        let took = started.elapsed();

        assert_eq!(ps.containers.len(), names.len());
        let silent = text::ps_silent(wait);
        for container in &ps.containers {
            assert_eq!(container.error.as_deref(), Some(silent.as_str()));
        }
        // One wait after the other would take 6 s.
        assert!(took >= wait && took < 2 * wait, "{took:?}");
    }

    #[test]
    fn a_start_and_a_say_go_through_json() {
        let root = Path::new("/r");
        let start = Start {
            session: "s".into(),
            item: "issue-12".into(),
            folder: root.join("f"),
            spec: no_github(spec("n", &root.join("clone")), &root.join("clone")),
            start: "Do it.".into(),
            values: vec![(crate::claude_token::VAR.into(), "v".into())],
            secrets: vec!["v".into()],
            server: "http://127.0.0.1:1".into(),
            me: me("n"),
            terminal: false,
            cause: None,
        };
        let line = serde_json::to_string(&Hello {
            protocol: PROTOCOL,
            ask: Ask::Start(Box::new(start)),
        })
        .unwrap();
        let Ok(Ask::Start(back)) = hello(&line) else {
            panic!("{line}")
        };
        let clone = root.join("clone");
        assert_eq!(back.spec, no_github(spec("n", &clone), &clone));
        assert_eq!(
            back.values,
            [(crate::claude_token::VAR.to_owned(), "v".to_owned())]
        );
        assert!(back.no_github());
        assert_eq!(back.me, me("n"));
        let ended = Say::Ended(Ended {
            code: None,
            failed: true,
        });
        let line = serde_json::to_string(&ended).unwrap();
        assert_eq!(line, r#"{"say":"ended","code":null,"failed":true}"#);
        assert_eq!(serde_json::from_str::<Say>(&line).unwrap(), ended);
        assert_eq!(
            serde_json::to_string(&Then::Stop).unwrap(),
            r#"{"then":"stop"}"#
        );
        // The lines of the relay protocol.
        assert_eq!(
            serde_json::to_string(&Say::Ack { seq: 3 }).unwrap(),
            r#"{"say":"ack","seq":3}"#
        );
        assert_eq!(
            serde_json::to_string(&SessionAsk::Relay {
                protocol: 2,
                inputs: 1,
                closed: false,
                held: false,
            })
            .unwrap(),
            r#"{"ask":"relay","protocol":2,"inputs":1,"closed":false,"held":false}"#
        );
        // The hello of a relay of protocol 3 has no held.
        assert_eq!(
            serde_json::from_str::<SessionAsk>(
                r#"{"ask":"relay","protocol":3,"inputs":1,"closed":true}"#
            )
            .unwrap(),
            SessionAsk::Relay {
                protocol: 3,
                inputs: 1,
                closed: true,
                held: false,
            }
        );
        assert_eq!(
            serde_json::to_string(&Say::Hold { interrupt: true }).unwrap(),
            r#"{"say":"hold","interrupt":true}"#
        );
        assert_eq!(
            serde_json::to_string(&Say::Hold { interrupt: false }).unwrap(),
            r#"{"say":"hold","interrupt":false}"#
        );
        // The takeover from before at_end has no at_end: it interrupts.
        let line = format!(r#"{{"protocol":{PROTOCOL},"ask":{{"ask":"takeover","name":"n"}}}}"#);
        let Ok(Ask::Takeover { at_end, .. }) = hello(&line) else {
            panic!("{line}")
        };
        assert!(!at_end);
        assert_eq!(
            serde_json::to_string(&Up::Event {
                seq: 1,
                line: "{}".into()
            })
            .unwrap(),
            r#"{"relay":"event","seq":1,"line":"{}"}"#
        );
    }

    /// The riff-server of the lead, as the test plays it: it notes each
    /// keep-alive and each end, and gives a wake at once. It gives each
    /// wake of [`Server::wake_all`] to the watch of each worker, and
    /// notes each refusal. No wave runs.
    /// The forge gives the fate of the folders of each issue of `fates`.
    /// With `gh`, the fate of each other issue comes from that `gh`
    /// ([`sweep::fate_on`]), else it is [`Fate::Stays`](sweep::Fate::Stays).
    /// With `gate`, the steps after the end of a job wait for a permit of
    /// it.
    #[derive(Default)]
    pub(super) struct Server {
        said: Mutex<Vec<String>>,
        fates: BTreeMap<u64, sweep::Fate>,
        comments: Mutex<Vec<(String, u64, u64, String)>>,
        /// The branches `riff-kept/*` of the forge ([`World::delete_old_kept`]).
        kept: Mutex<Vec<sweep::KeptBranch>>,
        /// Each branch of the forge with each commit that it holds
        /// ([`World::branch_holds`]). The compare of a commit of `fault` fails.
        held: Mutex<BTreeSet<(String, String)>>,
        fault: Option<String>,
        /// Each compare that the forge got: the branch and the commit.
        compares: Mutex<Vec<(String, String)>>,
        gh: Option<crate::pr::Gh>,
        gate: Option<Arc<tokio::sync::Semaphore>>,
        watches: Mutex<Vec<mpsc::UnboundedSender<Wake>>>,
        /// The marks and the `gh` of [`World::meter`].
        meter: Option<(PathBuf, crate::pr::Gh)>,
        /// The leave marks of [`World::marks`].
        marks: Option<PathBuf>,
        /// Why [`World::lead_again`] fails, when it does: with `true`, as a
        /// clone with no main clone ([`crate::lead::NoMain`]).
        again_fault: Mutex<Option<(String, bool)>>,
        /// The main clone of each [`World::lead_again`], in order.
        again_mains: Mutex<Vec<Option<PathBuf>>>,
        /// The answer of [`World::github_token`] to each ask, by its
        /// number from 0. With none, the token of the person.
        github: Option<Arc<GiveToken>>,
        /// The number of the asks of [`World::github_token`].
        asks: std::sync::atomic::AtomicUsize,
        /// Each token of [`World::revoke_token`], with its repository.
        revoked: Mutex<Vec<(String, String)>>,
        /// The answer of [`World::daemon_token`] to each ask, by its
        /// number from 0 ([`Server::with_daemon_token`]).
        daemon: Option<Arc<GiveToken>>,
        /// The number of the asks of [`World::daemon_token`].
        daemon_asks: std::sync::atomic::AtomicUsize,
        /// The tokens of the writes of the daemon ([`World::writes`]).
        writes: Option<gh_token::Writes>,
        /// Each follow of the renews of [`World::github_renews`]: its
        /// riff-server, and where the renews go.
        renews: Mutex<Vec<(String, mpsc::UnboundedSender<riff_core::wire::GitHubRenew>)>>,
        /// A real riff-server: [`World::leave`] ends the session of the lead
        /// there too ([`Server::with_riff`]).
        riff: Option<riff_client::api::Api>,
        /// True runs the lead loop of each wave ([`World::leads`]).
        leads: bool,
        /// True while the OS keyring is locked: [`World::lead_holder`] and
        /// [`World::lead_again`] fail as the sign-in and `gh auth token`
        /// fail then (#2098).
        locked: std::sync::atomic::AtomicBool,
    }

    /// The fault of the sign-in of the person on a locked keyring, as
    /// [`crate::identity::person`] gives it.
    fn sign_in_locked() -> anyhow::Error {
        let locked = riff_client::secrets::Locked {
            host: "thelio".into(),
        };
        anyhow::Error::msg(locked)
            .context("riff cannot find your user. Unlock the keyring, or set RIFF_USER")
    }

    /// The fault of `gh auth token` that the daemon does not run on a
    /// locked keyring, as [`crate::run::host_facts`] gives it.
    fn gh_locked() -> anyhow::Error {
        let locked = riff_client::secrets::Locked {
            host: "thelio".into(),
        };
        let text = format!("{}: {locked}", text::gh_not_run("auth token"));
        crate::run::HostFault::GhLocked(text).into()
    }

    /// The answer of a fake riff-server to the ask `n` of a token.
    type GiveToken = dyn Fn(usize) -> Result<gh_token::Grant> + Send + Sync;

    /// The value of the git setting `key` that `env` gives with
    /// `GIT_CONFIG_*`, when it gives one.
    fn git_setting(env: &[Env], key: &str) -> Option<String> {
        let value_of = |name: &str| {
            env.iter().find_map(|e| match e {
                Env::Value(n, v) if n == name => Some(v.clone()),
                _ => None,
            })
        };
        let count: usize = value_of("GIT_CONFIG_COUNT")?.parse().ok()?;
        (0..count)
            .rev()
            .filter(|n| value_of(&format!("GIT_CONFIG_KEY_{n}")).as_deref() == Some(key))
            .find_map(|n| value_of(&format!("GIT_CONFIG_VALUE_{n}")))
    }

    /// A token of the session App for a worker, `token`, which ends
    /// `ends_in` from now.
    fn app_token(token: &str, ends_in: Duration) -> gh_token::Grant {
        let end = gh_token::now_secs() + i64::try_from(ends_in.as_secs()).unwrap();
        gh_token::Grant {
            token: Some(Zeroizing::new(token.to_owned())),
            acts: gh_token::ActsAs::Bot {
                bot: "riff-acme[bot]".into(),
                role: riff_core::wire::GitHubRole::Worker,
                rights: [("contents".to_owned(), "write".to_owned())].into(),
                ends: sweep::date_text(end),
                installation: Some(1010),
            },
            bot_id: Some(1101),
        }
    }

    impl Server {
        /// The fake whose [`World::leave`] also ends the session of the lead
        /// on the real riff-server of `riff`, as the live world does.
        fn with_riff(riff: riff_client::api::Api) -> Server {
            Server {
                riff: Some(riff),
                ..Server::default()
            }
        }

        /// The forge with the fate of each issue of `fates`.
        pub(super) fn with_fates(fates: &[(u64, sweep::Fate)]) -> Server {
            Server {
                fates: fates.iter().cloned().collect(),
                ..Server::default()
            }
        }

        /// The same forge, with the branches `riff-kept/*` `kept`.
        pub(super) fn with_kept(self, kept: Vec<sweep::KeptBranch>) -> Server {
            Server {
                kept: Mutex::new(kept),
                ..self
            }
        }

        /// The same forge, whose branch `branch` holds the commit `head`.
        pub(super) fn with_held(self, branch: &str, head: &str) -> Server {
            self.push(branch, head);
            self
        }

        /// A push of the commit `head` to the branch `branch`.
        pub(super) fn push(&self, branch: &str, head: &str) {
            self.held
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert((branch.to_owned(), head.to_owned()));
        }

        /// The same forge, whose compare of the commit `head` fails.
        pub(super) fn with_compare_fault(self, head: &str) -> Server {
            Server {
                fault: Some(head.to_owned()),
                ..self
            }
        }

        /// Each compare that the forge got, in order: the branch and the
        /// commit.
        pub(super) fn compares(&self) -> Vec<(String, String)> {
            self.compares
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone()
        }

        /// The names of the branches `riff-kept/*` that are left.
        pub(super) fn kept_left(&self) -> Vec<String> {
            let kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
            kept.iter().map(|b| b.name.clone()).collect()
        }

        /// The riff-server that gives `give(n)` to the ask `n` of a token.
        fn with_github(
            give: impl Fn(usize) -> Result<gh_token::Grant> + Send + Sync + 'static,
        ) -> Server {
            Server {
                github: Some(Arc::new(give)),
                ..Server::default()
            }
        }

        /// The number of the asks of a token.
        fn asks(&self) -> usize {
            self.asks.load(std::sync::atomic::Ordering::SeqCst)
        }

        /// The same riff-server, which gives `give(n)` to the ask `n` of a
        /// token for the writes of the daemon: the daemon keeps them
        /// ([`World::writes`]), and the comment `Merged in` goes out with
        /// the `gh` of the daemon.
        fn with_daemon_token(
            self,
            give: impl Fn(usize) -> Result<gh_token::Grant> + Send + Sync + 'static,
        ) -> Server {
            Server {
                daemon: Some(Arc::new(give)),
                writes: Some(gh_token::Writes::default()),
                ..self
            }
        }

        /// The number of the asks of a token for the writes of the daemon.
        fn daemon_asks(&self) -> usize {
            self.daemon_asks.load(std::sync::atomic::Ordering::SeqCst)
        }

        /// Each token that the daemon revoked, with its repository.
        fn revoked(&self) -> Vec<(String, String)> {
            self.revoked
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone()
        }

        /// The riff-server of each follow of the renews.
        fn follows(&self) -> Vec<String> {
            let renews = self.renews.lock().unwrap_or_else(PoisonError::into_inner);
            renews.iter().map(|(server, _)| server.clone()).collect()
        }

        /// Sends the renew of the install `installation` to each follow, as
        /// riff-server does when the install has new rights.
        fn renew(&self, installation: u64) {
            let renews = self.renews.lock().unwrap_or_else(PoisonError::into_inner);
            for (_, to) in renews.iter() {
                let _ = to.send(riff_core::wire::GitHubRenew { installation });
            }
        }

        /// The forge of `gh`.
        pub(super) fn with_gh(gh: crate::pr::Gh) -> Server {
            Server {
                gh: Some(gh),
                ..Server::default()
            }
        }

        /// The same forge, with the marks in `dir` and `gh` for the tokens
        /// of each container session.
        pub(super) fn with_meter(self, dir: &Path, gh: crate::pr::Gh) -> Server {
            Server {
                meter: Some((dir.to_owned(), gh)),
                ..self
            }
        }

        /// The same forge, with the leave marks in `dir`.
        pub(super) fn with_marks(self, dir: &Path) -> Server {
            Server {
                marks: Some(dir.to_owned()),
                ..self
            }
        }

        /// The same forge: the steps after the end of a job wait for a
        /// permit of `gate`.
        pub(super) fn with_gate(self, gate: Arc<tokio::sync::Semaphore>) -> Server {
            Server {
                gate: Some(gate),
                ..self
            }
        }

        /// Each comment `Merged in`: the repository, the issue, the pull
        /// request and the commit.
        pub(super) fn comments(&self) -> Vec<(String, u64, u64, String)> {
            self.comments
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone()
        }

        pub(super) fn said(&self) -> Vec<String> {
            self.said
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone()
        }

        /// The number of the watches of the workers.
        pub(super) fn watches(&self) -> usize {
            self.watches
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .len()
        }

        /// Gives `wake` to each watch of a worker.
        pub(super) fn wake_all(&self, wake: &Wake) {
            for to in self
                .watches
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .iter()
            {
                let _ = to.send(wake.clone());
            }
        }

        fn note(&self, line: String) {
            self.said
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(line);
        }
    }

    impl World for Server {
        fn leads(&self) -> bool {
            self.leads
        }

        fn github_token<'a>(
            &'a self,
            _: &'a str,
            _: &'a SessionUri,
        ) -> crate::wave::BoxFuture<'a, Result<gh_token::Grant>> {
            let Some(give) = self.github.clone() else {
                return Box::pin(async { Ok(gh_token::Grant::none(text::GH_TOKEN_NONE)) });
            };
            let n = self.asks.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Box::pin(async move { give(n) })
        }

        fn revoke_token<'a>(
            &'a self,
            repo: &'a str,
            token: &'a str,
        ) -> crate::wave::BoxFuture<'a, Result<()>> {
            self.revoked
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push((repo.to_owned(), token.to_owned()));
            Box::pin(async { Ok(()) })
        }

        fn look<'a>(
            &'a self,
            _: &'a Wave,
            _: Arc<crate::hooks::Told>,
        ) -> crate::wave::BoxFuture<'a, Result<crate::wave::Look>> {
            Box::pin(async { bail!("no wave in this test") })
        }

        fn projects<'a>(
            &'a self,
            _: &'a Wave,
        ) -> crate::wave::BoxFuture<'a, Result<Vec<riff_core::wire::ProjectFacts>>> {
            Box::pin(async { bail!("no wave in this test") })
        }

        fn pinned<'a>(
            &'a self,
            _: &'a Wave,
        ) -> crate::wave::BoxFuture<'a, Result<crate::wave::Pinned>> {
            Box::pin(async { bail!("no wave in this test") })
        }

        fn host<'a>(
            &'a self,
            _: &'a Wave,
        ) -> crate::wave::BoxFuture<'a, Result<(), crate::run::HostFault>> {
            Box::pin(async { Ok(()) })
        }

        fn begin<'a>(
            &'a self,
            _: &'a Wave,
            _: &'a crate::wave::Work,
            _: &'a crate::wave::Pinned,
        ) -> crate::wave::BoxFuture<'a, Result<Option<Start>>> {
            Box::pin(async { bail!("no wave in this test") })
        }

        fn resume(&self, record: &Record) {
            self.note(format!("resume {}", record.live.session));
        }

        fn finish<'a>(
            &'a self,
            record: &'a Record,
            _: Ended,
        ) -> crate::wave::BoxFuture<'a, Result<crate::wave::Finish>> {
            Box::pin(async move {
                self.note(format!("finish {}", record.live.item));
                if let Some(gate) = &self.gate {
                    gate.acquire().await?.forget();
                }
                self.note(format!("finished {}", record.live.item));
                Ok(crate::wave::Finish::default())
            })
        }

        fn meter(&self, _: &str) -> Option<crate::usage::Meter> {
            let (dir, gh) = self.meter.clone()?;
            Some(crate::usage::Meter { dir, gh })
        }

        fn marks(&self) -> Option<PathBuf> {
            self.marks.clone()
        }

        fn fate<'a>(
            &'a self,
            repo: &'a str,
            issue: u64,
        ) -> crate::wave::BoxFuture<'a, Result<sweep::Fate>> {
            if let Some(fate) = self.fates.get(&issue).cloned() {
                return Box::pin(async move { Ok(fate) });
            }
            if let Some(gh) = self.gh.clone() {
                let repo = repo.to_owned();
                return Box::pin(async move {
                    tokio::task::spawn_blocking(move || sweep::fate_on(&gh, &repo, issue)).await?
                });
            }
            Box::pin(async { Ok(sweep::Fate::Stays) })
        }

        fn branch_holds<'a>(
            &'a self,
            _: &'a str,
            branch: &'a str,
            head: &'a str,
        ) -> crate::wave::BoxFuture<'a, Result<bool>> {
            Box::pin(async move {
                self.compares
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push((branch.to_owned(), head.to_owned()));
                if self.fault.as_deref() == Some(head) {
                    bail!("gh api compare: HTTP 502");
                }
                let held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
                Ok(held.contains(&(branch.to_owned(), head.to_owned())))
            })
        }

        fn delete_old_kept<'a>(
            &'a self,
            _: crate::pr::Gh,
            _: &'a str,
        ) -> crate::wave::BoxFuture<'a, Result<Vec<String>>> {
            let now = sweep::date_seconds("2026-10-24T12:00:00Z").unwrap_or(0);
            let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
            let old = sweep::old_kept(&kept, now);
            kept.retain(|b| !old.contains(&b.name));
            Box::pin(async move { Ok(old) })
        }

        /// Notes the comment. With [`Server::with_daemon_token`], the
        /// comment also goes out with `gh`, as the daemon gives it.
        fn merged_in<'a>(
            &'a self,
            gh: crate::pr::Gh,
            repo: &'a str,
            issue: u64,
            pull: u64,
            commit: &'a str,
        ) -> crate::wave::BoxFuture<'a, Result<()>> {
            Box::pin(async move {
                self.comments
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push((repo.to_owned(), issue, pull, commit.to_owned()));
                if self.writes.is_some() {
                    let commit = commit.to_owned();
                    tokio::task::spawn_blocking(move || {
                        sweep::merged_in_on(&gh, issue, pull, &commit)
                    })
                    .await??;
                }
                Ok(())
            })
        }

        fn writes(&self) -> Option<&gh_token::Writes> {
            self.writes.as_ref()
        }

        fn daemon_token<'a>(
            &'a self,
            _: &'a str,
            _: &'a str,
        ) -> crate::wave::BoxFuture<'a, Result<gh_token::Grant>> {
            let Some(give) = self.daemon.clone() else {
                return Box::pin(async { Ok(gh_token::Grant::none(text::GH_TOKEN_NONE)) });
            };
            let n = self
                .daemon_asks
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Box::pin(async move { give(n) })
        }

        fn github_renews<'a>(
            &'a self,
            server: &'a str,
            _: &'a Place,
            to: mpsc::UnboundedSender<riff_core::wire::GitHubRenew>,
        ) -> crate::wave::BoxFuture<'a, ()> {
            self.renews
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push((server.to_owned(), to));
            Box::pin(std::future::pending())
        }

        fn tell<'a>(
            &'a self,
            _: &'a Wave,
            _: &'a str,
            _: Option<&'a str>,
        ) -> crate::wave::BoxFuture<'a, ()> {
            Box::pin(async {})
        }

        /// The `gh` of the forge, or a `gh` that is not there: no test
        /// reaches the real forge.
        fn gh(&self, _: &str) -> Arc<crate::pr::Gh> {
            let gh = self.gh.clone();
            Arc::new(gh.unwrap_or_else(|| crate::pr::Gh::at("/nonexistent/gh")))
        }

        fn claims<'a>(
            &'a self,
            _: &'a Wave,
        ) -> crate::wave::BoxFuture<'a, Result<std::collections::HashSet<String>>> {
            Box::pin(async { Ok(std::collections::HashSet::new()) })
        }

        fn post<'a>(
            &'a self,
            _: &'a Wave,
            _: Option<&'a str>,
            _: &'a str,
            _: riff_core::wire::Kind,
            _: Option<&'a str>,
        ) -> crate::wave::BoxFuture<'a, Result<()>> {
            Box::pin(async { Ok(()) })
        }

        fn bot<'a>(&'a self, record: &'a Record, fact: BotFact) -> crate::wave::BoxFuture<'a, ()> {
            Box::pin(async move { self.note(format!("chat {}: {fact:?}", record.live.name)) })
        }

        fn note_lead<'a>(
            &'a self,
            record: &'a Record,
            body: &'a str,
        ) -> crate::wave::BoxFuture<'a, ()> {
            Box::pin(async move { self.note(format!("note {}: {body}", record.live.name)) })
        }

        fn leave<'a>(&'a self, record: &'a Record) -> crate::wave::BoxFuture<'a, ()> {
            Box::pin(async move {
                if let Some(api) = &self.riff {
                    api.end(&record.me).await.unwrap();
                }
                self.note(format!("leave {}", record.live.session));
            })
        }

        /// The holder of the claim lead on the real riff-server of
        /// [`Server::with_riff`], as the live world reads it. With none,
        /// nobody holds it.
        fn lead_holder<'a>(
            &'a self,
            record: &'a Record,
        ) -> crate::wave::BoxFuture<'a, Result<Option<SessionUri>>> {
            Box::pin(async move {
                if self.locked.load(std::sync::atomic::Ordering::SeqCst) {
                    return Err(sign_in_locked());
                }
                let Some(api) = &self.riff else {
                    return Ok(None);
                };
                let person = person_of(&record.me);
                let thread = record.me.default_thread().unwrap();
                Ok(api.plan_show(&person, &thread).await?.lead)
            })
        }

        /// The claim lead for the lead of `record` on the real riff-server
        /// of [`Server::with_riff`], as the live world asks for it.
        fn lead_claim<'a>(
            &'a self,
            record: &'a Record,
        ) -> crate::wave::BoxFuture<'a, Result<bool>> {
            Box::pin(async move {
                self.note(format!("claim lead {}", record.live.session));
                let Some(api) = &self.riff else {
                    return Ok(false);
                };
                let person = person_of(&record.me);
                Ok(api.claim_lead(&person, &record.live.session).await?.is_ok())
            })
        }

        /// The start of the lead as the real world makes it ([`crate::lead::again`]):
        /// the spec of `claude --resume`, with a value for each variable of the host.
        fn lead_again<'a>(
            &'a self,
            main: Option<&'a Path>,
            record: &'a Record,
        ) -> crate::wave::BoxFuture<'a, Result<Start>> {
            Box::pin(async move {
                self.note(format!("start again {}", record.live.name));
                self.again_mains
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(main.map(Path::to_owned));
                if self.locked.load(std::sync::atomic::Ordering::SeqCst) {
                    return Err(gh_locked());
                }
                let fault = self
                    .again_fault
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .clone();
                match fault {
                    Some((why, true)) => return Err(crate::lead::NoMain(why).into()),
                    Some((why, false)) => bail!("{why}"),
                    None => {}
                }
                let facts = crate::run::Facts {
                    session: record.live.session.clone(),
                    item: crate::lead::ITEM.into(),
                    image: IMAGE.into(),
                    home: "/home/mike".into(),
                    user: "mike".into(),
                    plan: crate::session_clone::Plan {
                        path: record.folder.join("clone"),
                        origin: crate::session_clone::Origin::github("o/r").unwrap(),
                        main: record.folder.join("main.git"),
                        refs: crate::run::refs_in(&record.folder),
                        base: "main".parse().unwrap(),
                        checkout: crate::session_clone::Checkout::Default,
                    },
                    claude: record.folder.join("claude"),
                    sign_in: crate::run::ClaudeSignIn::Token,
                    gitconfig: None,
                    setup: Default::default(),
                };
                let repo = record.me.place().repo_text();
                let mut spec =
                    crate::lead::spec_again(&facts, &repo, &text::lead_again(&repo)).unwrap();
                spec.name = record.live.name.clone();
                let values = spec
                    .env
                    .iter()
                    .filter_map(|e| match e {
                        Env::Host(name) => Some((name.clone(), "v".to_owned())),
                        Env::Value(..) => None,
                    })
                    .collect();
                Ok(Start {
                    session: record.live.session.clone(),
                    item: crate::lead::ITEM.into(),
                    folder: record.folder.clone(),
                    start: text::lead_again(&repo),
                    spec,
                    values,
                    secrets: Vec::new(),
                    server: record.server.clone(),
                    me: record.me.clone(),
                    terminal: true,
                    cause: None,
                })
            })
        }

        fn free<'a>(&'a self, record: &'a Record) -> crate::wave::BoxFuture<'a, Result<()>> {
            Box::pin(async move {
                self.note(format!("free {}", record.live.item));
                Ok(())
            })
        }

        fn wake<'a>(&'a self, record: &'a Record) -> crate::wave::BoxFuture<'a, Result<String>> {
            Box::pin(async move { Ok(format!("a wake of {}", record.live.item)) })
        }

        fn wakes<'a>(
            &'a self,
            _: &'a Record,
            to: mpsc::UnboundedSender<Wake>,
        ) -> crate::wave::BoxFuture<'a, ()> {
            self.watches
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(to);
            Box::pin(std::future::pending())
        }

        fn refuse<'a>(
            &'a self,
            record: &'a Record,
            wake: &'a Wake,
        ) -> crate::wave::BoxFuture<'a, ()> {
            Box::pin(async move {
                self.note(format!("refuse {} {}", record.live.session, wake.seq));
            })
        }
    }

    /// Waits until `done` is true, for at most 5 s.
    pub(super) async fn until(mut done: impl FnMut() -> bool) {
        for _ in 0..500 {
            if done() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("it did not happen in 5 s");
    }

    /// The phase of the session `name` in the status of the daemon.
    async fn phase_of(dir: &Path, name: &str) -> Phase {
        status(dir)
            .await
            .unwrap()
            .sessions
            .into_iter()
            .find(|s| s.name == name)
            .map(|s| s.phase)
            .unwrap()
    }

    /// Asks a takeover of `name` that interrupts the turn, and gives the
    /// client after the first line of the daemon.
    async fn take_over(dir: &Path, name: &str) -> (Client, Say) {
        take_over_with(dir, name, false).await
    }

    /// Asks a takeover of `name`, with `at_end` or not.
    async fn take_over_with(dir: &Path, name: &str, at_end: bool) -> (Client, Say) {
        let mut taker = Client::connect(dir).await.unwrap();
        taker
            .ask(Ask::Takeover {
                name: name.into(),
                at_end,
            })
            .await
            .unwrap();
        let first = taker.next().await.unwrap().unwrap();
        (taker, first)
    }

    /// The next line of `taker` that is not an event of the session.
    async fn next_of(taker: &mut Client) -> Option<Say> {
        loop {
            match taker.next().await.unwrap() {
                Some(Say::Event { .. } | Say::Stderr { .. }) => {}
                other => return other,
            }
        }
    }

    /// A worker with its relay, after its start text and its first event.
    async fn a_worker(here: &Here) -> (Client, String, Relay) {
        let mut start = here.start("riff-issue-12-1a2b3c4d", "issue-12");
        // 01M6VD1NSHTJQGR31VZ4689S8J: the model of the session, for a
        // takeover.
        start.spec.command = ["claude", "--model", "sonnet"].map(String::from).into();
        let (client, name) = here.started(start).await;
        let socket = session_dir(&here.dir, &name);
        let (mut relay, _) = Relay::connect(&socket, 0, false).await;
        assert!(matches!(relay.next().await, Say::Input { .. }));
        relay.event(1, TURN[0]).await;
        (client, name, relay)
    }

    /// `riff relay watch` of the session `name`: the line of its next
    /// wake.
    fn wake_of(dir: &Path, name: &str) -> JoinHandle<String> {
        let socket = session_dir(dir, name);
        tokio::spawn(async move {
            let conn = connect_in(&socket, SOCKET).await.unwrap();
            let (read, mut write) = conn.into_split();
            let ask = serde_json::to_string(&SessionAsk::Watch { protocol: PROTOCOL }).unwrap();
            write
                .write_all(format!("{ask}\n").as_bytes())
                .await
                .unwrap();
            let line = BufReader::new(read)
                .lines()
                .next_line()
                .await
                .unwrap()
                .unwrap();
            drop(write);
            match serde_json::from_str::<Say>(&line).unwrap() {
                Say::Line { text } => text,
                other => panic!("{other:?}"),
            }
        })
    }

    /// 01M5NJ87YEHHGJBANM7CRYV56Z
    #[tokio::test]
    async fn a_lead_whose_sign_in_file_the_host_replaced_gets_one_line_in_riff_chat() {
        let server = Arc::new(Server::default());
        let world: Arc<dyn World> = server.clone();
        let here =
            Here::with_world(Fake::default().with_image(IMAGE), QUIET_LIMIT, Some(world)).await;
        let home = here.root.path().join("home");
        let host = home.join(".claude");
        std::fs::create_dir_all(&host).unwrap();
        let file = host.join(".credentials.json");
        std::fs::write(&file, "old").unwrap();
        let mut start = here.start("riff-lead-o-r", "lead");
        start.terminal = true;
        start.spec.binds.push(crate::runtime::Bind {
            source: crate::runtime::Source::Path(file.clone()),
            target: crate::lead::credentials_of(&home),
            write: false,
        });
        let (mut client, name) = here.started(start).await;
        assert_eq!(client.next().await.unwrap(), Some(Say::Done));
        drop(client);

        // The bind holds the file of the host: no word.
        assert!(here.daemon.stale_leads(&home).await.is_empty());

        // claude on the host signs in again: it writes a new file.
        let new = host.join(".credentials.json.new");
        std::fs::write(&new, "new").unwrap();
        std::fs::rename(&new, &file).unwrap();
        let line = text::lead_sign_in_stale(&name);
        assert_eq!(
            here.daemon.stale_leads(&home).await,
            std::slice::from_ref(&line)
        );
        assert!(
            server
                .said()
                .contains(&format!("chat {name}: {:?}", BotFact::LeadStale))
        );

        // The person heard of it once.
        assert!(here.daemon.stale_leads(&home).await.is_empty());
        let chats = server
            .said()
            .iter()
            .filter(|s| s.starts_with("chat "))
            .count();
        assert_eq!(chats, 1);
    }

    /// The lead of `como-technologies/riff` in a test.
    const LEAD: &str = "riff-lead-como-technologies-riff";

    /// Starts the lead [`LEAD`] on `here`, with the wave of its repository
    /// in the folder of the daemon. Its container started long ago. It
    /// gives its record.
    async fn started_lead(here: &Here) -> Record {
        started_lead_with(here, here.start(LEAD, "lead")).await
    }

    /// [`started_lead`], for a lead that asks riff-server for its token on
    /// GitHub.
    async fn started_lead_asking(here: &Here) -> Record {
        started_lead_with(here, here.start_asking(LEAD, "lead")).await
    }

    /// [`started_lead`] with the start `start`.
    async fn started_lead_with(here: &Here, mut start: Start) -> Record {
        let wave = Wave {
            repo: "como-technologies/riff".into(),
            main: here.root.path().to_owned(),
            server: "http://127.0.0.1:1".into(),
            host: "thelio".into(),
        };
        crate::wave::write_waves(&here.dir, &BTreeMap::from([(wave.repo.clone(), wave)])).unwrap();
        start.terminal = true;
        let (mut client, _) = here.started(start).await;
        assert_eq!(client.next().await.unwrap(), Some(Say::Done));
        let owned = here.daemon.lock().get(LEAD).cloned().unwrap();
        owned.lock().record.live.since_ms = 0;
        owned.save(&owned.lock()).unwrap();
        let record = owned.lock().record.clone();
        drop(owned);
        record
    }

    /// The transcript of the lead of `record`: its last write was `secs`
    /// seconds ago.
    fn transcript_of(record: &Record, secs: u64) {
        let project = record.folder.join("claude/projects/-clone");
        std::fs::create_dir_all(&project).unwrap();
        let name = format!("{}.jsonl", record.live.session);
        let file = std::fs::File::create(project.join(name)).unwrap();
        let ago = std::time::SystemTime::now() - Duration::from_secs(secs);
        file.set_modified(ago).unwrap();
    }

    /// `riff update`: a new file of the riff is in the place of the old
    /// one. A container that bound the old file keeps it.
    fn update_riff(here: &Here) {
        let riff = here.dir.with_file_name("static-riff");
        let new = riff.with_extension("new");
        crate::release::fake_riff(&new, None);
        std::fs::rename(&new, &riff).unwrap();
    }

    /// The lines of `said` that begin with `kind`.
    fn said_of(server: &Server, kind: &str) -> Vec<String> {
        let kind = format!("{kind} ");
        let said = server.said();
        said.into_iter().filter(|s| s.starts_with(&kind)).collect()
    }

    /// #1693, 01M6WBX2FQEHW92Y1A5HM4H8BM: the `Stop` hook of an old lead
    /// ends its turn, and the lead starts again at once, with no 5 minutes
    /// of a quiet transcript. `claude` wrote the transcript a moment before
    /// the end. A write after the end is a new turn.
    #[tokio::test]
    async fn an_old_lead_starts_again_at_the_end_of_its_turn() {
        let server = Arc::new(Server::default());
        let world: Arc<dyn World> = server.clone();
        let here =
            Here::with_world(Fake::default().with_image(IMAGE), QUIET_LIMIT, Some(world)).await;
        let record = started_lead(&here).await;
        let socket = session_dir(&here.dir, LEAD).join(SOCKET);
        update_riff(&here);

        // A turn runs: its transcript got a write 10 s ago.
        transcript_of(&record, 10);
        assert!(here.daemon.leads_again().await.is_empty());

        // The turn ends: the hook tells the daemon. A new turn starts after
        // the tail of the end, so the lead waits.
        crate::session_relay::idle(&socket).await.unwrap();
        assert!(record.folder.join(crate::lead::TURN_ENDED).is_file());
        transcript_of(&record, 0);
        let later = std::time::SystemTime::now() + crate::lead::TURN_TAIL * 2;
        let project = record.folder.join("claude/projects/-clone");
        let name = format!("{}.jsonl", record.live.session);
        let file = std::fs::File::options()
            .write(true)
            .open(project.join(name))
            .unwrap();
        file.set_modified(later).unwrap();
        assert!(here.daemon.leads_again().await.is_empty());

        // That turn ends too: the lead starts again on the new riff.
        transcript_of(&record, 1);
        crate::session_relay::idle(&socket).await.unwrap();
        let line = text::lead_started_again(LEAD);
        assert_eq!(here.daemon.leads_again().await, std::slice::from_ref(&line));
        assert!(
            said_of(&server, "chat").contains(&format!("chat {LEAD}: {:?}", BotFact::LeadStarted))
        );
        // 01M6XTS7V47RFX1G37FRGRBWCY: the mark tells an attached terminal the
        // riff of the new container.
        let again = crate::lead::Again::read(&record.folder).unwrap();
        assert!(again.started, "{again:?}");
        assert_eq!(again.riff, format!("v{}", Build::this().version));
    }

    /// 01M6WBX2FQEHW92Y1A5HM4H8BM: the end of a turn of a worker keeps no
    /// end: only the lead has one.
    #[tokio::test]
    async fn the_end_of_a_turn_of_a_worker_keeps_nothing() {
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let start = here.start("riff-issue-12-1a2b3c4d", "issue-12");
        let (_client, name) = here.started(start).await;
        let socket = session_dir(&here.dir, &name).join(SOCKET);
        crate::session_relay::idle(&socket).await.unwrap();
        let record = here.daemon.records().pop().unwrap();
        assert!(!record.folder.join(crate::lead::TURN_ENDED).exists());
    }

    /// 01M6WBX2G1PX11D89HNBAZ6MCM: the facts of the watch of a deploy: the
    /// version of the daemon, and whether its lead runs an old riff. With
    /// no watch of a deploy, the daemon asks the runtime nothing.
    #[tokio::test]
    async fn the_watch_of_a_deploy_knows_what_the_daemon_and_its_lead_run() {
        use crate::watches::{Op, Riffs, Watches};
        let server = Arc::new(Server::default());
        let world: Arc<dyn World> = server.clone();
        let here =
            Here::with_world(Fake::default().with_image(IMAGE), QUIET_LIMIT, Some(world)).await;
        started_lead(&here).await;
        let repo = "como-technologies/riff";
        let watches = Watches::new(&here.dir);
        assert_eq!(here.daemon.riffs_for(&watches).await, Riffs::default());

        let op = Op::Deploy {
            tag: "v1.0.0".into(),
            stale: None,
        };
        watches.register(repo, op, 0).unwrap();
        let riffs = here.daemon.riffs_for(&watches).await;
        assert_eq!(riffs.daemon, Build::this().semver());
        assert!(!riffs.replaced);
        assert_eq!(riffs.leads, BTreeMap::from([(repo.to_owned(), false)]));

        update_riff(&here);
        here.replaced
            .store(true, std::sync::atomic::Ordering::SeqCst);
        let riffs = here.daemon.riffs_for(&watches).await;
        assert!(riffs.replaced);
        assert_eq!(riffs.leads, BTreeMap::from([(repo.to_owned(), true)]));
    }

    /// 01M6WBX2FT7Y9FV9VGGPDBKAHM: while `riff update` replaced the binary
    /// of the daemon itself, it starts no lead again: the bind would hold a
    /// newer riff than the daemon. The new daemon does it.
    #[tokio::test]
    async fn a_daemon_on_a_replaced_riff_starts_no_lead_again() {
        let server = Arc::new(Server::default());
        let world: Arc<dyn World> = server.clone();
        let here =
            Here::with_world(Fake::default().with_image(IMAGE), QUIET_LIMIT, Some(world)).await;
        let record = started_lead(&here).await;
        update_riff(&here);
        transcript_of(&record, 600);
        here.replaced
            .store(true, std::sync::atomic::Ordering::SeqCst);
        assert!(here.daemon.leads_again().await.is_empty());
        assert_eq!(here.fake.calls(), [format!("terminal {LEAD}")]);

        // The daemon on the new riff starts it.
        here.replaced
            .store(false, std::sync::atomic::Ordering::SeqCst);
        let line = text::lead_started_again(LEAD);
        assert_eq!(here.daemon.leads_again().await, std::slice::from_ref(&line));
    }

    /// 01M5TC24PB3YC2CC8BA275WSEN
    #[tokio::test]
    async fn an_idle_lead_on_the_old_riff_starts_again_with_claude_resume_and_a_lead_in_a_turn_waits()
     {
        let server = Arc::new(Server::default());
        let world: Arc<dyn World> = server.clone();
        let here =
            Here::with_world(Fake::default().with_image(IMAGE), QUIET_LIMIT, Some(world)).await;
        let record = started_lead(&here).await;
        let terminal = format!("terminal {LEAD}");

        // The riff on disk is the riff of the lead: nothing to do.
        transcript_of(&record, 3600);
        assert!(here.daemon.leads_again().await.is_empty());

        // `riff update`. The lead is in a turn: its transcript got a write
        // 10 s ago. It waits.
        update_riff(&here);
        transcript_of(&record, 10);
        assert!(here.daemon.leads_again().await.is_empty());
        assert_eq!(here.fake.calls(), std::slice::from_ref(&terminal));

        // The turn ends. The lead is idle: the transcript is quiet.
        transcript_of(&record, 600);
        let line = text::lead_started_again(LEAD);
        assert_eq!(here.daemon.leads_again().await, std::slice::from_ref(&line));
        assert_eq!(
            here.fake.calls(),
            [terminal.clone(), format!("stop {LEAD}"), terminal]
        );

        // The new container: `claude --resume ID` of the same conversation
        // at the same path of the clone, and the bind of the new riff. This
        // daemon has no riff-server: the lead gets no token, and the fix
        // ends its prompt.
        let spec = here.fake.spec(LEAD).unwrap();
        let session = record.live.session.as_str();
        let prompt = format!(
            "{} {}",
            text::lead_again("como-technologies/riff"),
            text::lead_no_github(text::GH_TOKEN_NONE)
        );
        assert_eq!(
            spec.command[..5],
            [RELAY_BIN, "relay", "--terminal", "--", "claude"]
        );
        let resume = spec.command.iter().position(|a| a == "--resume");
        assert_eq!(
            spec.command[resume.expect("--resume")..],
            [
                "--resume",
                session,
                "--dangerously-skip-permissions",
                &prompt
            ]
        );
        assert!(!spec.command.iter().any(|a| a == "--session-id"));
        let riff = spec.binds.iter().find(|b| b.target == Path::new(RELAY_BIN));
        let riff = riff.expect("the bind of the riff");
        assert_eq!(
            riff.source,
            Source::Path(here.dir.with_file_name("static-riff"))
        );
        assert_eq!(
            here.fake.links(LEAD, Path::new(RELAY_BIN)).await.unwrap(),
            1,
            "the new container binds the file on disk"
        );

        // The person heard once, in riff chat. The lead kept its session on
        // riff-server: no leave, and the keep-alive goes on.
        assert_eq!(
            said_of(&server, "chat"),
            [format!("chat {LEAD}: {:?}", BotFact::LeadStarted)]
        );
        assert!(said_of(&server, "leave").is_empty(), "{:?}", server.said());
        assert_eq!(said_of(&server, "resume").len(), 2);
        let status = status(&here.dir).await.unwrap();
        assert!(status.sessions.iter().any(|s| s.name == LEAD && s.lead));
        // #2099: the start again for the update names its cause.
        lead_cause_is(&here, &LeadCause::Update).await;

        // On the new riff: the next look does nothing.
        assert!(here.daemon.leads_again().await.is_empty());
        assert_eq!(said_of(&server, "chat").len(), 1);
    }

    /// 01M5TC24PB3YC2CC8BA275WSEN
    #[tokio::test]
    async fn a_new_daemon_starts_again_the_lead_that_it_takes_up_on_the_old_riff() {
        let server = Arc::new(Server::default());
        let world: Arc<dyn World> = server.clone();
        let mut here =
            Here::with_world(Fake::default().with_image(IMAGE), QUIET_LIMIT, Some(world)).await;
        let record = started_lead(&here).await;
        transcript_of(&record, 600);

        // `riff update` replaces the riff, and the daemon starts again.
        update_riff(&here);
        here.restart().await;
        here.daemon.recover().await;
        assert_eq!(here.fake.calls(), [format!("terminal {LEAD}")]);

        // The new daemon owns no container of its own: it looks at the
        // container, and it takes the lead again at its start.
        let line = text::lead_started_again(LEAD);
        assert_eq!(here.daemon.leads_again().await, std::slice::from_ref(&line));
        assert_eq!(
            here.fake.calls(),
            [
                format!("terminal {LEAD}"),
                format!("stop {LEAD}"),
                format!("terminal {LEAD}")
            ]
        );
        assert_eq!(
            said_of(&server, "chat"),
            [format!("chat {LEAD}: {:?}", BotFact::LeadStarted)]
        );
        assert!(said_of(&server, "leave").is_empty(), "{:?}", server.said());
        let status = status(&here.dir).await.unwrap();
        assert!(status.sessions.iter().any(|s| s.name == LEAD && s.lead));
        assert!(here.daemon.leads_again().await.is_empty());
    }

    /// 01M6QB89JJEM9Z1V3RVZYHKYT0, 01M6QVSWWM3EA4ZS47XCKV38D0: the wave of
    /// the repository is stopped (`riff host leave`), or it never ran. The host
    /// has the part lead and no part workers. The lead starts again all the
    /// same, and the daemon starts no session for any item and runs no wave.
    #[tokio::test]
    async fn a_lead_starts_again_on_the_new_riff_when_its_host_runs_no_wave_of_the_repository() {
        let server = Arc::new(Server::default());
        let world: Arc<dyn World> = server.clone();
        let here =
            Here::with_world(Fake::default().with_image(IMAGE), QUIET_LIMIT, Some(world)).await;
        let record = started_lead(&here).await;
        transcript_of(&record, 600);
        update_riff(&here);
        let terminal = format!("terminal {LEAD}");

        // `riff host leave`: the daemon keeps no wave of the repository.
        assert!(here.daemon.stop_wave("como-technologies/riff").unwrap());
        assert!(crate::wave::read_waves(&here.dir).unwrap().is_empty());
        let repo = "como-technologies/riff";
        assert_eq!(parts::of(&here.dir, repo).word(), "lead");

        let line = text::lead_started_again(LEAD);
        assert_eq!(here.daemon.leads_again().await, std::slice::from_ref(&line));
        assert_eq!(
            here.fake.calls(),
            [terminal.clone(), format!("stop {LEAD}"), terminal],
            "the lead only: no session for an item"
        );
        // The host keeps the part lead, and has no part workers.
        assert_eq!(parts::of(&here.dir, repo).word(), "lead");
        assert_eq!(
            said_of(&server, "chat"),
            [format!("chat {LEAD}: {:?}", BotFact::LeadStarted)]
        );
        assert!(said_of(&server, "leave").is_empty(), "{:?}", server.said());
        // The restart did not run the wave again.
        assert!(crate::wave::read_waves(&here.dir).unwrap().is_empty());
        let status = status(&here.dir).await.unwrap();
        assert_eq!(status.sessions.len(), 1, "{:?}", status.sessions);
        assert!(status.sessions.iter().any(|s| s.name == LEAD && s.lead));
        assert!(status.waves.is_empty(), "{:?}", status.waves);
    }

    /// 01M5TC29A4Q94NJP7HFC75XCF3
    #[tokio::test]
    async fn a_lead_that_cannot_start_again_runs_on_and_the_person_hears_of_it_one_time() {
        let server = Arc::new(Server::default());
        let world: Arc<dyn World> = server.clone();
        let here =
            Here::with_world(Fake::default().with_image(IMAGE), QUIET_LIMIT, Some(world)).await;
        let record = started_lead(&here).await;
        transcript_of(&record, 600);
        update_riff(&here);
        let terminal = format!("terminal {LEAD}");

        // The daemon finds no main clone: the lead stays on the old riff.
        let no_main = text::lead_again_no_main("como-technologies/riff");
        *server.again_fault.lock().unwrap() = Some((no_main.clone(), true));
        let line = text::lead_again_waits(LEAD, &no_main);
        assert_eq!(here.daemon.leads_again().await, std::slice::from_ref(&line));
        assert_eq!(here.fake.calls(), std::slice::from_ref(&terminal));
        assert_eq!(
            said_of(&server, "chat"),
            [format!("chat {LEAD}: {:?}", BotFact::LeadNoMain)]
        );

        // The host fails the next try: the person heard of it already.
        *server.again_fault.lock().unwrap() = Some(("gh is not signed in".into(), false));
        assert!(here.daemon.leads_again().await.is_empty());
        assert_eq!(here.fake.calls(), std::slice::from_ref(&terminal));
        assert_eq!(said_of(&server, "chat").len(), 1);

        // The fault goes: the next look starts the lead again.
        *server.again_fault.lock().unwrap() = None;
        let started = text::lead_started_again(LEAD);
        assert_eq!(
            here.daemon.leads_again().await,
            std::slice::from_ref(&started)
        );
        let chats = said_of(&server, "chat");
        assert_eq!(chats.len(), 2, "{chats:?}");
        assert_eq!(chats[1], format!("chat {LEAD}: {:?}", BotFact::LeadStarted));
        assert!(said_of(&server, "leave").is_empty());
    }

    /// 01M5TC29A4Q94NJP7HFC75XCF3: another fault before the stop. The log
    /// of the daemon has the cause, and the fact for riff-bot is
    /// `lead_waits`: no text of the cause goes to riff chat.
    #[tokio::test]
    async fn a_lead_that_cannot_start_again_for_another_fault_tells_no_cause_in_the_chat() {
        let server = Arc::new(Server::default());
        let world: Arc<dyn World> = server.clone();
        let here =
            Here::with_world(Fake::default().with_image(IMAGE), QUIET_LIMIT, Some(world)).await;
        let record = started_lead(&here).await;
        transcript_of(&record, 600);
        update_riff(&here);
        let why = "gh is not signed in";
        *server.again_fault.lock().unwrap() = Some((why.into(), false));
        let line = text::lead_again_waits(LEAD, why);
        assert_eq!(here.daemon.leads_again().await, [line]);
        assert_eq!(
            said_of(&server, "chat"),
            [format!("chat {LEAD}: {:?}", BotFact::LeadWaits)]
        );
    }

    /// 01M5TC29A4Q94NJP7HFC75XCF3
    #[tokio::test]
    async fn a_lead_that_stopped_and_cannot_start_again_leaves_riff_server_and_the_person_starts_it()
     {
        let server = Arc::new(Server::default());
        let world: Arc<dyn World> = server.clone();
        let here =
            Here::with_world(Fake::default().with_image(IMAGE), QUIET_LIMIT, Some(world)).await;
        let record = started_lead(&here).await;
        transcript_of(&record, 600);
        update_riff(&here);

        // podman cannot run the new container.
        here.fake.refuse_start(LEAD);
        let why = format!("the fake refuses to start the session {LEAD}");
        let line = text::lead_again_failed(LEAD, &why);
        assert_eq!(here.daemon.leads_again().await, std::slice::from_ref(&line));
        let calls = here.fake.calls();
        assert_eq!(
            calls[..2],
            [format!("terminal {LEAD}"), format!("stop {LEAD}")]
        );
        assert_eq!(
            calls[2..],
            vec![format!("terminal {LEAD}"); 3],
            "three tries, then the end"
        );
        assert_eq!(
            said_of(&server, "chat"),
            [format!("chat {LEAD}: {:?}", BotFact::LeadFailed)]
        );
        // 01M6XTS7V47RFX1G37FRGRBWCY: an attached terminal waits no more for
        // a new container.
        assert_eq!(crate::lead::Again::read(&record.folder), None);
        assert_eq!(
            said_of(&server, "leave"),
            [format!("leave {}", record.live.session)]
        );
        assert!(
            !status(&here.dir)
                .await
                .unwrap()
                .sessions
                .iter()
                .any(|s| s.name == LEAD)
        );
        assert!(here.daemon.leads_again().await.is_empty());
    }

    /// 01M5TC24PB3YC2CC8BA275WSEN
    #[tokio::test]
    async fn a_worker_on_the_old_riff_is_not_started_again() {
        let server = Arc::new(Server::default());
        let world: Arc<dyn World> = server.clone();
        let here =
            Here::with_world(Fake::default().with_image(IMAGE), QUIET_LIMIT, Some(world)).await;
        let (_client, name) = here
            .started(here.start("riff-issue-12-1a2b3c4d", "issue-12"))
            .await;
        update_riff(&here);
        assert!(here.daemon.leads_again().await.is_empty());
        assert_eq!(here.fake.calls(), [format!("start {name}")]);
    }

    /// A riff-server in this process, in a running riff, where the session
    /// of the lead of [`started_lead`] is the lead of the project. Gives the
    /// API and the person.
    async fn riff_of_the_lead() -> (riff_client::api::Api, SessionUri) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, riff_server::router()).await.unwrap();
        });
        let api = riff_client::api::Api::new(&format!("http://{addr}"));
        let lead = me(LEAD);
        let user = riff_core::name::Who::new(lead.who().user(), None).unwrap();
        let person = SessionUri::new(user, lead.place().clone());
        let reason = riff_core::wire::StartReason::Process;
        api.start(&lead, reason, false).await.unwrap();
        api.lead(&person, lead.who().session().unwrap())
            .await
            .unwrap();
        let running = riff_core::wire::RiffState::Running;
        api.set_riff(&person, running).await.unwrap();
        (api, person)
    }

    /// True when the riff-server of `api` names the repository of `person`
    /// with no live lead: its wave waits for a lead.
    async fn waits_for_lead(api: &riff_client::api::Api, person: &SessionUri) -> bool {
        let thread = person.default_thread().unwrap();
        api.pauses(person).await.unwrap().waits_for_lead(&thread)
    }

    /// The daemon of a riff whose fake world ends the session of the lead on
    /// the real riff-server of `api` too, and its world.
    async fn here_with_riff(api: &riff_client::api::Api) -> (Here, Arc<Server>) {
        let server = Arc::new(Server::with_riff(api.clone()));
        let world: Arc<dyn World> = server.clone();
        let fake = Fake::default().with_image(IMAGE);
        (
            Here::with_world(fake, QUIET_LIMIT, Some(world)).await,
            server,
        )
    }

    /// The count of the starts of the container of the lead [`LEAD`] with a
    /// terminal on the fake runtime of `here`.
    fn lead_starts(here: &Here) -> usize {
        let start = format!("terminal {LEAD}");
        here.fake.calls().iter().filter(|c| **c == start).count()
    }

    /// #2099, 01M7BNP4ZYJCCEK7ZHCJ3EX3SJ: the lead [`LEAD`] on `here` runs, and
    /// `cause` started it. The line of its start names the cause in the
    /// lines of its session, as in the log, and so does its line in `riff
    /// daemon status`.
    async fn lead_cause_is(here: &Here, cause: &LeadCause) {
        let line = || {
            let owned = here.daemon.lock().get(LEAD).cloned()?;
            let state = owned.lock();
            let session = &state.record.live.session;
            let line = text::lead_starts("como-technologies/riff", LEAD, session, cause);
            state.lines.iter().any(|(_, l)| *l == line).then_some(())
        };
        until(|| line().is_some()).await;
        let status = status(&here.dir).await.unwrap();
        let live = status.sessions.iter().find(|s| s.name == LEAD).unwrap();
        assert_eq!(live.cause.as_ref(), Some(cause));
        let shown = text::daemon_status(&status, now_ms());
        let column = format!("  cause: {}\n", text::lead_cause(cause));
        assert!(shown.contains(&column), "{shown}");
    }

    /// #2099, 01M7BNP4ZYJCCEK7ZHCJ3EX3SJ: a start of the lead with a cause, as
    /// the lead loop and `riff lead move` ask for it, names the cause in
    /// the line of its start and in `riff daemon status`. A worker has no
    /// cause: its line names none.
    #[tokio::test]
    async fn a_lead_start_names_its_cause_in_its_line_and_in_the_status_and_a_worker_names_none() {
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let by: SessionUri = "riff://mike@pangolin/como-technologies/riff"
            .parse()
            .unwrap();
        let cause = LeadCause::Command {
            command: "riff lead move".into(),
            by: Box::new(by),
        };
        let start = Start {
            cause: Some(cause.clone()),
            ..here.start(LEAD, "lead")
        };
        started_lead_with(&here, start).await;
        lead_cause_is(&here, &cause).await;

        let start = here.start("riff-issue-12-1a2b3c4d", "issue-12");
        let (_client, name) = here.started(start).await;
        let status = status(&here.dir).await.unwrap();
        let worker = status.sessions.iter().find(|s| s.name == name).unwrap();
        assert_eq!(worker.cause, None);
        let shown = text::daemon_status(&status, now_ms());
        let line = shown.lines().find(|l| l.contains(&name)).unwrap();
        assert!(!line.contains("cause:"), "{line}");
    }

    /// #1791: the container of the lead ends by itself (`/exit`, a crash)
    /// long after its start. The daemon starts the lead again with `claude
    /// --resume`, as the same session: it keeps the claim lead, and the
    /// wave of the repository does not wait for a lead.
    #[tokio::test]
    async fn a_lead_that_ends_by_itself_starts_again_as_the_same_session() {
        let (api, person) = riff_of_the_lead().await;
        let (here, server) = here_with_riff(&api).await;
        let record = started_lead(&here).await;
        here.fake.stop(LEAD).await.unwrap();
        until(|| lead_starts(&here) == 2).await;
        until(|| here.daemon.lead_session("como-technologies/riff").is_some()).await;

        let spec = here.fake.spec(LEAD).unwrap();
        let session = record.live.session.as_str();
        assert!(
            spec.command.windows(2).any(|w| w == ["--resume", session]),
            "{spec:?}"
        );
        assert!(said_of(&server, "leave").is_empty());
        let holder = server.lead_holder(&record).await.unwrap().unwrap();
        assert_eq!(holder.who(), record.me.who());
        assert!(!waits_for_lead(&api, &person).await);
        // #2099: the start again after a fault names its cause.
        lead_cause_is(&here, &LeadCause::Fault).await;
    }

    /// The wait from now before the next start of a lead of the repository
    /// of [`LEAD`] on the daemon of `here` ([`crate::lead_host::Faults`]).
    fn lead_wait(here: &Here) -> Option<Duration> {
        let now = tokio::time::Instant::now();
        here.daemon
            .lead_faults()
            .left("como-technologies/riff", now)
    }

    /// #1791, 01M776RSYKJK9NETFAD8G0CCVQ: a lead that ends less than a
    /// minute after its start does not start again. Its session ends on
    /// riff-server at once, so the claim lead is free, and the wave of the
    /// repository waits for a lead. A new lead ends the wait. #2032: the
    /// end is a fault, so the next start of a lead on the host waits.
    #[tokio::test]
    async fn a_lead_that_ends_soon_after_its_start_ends_its_session_and_its_wave_waits() {
        let (api, person) = riff_of_the_lead().await;
        let (here, server) = here_with_riff(&api).await;
        let record = started_lead(&here).await;
        let owned = here.daemon.lock().get(LEAD).cloned().unwrap();
        owned.lock().record.live.since_ms = now_ms();
        drop(owned);
        assert!(!waits_for_lead(&api, &person).await);
        assert_eq!(lead_wait(&here), None);

        here.fake.stop(LEAD).await.unwrap();
        until(|| !said_of(&server, "leave").is_empty()).await;
        assert_eq!(lead_starts(&here), 1);
        let wait = lead_wait(&here).expect("the next start waits");
        assert!(wait <= Duration::from_secs(10), "{wait:?}");
        assert!(waits_for_lead(&api, &person).await);
        assert_eq!(server.lead_holder(&record).await.unwrap(), None);

        // A new lead of the repository ends the wait.
        let new = me("riff-lead-new");
        let reason = riff_core::wire::StartReason::Process;
        api.start(&new, reason, false).await.unwrap();
        api.lead(&person, new.who().session().unwrap())
            .await
            .unwrap();
        assert!(!waits_for_lead(&api, &person).await);
    }

    /// #1791: a reboot ends the container of the lead while no daemon runs,
    /// and the lead still holds the claim lead. The new daemon finds the
    /// record of the lead with no container, and starts the lead again as
    /// the same session: the wave does not wait for a lead.
    #[tokio::test]
    async fn a_lead_record_with_no_container_at_the_start_of_the_daemon_starts_again() {
        let (api, person) = riff_of_the_lead().await;
        let (mut here, server) = here_with_riff(&api).await;
        let record = started_lead(&here).await;
        here.stop().await;
        here.fake.stop(LEAD).await.unwrap();

        here.restart().await;
        here.daemon.recover().await;
        until(|| lead_starts(&here) == 2).await;
        until(|| here.daemon.lead_session("como-technologies/riff").is_some()).await;
        let session = here.daemon.lead_session("como-technologies/riff");
        assert_eq!(session.as_deref(), Some(record.live.session.as_str()));
        assert!(said_of(&server, "leave").is_empty());
        assert!(!waits_for_lead(&api, &person).await);
        // #2099: the start again at the start of the daemon names its cause.
        lead_cause_is(&here, &LeadCause::DaemonStart).await;
    }

    /// #1791: while the host of the lead was away, another session took the
    /// claim lead. The host comes back: the daemon does not start its old
    /// lead again, and ends its session.
    #[tokio::test]
    async fn a_lead_record_whose_claim_another_lead_took_does_not_start_again() {
        let (api, person) = riff_of_the_lead().await;
        let (mut here, server) = here_with_riff(&api).await;
        let record = started_lead(&here).await;
        here.stop().await;
        here.fake.stop(LEAD).await.unwrap();
        let other = me("riff-lead-other");
        let reason = riff_core::wire::StartReason::Process;
        api.start(&other, reason, false).await.unwrap();
        api.lead(&person, other.who().session().unwrap())
            .await
            .unwrap();

        here.restart().await;
        here.daemon.recover().await;
        until(|| !said_of(&server, "leave").is_empty()).await;
        assert_eq!(
            said_of(&server, "leave"),
            [format!("leave {}", record.live.session)]
        );
        assert_eq!(lead_starts(&here), 1);
        assert!(here.daemon.lead_session("como-technologies/riff").is_none());
    }

    /// The test of #2098, 01M7BN2EPE81NEN3YZ78VSSG3W: a reboot ends the
    /// container of the lead, and the keyring is locked at the start of the
    /// new daemon, as after a login with a security key. The start again of
    /// the lead fails on the keyring: the lead keeps its session, no fault
    /// counts, and the daemon tries again. The person unlocks the keyring:
    /// the first try after the unlock starts the old lead again with
    /// `claude --resume`, as the same session, with no `riff lead start`.
    /// It keeps the claim lead, and the wave does not wait for a lead.
    #[tokio::test]
    async fn a_lead_on_a_locked_keyring_at_the_start_of_the_daemon_starts_again_after_the_unlock() {
        let (api, person) = riff_of_the_lead().await;
        let (mut here, server) = here_with_riff(&api).await;
        let record = started_lead(&here).await;
        let session = record.live.session.as_str();
        here.stop().await;
        here.fake.stop(LEAD).await.unwrap();
        server
            .locked
            .store(true, std::sync::atomic::Ordering::SeqCst);

        here.restart().await;
        here.daemon.recover().await;
        until(|| said_of(&server, "start again").len() >= 3).await;
        let repo = "como-technologies/riff";
        assert_eq!(lead_starts(&here), 1);
        assert!(said_of(&server, "leave").is_empty(), "the session goes on");
        assert_eq!(lead_wait(&here), None, "no fault");
        assert_eq!(here.daemon.lead_session(repo).as_deref(), Some(session));

        // The person unlocks the keyring at the desktop.
        let tries = said_of(&server, "start again").len();
        server
            .locked
            .store(false, std::sync::atomic::Ordering::SeqCst);
        until(|| lead_starts(&here) == 2).await;
        assert!(said_of(&server, "start again").len() <= tries + 1);
        let spec = here.fake.spec(LEAD).unwrap();
        assert!(
            spec.command.windows(2).any(|w| w == ["--resume", session]),
            "{spec:?}"
        );
        until(|| here.daemon.lock().contains_key(LEAD)).await;
        assert_eq!(here.daemon.lead_session(repo).as_deref(), Some(session));
        assert!(said_of(&server, "leave").is_empty());
        let holder = server.lead_holder(&record).await.unwrap().unwrap();
        assert_eq!(holder.who(), record.me.who());
        assert!(!waits_for_lead(&api, &person).await);
        assert_eq!(lead_wait(&here), None);
    }

    /// The lead loop of a host on a riff-server where nobody holds the
    /// claim lead ([`crate::lead_host::Ground`]). It reads the leads of the
    /// daemon, and keeps each claim and each start of a new lead.
    struct FreeClaim {
        daemon: Arc<Daemon<Fake>>,
        claims: Mutex<Vec<String>>,
        starts: std::sync::atomic::AtomicUsize,
    }

    impl crate::lead_host::Ground for FreeClaim {
        fn plan<'a>(
            &'a self,
            _: &'a Wave,
        ) -> crate::wave::BoxFuture<'a, Result<riff_core::wire::PlanReply>> {
            let plan = riff_core::wire::PlanReply {
                last_lead: Some("thelio".into()),
                ..Default::default()
            };
            Box::pin(async { Ok(plan) })
        }

        fn mine(&self, wave: &Wave) -> Option<String> {
            self.daemon.lead_session(&wave.repo)
        }

        fn ran(&self, wave: &Wave) -> Option<Duration> {
            self.daemon.lead_ran(&wave.repo)
        }

        fn faults(&self) -> &crate::lead_host::Faults {
            self.daemon.lead_faults()
        }

        fn bot<'a>(&'a self, _: &'a Wave, _: BotFact) -> crate::wave::BoxFuture<'a, Result<()>> {
            Box::pin(async { Ok(()) })
        }

        fn load(&self) -> (usize, u32) {
            (0, 4)
        }

        fn claim<'a>(
            &'a self,
            _: &'a Wave,
            session: &'a str,
        ) -> crate::wave::BoxFuture<'a, Result<bool>> {
            self.claims.lock().unwrap().push(session.to_owned());
            Box::pin(async { Ok(true) })
        }

        fn start<'a>(&'a self, _: &'a Wave) -> crate::wave::BoxFuture<'a, Result<bool>> {
            self.starts
                .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Box::pin(async { Ok(true) })
        }

        fn stop<'a>(&'a self, _: &'a Wave, _: &'a str) -> crate::wave::BoxFuture<'a, Result<()>> {
            Box::pin(async { Ok(()) })
        }
    }

    /// #2098: the keyring stays locked for longer than the grace of a claim
    /// ([`riff_state::state::CLAIM_GRACE`]), so riff-server ended the claim
    /// lead of the old session, and nobody holds it. While the start again
    /// waits for the keyring, the lead loop of the host finds the old
    /// session as its lead: it claims the lead for it, and starts no new
    /// lead. After the unlock, the next try starts the old lead with
    /// `claude --resume`: one lead, the old session.
    #[tokio::test]
    async fn a_lead_on_a_locked_keyring_after_the_end_of_its_claim_is_the_one_lead_after_the_unlock()
     {
        let server = Arc::new(Server::default());
        let world: Arc<dyn World> = server.clone();
        let fake = Fake::default().with_image(IMAGE);
        let mut here = Here::with_world(fake, QUIET_LIMIT, Some(world)).await;
        let record = started_lead(&here).await;
        let session = record.live.session.clone();
        here.stop().await;
        here.fake.stop(LEAD).await.unwrap();
        server
            .locked
            .store(true, std::sync::atomic::Ordering::SeqCst);
        here.restart().await;
        here.daemon.recover().await;
        until(|| said_of(&server, "start again").len() >= 2).await;

        let wave = Wave {
            repo: "como-technologies/riff".into(),
            main: here.root.path().to_owned(),
            server: record.server.clone(),
            host: "thelio".into(),
        };
        let ground = FreeClaim {
            daemon: here.daemon.clone(),
            claims: Mutex::default(),
            starts: std::sync::atomic::AtomicUsize::new(0),
        };
        let starts = || ground.starts.load(std::sync::atomic::Ordering::SeqCst);
        let did = crate::lead_host::look(&ground, &wave).await.unwrap();
        assert_eq!(did, crate::lead_host::Did::Claimed);
        assert_eq!(
            *ground.claims.lock().unwrap(),
            std::slice::from_ref(&session)
        );
        assert_eq!(starts(), 0, "no new lead next to the old one");

        // The person unlocks the keyring at the desktop.
        server
            .locked
            .store(false, std::sync::atomic::Ordering::SeqCst);
        until(|| lead_starts(&here) == 2).await;
        until(|| here.daemon.lock().contains_key(LEAD)).await;
        let spec = here.fake.spec(LEAD).unwrap();
        assert!(
            spec.command
                .windows(2)
                .any(|w| w == ["--resume", session.as_str()]),
            "{spec:?}"
        );
        let did = crate::lead_host::look(&ground, &wave).await.unwrap();
        assert_eq!(did, crate::lead_host::Did::Claimed);
        assert_eq!(starts(), 0);
        assert_eq!(lead_starts(&here), 2, "one lead");
        assert!(said_of(&server, "leave").is_empty());
    }

    /// #2032: a lead that ended long after its start, and cannot start again,
    /// is a fault: its session ends, and the next start of a lead on the
    /// host waits.
    #[tokio::test]
    async fn a_lead_that_cannot_start_again_is_a_fault_and_the_next_start_waits() {
        let (api, _) = riff_of_the_lead().await;
        let (here, server) = here_with_riff(&api).await;
        let record = started_lead(&here).await;
        *server.again_fault.lock().unwrap() = Some(("the image is broken".into(), false));

        here.fake.stop(LEAD).await.unwrap();
        until(|| !said_of(&server, "leave").is_empty()).await;
        assert_eq!(
            said_of(&server, "leave"),
            [format!("leave {}", record.live.session)]
        );
        assert_eq!(lead_starts(&here), 1);
        let wait = lead_wait(&here).expect("the next start waits");
        assert!(wait <= Duration::from_secs(10), "{wait:?}");
    }

    /// The [`Start`] of a new lead [`LEAD`] with the session `session`.
    fn new_lead(here: &Here, session: &str) -> Start {
        Start {
            session: session.into(),
            terminal: true,
            ..here.start(LEAD, crate::lead::ITEM)
        }
    }

    /// The test of #2032: two starts of the lead at once, as `riff lead
    /// move` and the start of the daemon, make one container. Both go
    /// through the lock of the starts of the lead
    /// ([`crate::lead::one_start`]): the second finds the lead of the first
    /// under the lock, and starts nothing.
    #[tokio::test]
    async fn two_starts_of_the_lead_at_once_make_one_container() {
        let world: Arc<dyn World> = Arc::new(Server::default());
        let fake = Fake::default().with_image(IMAGE);
        let here = Here::with_world(fake, QUIET_LIMIT, Some(world)).await;
        let folder = crate::lead::folder_of(here.root.path(), "como-technologies/riff");
        // Each start does its slow steps first, as the image, the clone and
        // riff-server take a while, then asks the daemon.
        let start = |session: &str| {
            let (dir, start) = (here.dir.clone(), new_lead(&here, session));
            async move {
                tokio::time::sleep(Duration::from_millis(100)).await;
                crate::lead::ask_start(&dir, start).await?;
                Ok(start_session(&dir, LEAD).await)
            }
        };
        let repo = "como-technologies/riff";
        let (person, daemon) = tokio::join!(
            crate::lead::one_start(&here.dir, &folder, repo, start("person")),
            crate::lead::one_start(&here.dir, &folder, repo, start("daemon")),
        );
        let mut both = [person.unwrap(), daemon.unwrap()];
        both.sort_by_key(|launched| matches!(launched, crate::lead::Launched::Runs(_)));
        assert_eq!(lead_starts(&here), 1);
        let [
            crate::lead::Launched::New(new),
            crate::lead::Launched::Runs(runs),
        ] = both
        else {
            panic!("{both:?}");
        };
        assert_eq!(new, runs, "the second start finds the lead of the first");
    }

    /// The session ID of the session `name` in the status of the daemon in
    /// the folder `dir`.
    async fn start_session(dir: &Path, name: &str) -> String {
        let status = status(dir).await.unwrap();
        let live = status.sessions.iter().find(|s| s.name == name).unwrap();
        live.session.clone()
    }

    /// #2032: the start again of a lead holds the lock of the starts of the
    /// lead too. The lead ends by itself while another start on the host
    /// holds the lock and makes a new lead: the old lead does not start
    /// again, its session ends, and the host keeps the part lead.
    #[tokio::test]
    async fn a_lead_that_ends_while_another_start_makes_a_new_lead_does_not_start_again() {
        let (api, _) = riff_of_the_lead().await;
        let (here, server) = here_with_riff(&api).await;
        let record = started_lead(&here).await;
        let lock = crate::lead::start_lock(&record.folder, || {})
            .await
            .unwrap();
        here.fake.stop(LEAD).await.unwrap();
        until(|| here.daemon.lock().get(LEAD).is_none()).await;
        crate::lead::ask_start(&here.dir, new_lead(&here, "new"))
            .await
            .unwrap();
        drop(lock);

        until(|| !said_of(&server, "leave").is_empty()).await;
        assert_eq!(
            said_of(&server, "leave"),
            [format!("leave {}", record.live.session)]
        );
        assert_eq!(lead_starts(&here), 2);
        let session = here.daemon.lead_session("como-technologies/riff");
        assert_eq!(session.as_deref(), Some("new"));
        assert!(parts::of(&here.dir, "como-technologies/riff").lead);
        assert_eq!(lead_wait(&here), None, "no fault");
    }

    /// #1791: a lead that runs while another session holds the claim lead,
    /// for example after a cut of the network of its host, stops at the next
    /// look of the daemon at its leads. A lead with no claim takes it.
    #[tokio::test]
    async fn a_lead_that_lost_the_claim_stops_and_a_lead_with_no_claim_takes_it() {
        let (api, person) = riff_of_the_lead().await;
        let (here, server) = here_with_riff(&api).await;
        let record = started_lead(&here).await;
        assert!(here.daemon.leads_again().await.is_empty());
        assert_eq!(said_of(&server, "claim lead"), Vec::<String>::new());

        let other = me("riff-lead-other");
        let reason = riff_core::wire::StartReason::Process;
        api.start(&other, reason, false).await.unwrap();
        api.lead(&person, other.who().session().unwrap())
            .await
            .unwrap();
        let lines = here.daemon.leads_again().await;
        let holder = server.lead_holder(&record).await.unwrap().unwrap();
        assert_eq!(lines[0], text::lead_lost(LEAD, &holder));
        assert_eq!(
            said_of(&server, "leave"),
            [format!("leave {}", record.live.session)]
        );
        assert!(here.daemon.lead_session("como-technologies/riff").is_none());

        // The other lead ends: the next lead has no claim, and takes it. Its
        // session is live on riff-server, as the keep-alive of the daemon
        // makes it.
        api.end(&other).await.unwrap();
        api.start(&record.me, reason, false).await.unwrap();
        let record = started_lead(&here).await;
        assert!(here.daemon.leads_again().await.is_empty());
        assert_eq!(
            said_of(&server, "claim lead"),
            [format!("claim lead {}", record.live.session)]
        );
        let holder = server.lead_holder(&record).await.unwrap().unwrap();
        assert_eq!(holder.who(), record.me.who());
    }

    /// 01M77PTJN73R68Z2SRQP0F6V9T: the daemon starts the lead again on a new
    /// riff with the same session on riff-server. That is no end: the wave
    /// does not wait for a lead.
    #[tokio::test]
    async fn a_start_again_of_the_lead_for_an_update_makes_no_wave_wait() {
        let (api, person) = riff_of_the_lead().await;
        let (here, server) = here_with_riff(&api).await;
        let record = started_lead(&here).await;
        transcript_of(&record, 600);
        update_riff(&here);
        let line = text::lead_started_again(LEAD);
        assert_eq!(here.daemon.leads_again().await, [line]);
        assert!(said_of(&server, "leave").is_empty());
        assert!(!waits_for_lead(&api, &person).await);
    }

    #[tokio::test]
    async fn the_lead_runs_with_a_terminal_counts_in_no_limit_and_leaves_riff_server_at_its_end() {
        let server = Arc::new(Server::default());
        let world: Arc<dyn World> = server.clone();
        let here =
            Here::with_world(Fake::default().with_image(IMAGE), QUIET_LIMIT, Some(world)).await;
        let mut start = here.start("riff-lead-o-r", "lead");
        start.terminal = true;
        let (mut client, name) = here.started(start).await;
        assert_eq!(client.next().await.unwrap(), Some(Say::Done));
        drop(client);

        // The daemon starts it with a terminal: the relay runs claude in
        // its own place.
        assert_eq!(here.fake.calls(), ["terminal riff-lead-o-r"]);
        // Its socket says that it is the lead.
        assert!(lead_in(&session_dir(&here.dir, &name)).await);
        let spec = here.fake.spec(&name).unwrap();
        assert_eq!(
            spec.command,
            [
                "/opt/riff/riff",
                "relay",
                "--terminal",
                "--",
                "claude",
                "--effort",
                "xhigh"
            ]
        );
        // It counts in no limit, and keeps its session alive.
        assert_eq!(here.daemon.live_count(), 0);
        assert_eq!(phase_of(&here.dir, &name).await, Phase::Terminal);
        assert_eq!(server.said(), ["resume riff-lead-o-r-session"]);
        let record: Record =
            serde_json::from_str(&std::fs::read_to_string(record_path(&here.dir, &name)).unwrap())
                .unwrap();
        assert!(record.terminal && record.inputs.is_empty());

        // riff relay watch gets the next wake of the session on its
        // riff-server.
        assert_eq!(wake_of(&here.dir, &name).await.unwrap(), "a wake of lead");

        // A takeover of the lead is refused: a person attaches to it.
        let (_, refused) = take_over(&here.dir, &name).await;
        assert_eq!(
            refused,
            Say::Failed {
                error: text::takeover_terminal(&name)
            }
        );

        // At its end, the daemon ends its session on riff-server.
        here.fake.stop(&name).await.unwrap();
        until(|| server.said().len() == 2).await;
        assert_eq!(server.said()[1], "leave riff-lead-o-r-session");
        assert!(status(&here.dir).await.unwrap().sessions.is_empty());
    }

    /// 01M579Z9VRD12FRK6DSYVKDHQB: `riff daemon end NAME` frees the item
    /// of the session on riff-server first, then stops its container.
    /// The session ends. The daemon refuses the lead, and a session that
    /// it does not own.
    #[tokio::test]
    async fn an_end_frees_the_item_at_once_and_stops_the_container() {
        let server = Arc::new(Server::default());
        let world: Arc<dyn World> = server.clone();
        let here =
            Here::with_world(Fake::default().with_image(IMAGE), QUIET_LIMIT, Some(world)).await;
        let (mut client, name) = here
            .started(here.start("riff-issue-12-1a2b3c4d", "issue-12"))
            .await;
        let mut lines = Vec::new();
        let ask = Ask::End { name: name.clone() };
        ask_done(&here.dir, ask, |line| lines.push(line.to_owned()))
            .await
            .unwrap();
        assert_eq!(
            lines,
            [text::daemon_freed("issue-12"), text::daemon_ends(&name)]
        );
        assert_eq!(server.said(), ["free issue-12"]);
        let (_, end) = to_the_end(&mut client).await;
        assert!(matches!(end, Some(Say::Ended(Ended { failed: true, .. }))));
        assert!(here.fake.calls().contains(&format!("stop {name}")));
        assert!(status(&here.dir).await.unwrap().sessions.is_empty());

        let gone = ask_done(&here.dir, Ask::End { name: name.clone() }, |_| {}).await;
        assert_eq!(
            gone.unwrap_err().to_string(),
            text::daemon_no_session(&name)
        );
        let mut start = here.start("riff-lead-o-r", "lead");
        start.terminal = true;
        let (_lead, lead) = here.started(start).await;
        let refused = ask_done(&here.dir, Ask::End { name: lead.clone() }, |_| {}).await;
        assert_eq!(
            refused.unwrap_err().to_string(),
            text::daemon_end_lead(&lead)
        );
        assert!(!server.said().contains(&"free lead".to_owned()));
    }

    /// The wave of `repo` for a test, with the main clone `main`.
    fn wave_of(repo: &str, main: &Path) -> Wave {
        Wave {
            repo: repo.into(),
            main: main.to_owned(),
            server: "http://127.0.0.1:1".into(),
            host: "thelio".into(),
        }
    }

    /// #1643, 01M6QRDBD3QBBWD3Y7HTGSY5J8: the daemon gives the host the part
    /// lead when it runs a lead, and takes it when the lead ends.
    #[tokio::test]
    async fn a_lead_gives_the_host_the_part_lead_until_it_ends() {
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let repo = "como-technologies/riff";
        assert!(parts::of(&here.dir, repo).none());
        let mut start = here.start("riff-lead-o-r", "lead");
        start.terminal = true;
        let (mut client, name) = here.started(start).await;
        assert_eq!(client.next().await.unwrap(), Some(Say::Done));
        assert_eq!(parts::of(&here.dir, repo).word(), "lead");
        // The status shows it, and the facts carry it to riff who.
        let status = status(&here.dir).await.unwrap();
        assert_eq!(status.parts[0].parts.word(), "lead");
        assert_eq!(facts::of_status(&status).parts, status.parts);
        assert_eq!(lead_repos(&here.dir), BTreeSet::from([repo.to_owned()]));

        here.fake.stop(&name).await.unwrap();
        until(|| parts::of(&here.dir, repo).none()).await;
    }

    /// #1644, 01M77Y6ZEQ4A6C6E0XZ56WRE89: the last step of `riff lead
    /// restart` ends the container of the lead and waits for its end. The lead leaves
    /// riff-server, the host loses the part lead, and an update starts no
    /// lead again. With no lead to stop, the daemon says so.
    #[tokio::test]
    async fn a_stop_of_the_lead_ends_its_container_and_takes_the_part_lead() {
        let server = Arc::new(Server::default());
        let world: Arc<dyn World> = server.clone();
        let here =
            Here::with_world(Fake::default().with_image(IMAGE), QUIET_LIMIT, Some(world)).await;
        let repo = "como-technologies/riff";
        let ask = || Ask::StopLead { repo: repo.into() };
        let none = ask_done(&here.dir, ask(), |_| {}).await.unwrap_err();
        assert_eq!(none.to_string(), text::lead_stop_none(repo));

        let record = started_lead(&here).await;
        assert_eq!(parts::of(&here.dir, repo).word(), "lead");
        let mut lines = Vec::new();
        ask_done(&here.dir, ask(), |line| lines.push(line.to_owned()))
            .await
            .unwrap();
        assert_eq!(lines[0], text::lead_stopped(LEAD));
        assert!(here.fake.calls().contains(&format!("stop {LEAD}")));
        assert!(status(&here.dir).await.unwrap().sessions.is_empty());
        assert!(parts::of(&here.dir, repo).none());
        until(|| !said_of(&server, "leave").is_empty()).await;
        assert_eq!(
            said_of(&server, "leave"),
            [format!("leave {}", record.live.session)]
        );

        // An update starts no lead: no container, no record.
        transcript_of(&record, 600);
        update_riff(&here);
        assert!(here.daemon.leads_again().await.is_empty());
        let none = ask_done(&here.dir, ask(), |_| {}).await.unwrap_err();
        assert_eq!(none.to_string(), text::lead_stop_none(repo));
    }

    /// #1644: a host that gave workers keeps the part workers when its lead
    /// stops, and goes on serving the repository. A stop of the lead of
    /// another repository ends nothing.
    #[tokio::test]
    async fn a_stop_of_the_lead_keeps_the_part_workers_and_the_service_of_the_host() {
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let repo = "como-technologies/riff";
        let served = Wave {
            repo: repo.into(),
            main: here.root.path().to_owned(),
            server: "http://127.0.0.1:1".into(),
            host: "thelio".into(),
        };
        remote::serve_in_file(&here.dir, &served).unwrap();
        parts::set(&here.dir, repo, |p| p.workers = true).unwrap();
        let mut start = here.start(LEAD, "lead");
        start.terminal = true;
        let (_client, _) = here.started(start).await;
        assert_eq!(parts::of(&here.dir, repo).word(), "workers and lead");

        let other = ask_done(
            &here.dir,
            Ask::StopLead {
                repo: "o/other".into(),
            },
            |_| {},
        )
        .await;
        assert_eq!(
            other.unwrap_err().to_string(),
            text::lead_stop_none("o/other")
        );
        assert!(
            status(&here.dir)
                .await
                .unwrap()
                .sessions
                .iter()
                .any(|s| s.name == LEAD)
        );

        let mut lines = Vec::new();
        let ask = Ask::StopLead { repo: repo.into() };
        ask_done(&here.dir, ask, |line| lines.push(line.to_owned()))
            .await
            .unwrap();
        assert_eq!(lines, [text::lead_stopped(LEAD)], "the host serves on");
        assert_eq!(parts::of(&here.dir, repo).word(), "workers");
        assert!(remote::read_served(&here.dir).unwrap().contains_key(repo));
    }

    /// #1644, 01M6QVSWQZE41BMQ6YN2963C4V, 01M7EAZ9N9DY7JPXZP1V8JY01E
    /// (#2151): the daemon serves the repository of a lead that starts,
    /// with the main clone of the wave of the repository. The alternates of
    /// the clone of the lead name another folder, whose git config names a
    /// program: the daemon takes no main clone from them, and runs no git
    /// there. It changes nothing for a repository that it serves. A lead
    /// with no wave gives no service.
    #[tokio::test]
    async fn a_lead_makes_its_daemon_serve_the_repository_with_the_main_clone_of_its_wave() {
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let repo = "como-technologies/riff";
        let mut start = here.start(LEAD, "lead");
        start.terminal = true;
        let (_client, _) = here.started(start).await;
        // The daemon runs no wave of the repository.
        assert!(remote::read_served(&here.dir).unwrap().is_empty());
        assert_eq!(parts::of(&here.dir, repo).word(), "lead");

        // The lead names a hostile folder in the alternates of its clone.
        let record = here.daemon.records().remove(0);
        let hostile = here.root.path().join("hostile");
        let mark = here.root.path().join("mark");
        crate::host_git::hostile_clone(&hostile, &mark);
        let info = record.folder.join("clone/.git/objects/info");
        std::fs::create_dir_all(&info).unwrap();
        std::fs::write(
            info.join("alternates"),
            format!("{}\n", hostile.join(".git/objects").display()),
        )
        .unwrap();
        here.daemon.serve_lead(&record);
        assert!(remote::read_served(&here.dir).unwrap().is_empty());

        // With a wave, the daemon serves the main clone of the wave.
        let main = here.root.path().join("main");
        let wave = Wave {
            repo: repo.into(),
            main: main.clone(),
            server: record.server.clone(),
            host: record.me.place().host().to_owned(),
        };
        crate::wave::write_waves(&here.dir, &BTreeMap::from([(repo.to_owned(), wave)])).unwrap();
        here.daemon.serve_lead(&record);
        let served = remote::read_served(&here.dir).unwrap();
        assert_eq!(served[repo].wave.main, main);
        assert_eq!(served[repo].wave.host, record.me.place().host());
        assert_eq!(served[repo].wave.server, record.server);
        // A second call keeps the service as it is.
        here.daemon.serve_lead(&record);
        assert_eq!(remote::read_served(&here.dir).unwrap(), served);
        assert!(!mark.exists(), "the program of the hostile folder ran");
    }

    /// 01M7EAZ9N9DY7JPXZP1V8JY01E (#2151): the host runs no wave of the
    /// repository of a lead, and the alternates of the clone of the lead
    /// name another folder. The start again takes the main clone that the
    /// daemon serves for the repository.
    #[tokio::test]
    async fn a_lead_starts_again_from_the_main_clone_that_the_daemon_serves_not_from_its_clone() {
        let server = Arc::new(Server::default());
        let world: Arc<dyn World> = server.clone();
        let here =
            Here::with_world(Fake::default().with_image(IMAGE), QUIET_LIMIT, Some(world)).await;
        let record = started_lead(&here).await;
        transcript_of(&record, 600);
        update_riff(&here);
        let repo = "como-technologies/riff";
        let info = record.folder.join("clone/.git/objects/info");
        std::fs::create_dir_all(&info).unwrap();
        let hostile = here.root.path().join("hostile");
        let alternates = format!("{}\n", hostile.join(".git/objects").display());
        std::fs::write(info.join("alternates"), alternates).unwrap();

        // The daemon serves the repository from another main clone, and
        // runs no wave of it.
        let mut wave = remote::read_served(&here.dir).unwrap()[repo].wave.clone();
        let served = here.root.path().join("served");
        wave.main = served.clone();
        remote::serve_in_file(&here.dir, &wave).unwrap();
        assert!(here.daemon.stop_wave(repo).unwrap());
        let line = text::lead_started_again(LEAD);
        assert_eq!(here.daemon.leads_again().await, std::slice::from_ref(&line));
        assert_eq!(*server.again_mains.lock().unwrap(), [Some(served)]);
    }

    /// #1643, 01M6QRDB4WQ1WD3NTZ50XXXJPC, 01M6QRDB7KVR8954B00RTETEK4,
    /// 01M6QRDBG1JTX5NV1C8TB7AG36: a join gives the part workers, and a
    /// leave takes it. A host with no other part stops serving the
    /// repository and removes the main clone that its daemon made.
    #[tokio::test]
    async fn a_leave_takes_the_part_workers_and_a_host_with_no_part_stops_serving() {
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let none = crate::room::Change {
            sessions: Some(0),
            ..crate::room::Change::default()
        };
        crate::room::set(&here.dir, none).unwrap();
        let made = here.dir.join(remote::CLONES).join("o/r");
        std::fs::create_dir_all(made.join(".git")).unwrap();
        here.daemon.join_repo(wave_of("o/r", &made), None).unwrap();
        assert_eq!(parts::of(&here.dir, "o/r").word(), "workers");
        assert!(
            crate::wave::read_waves(&here.dir)
                .unwrap()
                .contains_key("o/r")
        );
        assert!(remote::read_served(&here.dir).unwrap().contains_key("o/r"));
        assert_eq!(status(&here.dir).await.unwrap().waves[0].repo, "o/r");

        let lines = here.daemon.leave_repo("o/r", false).await.unwrap();
        assert_eq!(
            lines,
            [
                text::leave_stops("o/r"),
                text::retire_stops("o/r"),
                text::retire_removes("o/r", &made)
            ]
        );
        assert!(parts::of(&here.dir, "o/r").none());
        assert!(crate::wave::read_waves(&here.dir).unwrap().is_empty());
        assert!(remote::read_served(&here.dir).unwrap().is_empty());
        assert!(!made.exists());
        assert!(status(&here.dir).await.unwrap().waves.is_empty());
        // The host has nothing to leave now.
        let again = here.daemon.leave_repo("o/r", false).await.unwrap_err();
        assert_eq!(again.to_string(), text::leave_not_joined("o/r"));
    }

    /// #1643: a leave keeps the repository served for a lead, and the clone
    /// of a person stays also when the host has no part at all.
    #[tokio::test]
    async fn a_leave_keeps_serving_for_a_lead_and_never_removes_the_clone_of_a_person() {
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let none = crate::room::Change {
            sessions: Some(0),
            ..crate::room::Change::default()
        };
        crate::room::set(&here.dir, none).unwrap();
        let mine = here.root.path().join("mine");
        std::fs::create_dir_all(mine.join(".git")).unwrap();
        here.daemon.join_repo(wave_of("o/r", &mine), None).unwrap();
        parts::set(&here.dir, "o/r", |p| p.lead = true).unwrap();
        let lines = here.daemon.leave_repo("o/r", false).await.unwrap();
        assert_eq!(lines, [text::leave_stops("o/r")]);
        assert_eq!(parts::of(&here.dir, "o/r").word(), "lead");
        assert!(remote::read_served(&here.dir).unwrap().contains_key("o/r"));

        // The lead ends: the host has no part, and stops serving.
        parts::set(&here.dir, "o/r", |p| p.lead = false).unwrap();
        assert_eq!(here.daemon.retire("o/r"), [text::retire_stops("o/r")]);
        assert!(remote::read_served(&here.dir).unwrap().is_empty());
        assert!(mine.exists());
    }

    /// #1793, 01M77Y6ZHM0V6YQ3XJEVJ8J5PC: `riff host join --no-lead` runs the
    /// wave and no lead loop, and the host keeps the choice in its parts.
    /// The rollout of a lead, with no choice, keeps it. `riff host join`
    /// starts the lead loop again. A lead that runs on the host goes on
    /// after `--no-lead`, and the join says so.
    #[tokio::test]
    async fn a_join_with_no_lead_runs_the_wave_and_no_lead_loop() {
        let server = Arc::new(Server {
            leads: true,
            ..Server::default()
        });
        let world: Arc<dyn World> = server.clone();
        let fake = Fake::default().with_image(IMAGE);
        let here = Here::with_world(fake, QUIET_LIMIT, Some(world)).await;
        let none = crate::room::Change {
            sessions: Some(0),
            ..crate::room::Change::default()
        };
        crate::room::set(&here.dir, none).unwrap();
        let repo = "como-technologies/riff";
        let main = here.root.path().join("main");
        std::fs::create_dir_all(main.join(".git")).unwrap();
        let join = |no_lead| {
            here.daemon
                .join_repo(wave_of(repo, &main), no_lead)
                .unwrap()
        };

        assert!(join(Some(true)).is_empty());
        assert_eq!(parts::of(&here.dir, repo).word(), "workers, no lead");
        assert_eq!(status(&here.dir).await.unwrap().waves[0].repo, repo);
        assert!(!here.daemon.claims_lead(repo));
        assert!(!here.daemon.lead_loop_runs(repo));
        join(None);
        assert!(!here.daemon.lead_loop_runs(repo), "the rollout keeps it");

        assert!(join(Some(false)).is_empty());
        assert_eq!(parts::of(&here.dir, repo).word(), "workers");
        assert!(here.daemon.claims_lead(repo));
        assert!(here.daemon.lead_loop_runs(repo));
        join(None);
        assert!(here.daemon.lead_loop_runs(repo));

        let mut start = here.start(LEAD, "lead");
        start.terminal = true;
        let (_client, _) = here.started(start).await;
        assert_eq!(join(Some(true)), [text::join_lead_goes_on(repo)]);
        assert!(!here.daemon.lead_loop_runs(repo));
        assert_eq!(
            parts::of(&here.dir, repo).word(),
            "workers and lead, no new lead"
        );
        let status = status(&here.dir).await.unwrap();
        assert!(status.sessions.iter().any(|s| s.name == LEAD), "it goes on");
    }

    /// #1643, 01M6QRDB7KVR8954B00RTETEK4: `riff host leave --now` ends the
    /// sessions of the repository but the lead, frees their items on
    /// riff-server, and ends a leave of a host that gave no workers.
    #[tokio::test]
    async fn a_leave_now_ends_the_sessions_and_frees_their_items() {
        let server = Arc::new(Server::default());
        let world: Arc<dyn World> = server.clone();
        let here =
            Here::with_world(Fake::default().with_image(IMAGE), QUIET_LIMIT, Some(world)).await;
        let repo = "como-technologies/riff";
        parts::set(&here.dir, repo, |p| p.workers = true).unwrap();
        let (mut client, worker) = here
            .started(here.start("riff-issue-12-1a2b3c4d", "issue-12"))
            .await;
        let mut lead = here.start("riff-lead-o-r", "lead");
        lead.terminal = true;
        let (_lead, lead) = here.started(lead).await;
        assert!(here.daemon.status().await.leaving.is_empty());

        // A leave without --now lets the session go on.
        let lines = here.daemon.leave_repo(repo, false).await.unwrap();
        assert_eq!(
            lines,
            [text::leave_stops(repo), text::leave_goes_on(repo, 1)]
        );
        assert!(here.fake.calls().iter().all(|c| !c.starts_with("stop ")));
        assert!(!parts::of(&here.dir, repo).workers);
        // 01M6WJYQJ58MHQF1XPXXZW2ET6: the status and the facts name the
        // repository and the session that goes on to its end, and not the
        // lead.
        let status = here.daemon.status().await;
        let goes_on = riff_client::daemons::Leaving {
            repo: repo.into(),
            sessions: vec![worker.clone()],
        };
        assert_eq!(status.leaving, [goes_on]);
        assert_eq!(facts::of_status(&status).leaving, status.leaving);

        // A leave with --now ends it, also with no part workers any more.
        let lines = here.daemon.leave_repo(repo, true).await.unwrap();
        assert_eq!(
            lines,
            [text::daemon_freed("issue-12"), text::daemon_ends(&worker)]
        );
        let said = server.said();
        assert!(said.contains(&"free issue-12".to_owned()), "{said:?}");
        assert!(!said.contains(&"free lead".to_owned()), "{said:?}");
        let (_, end) = to_the_end(&mut client).await;
        assert!(matches!(end, Some(Say::Ended(Ended { failed: true, .. }))));
        assert!(here.fake.calls().contains(&format!("stop {worker}")));
        assert!(!here.fake.calls().contains(&format!("stop {lead}")));
        // The lead goes on, and the host serves nothing for it yet: no part
        // workers, so nothing to leave.
        let again = here.daemon.leave_repo(repo, true).await.unwrap_err();
        assert_eq!(again.to_string(), text::leave_not_joined(repo));
    }

    /// #1643, 01M6QRCW89MXNTVKSCS2BCE0GX: at the first start on a riff with
    /// parts, a wave gives the part workers and a lead gives the part lead.
    /// A later start changes nothing.
    #[tokio::test]
    async fn the_first_start_gives_the_parts_from_the_waves_and_the_leads() {
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let repo = "como-technologies/riff";
        let mut start = here.start("riff-lead-o-r", "lead");
        start.terminal = true;
        let (mut client, _) = here.started(start).await;
        assert_eq!(client.next().await.unwrap(), Some(Say::Done));
        // The state of an older riff: a wave and a lead, no parts file.
        let waves = BTreeMap::from([("o/old".to_owned(), wave_of("o/old", Path::new("/src/o")))]);
        crate::wave::write_waves(&here.dir, &waves).unwrap();
        std::fs::remove_file(here.dir.join(parts::FILE)).unwrap();
        here.daemon.parts_start();
        assert_eq!(parts::of(&here.dir, "o/old").word(), "workers");
        assert_eq!(parts::of(&here.dir, repo).word(), "lead");
        // The second start changes nothing.
        crate::wave::write_waves(&here.dir, &BTreeMap::new()).unwrap();
        here.daemon.parts_start();
        assert_eq!(parts::of(&here.dir, "o/old").word(), "workers");
    }

    /// #1643, 01M6QRCW89MXNTVKSCS2BCE0GX: a leave holds over a new start of
    /// the daemon, and a repository served with no part is not served after
    /// it.
    #[tokio::test]
    async fn a_new_daemon_runs_no_wave_after_a_leave_and_serves_only_a_repository_with_a_part() {
        let root = tempfile::tempdir().unwrap();
        let dir = dir_in(root.path());
        std::fs::create_dir_all(&dir).unwrap();
        let mine = root.path().join("mine");
        let old = remote::serve_in_file(&dir, &wave_of("o/left", &mine)).unwrap();
        let _ = old;
        remote::serve_in_file(&dir, &wave_of("o/lead", &mine)).unwrap();
        remote::serve_in_file(&dir, &wave_of("o/none", &mine)).unwrap();
        // The state after a leave: the file has the parts, and a wave of an
        // older state is still in waves.json.
        parts::first_start(&dir, [], []).unwrap();
        parts::set(&dir, "o/lead", |p| p.lead = true).unwrap();
        let waves = BTreeMap::from([("o/left".to_owned(), wave_of("o/left", &mine))]);
        crate::wave::write_waves(&dir, &waves).unwrap();

        let daemon = Arc::new(Daemon::new(Fake::default(), dir.clone()).unwrap());
        daemon.run_waves();
        daemon.serve_repos();
        assert!(daemon.waves_shown().is_empty());
        assert!(crate::wave::read_waves(&dir).unwrap().is_empty());
        let served = remote::read_served(&dir).unwrap();
        assert_eq!(served.keys().collect::<Vec<_>>(), ["o/lead"]);
    }

    /// 01M579Z9SAN24QGN1VV5C7EHM9: a daemon that runs the riff on disk
    /// does not start again for `riff daemon restart`, and says so.
    #[tokio::test]
    async fn a_restart_of_a_daemon_on_the_riff_on_disk_does_nothing() {
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let mut lines = Vec::new();
        ask_done(&here.dir, Ask::Restart, |line| lines.push(line.to_owned()))
            .await
            .unwrap();
        let build = Build::this().to_string();
        assert_eq!(
            lines,
            [text::daemon_restart(remote::Restart::Newest, &build)]
        );
    }

    /// With the limit 0, the wave of `o/r` of `daemon` in the folder
    /// `dir`: it waits for room always (01M5MS1Q78AFEY3ZVXNAQXM1FJ).
    async fn a_wave_that_waits<R: Runtime + 'static>(daemon: &Arc<Daemon<R>>, dir: &Path) {
        let none = crate::room::Change {
            sessions: Some(0),
            ..crate::room::Change::default()
        };
        crate::room::set(dir, none).unwrap();
        let wave = Wave {
            repo: "o/r".into(),
            main: dir.join("r"),
            server: "http://127.0.0.1:1".into(),
            host: "thelio".into(),
        };
        crate::wave::write_waves(dir, &BTreeMap::from([(wave.repo.clone(), wave)])).unwrap();
        daemon.run_waves();
        until(|| daemon.room().waiting().contains(&text::wave_slot("o/r"))).await;
    }

    /// 01M579Z9SAN24QGN1VV5C7EHM9, 01M5MS1Q78AFEY3ZVXNAQXM1FJ: a daemon
    /// on an old riff starts again only when no session runs and no
    /// start of `riff run` waits, after the reply. A start of a wave that
    /// waits for room with the limit 0 does not keep it.
    #[tokio::test]
    async fn a_restart_on_an_old_riff_waits_for_a_start_of_riff_run_and_not_of_a_wave() {
        let root = tempfile::tempdir().unwrap();
        let asked = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counted = asked.clone();
        let again = remote::Again {
            old: Box::new(|| true),
            restart: Box::new(move || {
                counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                Ok(())
            }),
        };
        let dir = dir_in(root.path());
        std::fs::create_dir_all(&dir).unwrap();
        let daemon = Arc::new(
            Daemon::new(Fake::default(), dir.clone())
                .unwrap()
                .with_again(again),
        );
        let build = Build::this().to_string();
        a_wave_that_waits(&daemon, &dir).await;
        // A start of `riff run` that waits for room.
        let room = daemon.room().clone();
        let waits =
            tokio::spawn(async move { room.admit("riff-issue-12-1a2b3c4d", || 0, |_| {}).await });
        until(|| daemon.room().waiting().len() == 2).await;
        assert_eq!(
            daemon.restart_now().await,
            text::daemon_restart(remote::Restart::Later(1), &build)
        );
        waits.abort();
        let _ = waits.await;
        assert_eq!(daemon.room().waiting(), [text::wave_slot("o/r")]);
        assert_eq!(
            daemon.restart_now().await,
            text::daemon_restart(remote::Restart::Now, &build)
        );
        assert_eq!(asked.load(std::sync::atomic::Ordering::SeqCst), 0);
        tokio::time::sleep(RESTART_DELAY + Duration::from_secs(1)).await;
        assert_eq!(asked.load(std::sync::atomic::Ordering::SeqCst), 1);
    }

    /// #1262: a daemon that runs the wave of a repository serves it at
    /// its start, with the server of the wave, and keeps a repository
    /// that it serves already.
    #[tokio::test]
    async fn the_start_serves_the_repository_of_each_wave() {
        let root = tempfile::tempdir().unwrap();
        let dir = dir_in(root.path());
        std::fs::create_dir_all(&dir).unwrap();
        let wave = |repo: &str, server: &str| Wave {
            repo: repo.into(),
            main: root.path().join(repo),
            server: server.into(),
            host: "pangolin".into(),
        };
        let waves = [
            ("o/new".to_owned(), wave("o/new", "http://127.0.0.1:1")),
            ("o/old".to_owned(), wave("o/old", "http://127.0.0.1:2")),
        ]
        .into_iter()
        .collect();
        crate::wave::write_waves(&dir, &waves).unwrap();
        let old = remote::serve_in_file(&dir, &wave("o/old", "http://127.0.0.1:3")).unwrap();
        Daemon::new(Fake::default(), dir.clone())
            .unwrap()
            .serve_repos();
        let served = remote::read_served(&dir).unwrap();
        assert_eq!(served["o/new"].wave.server, "http://127.0.0.1:1");
        assert_eq!(served["o/old"], old);
    }

    /// The result of a turn that an interrupt stopped, as `claude -p`
    /// gives it.
    const STOPPED: &str =
        r#"{"type":"result","subtype":"error_during_execution","is_error":true,"num_turns":3}"#;

    #[tokio::test]
    async fn a_takeover_interrupts_the_turn_of_the_worker_and_gives_it_back_with_one_input() {
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let (mut client, name, mut relay) = a_worker(&here).await;
        assert_eq!(phase_of(&here.dir, &name).await, Phase::Works);

        let (mut taker, first) = take_over(&here.dir, &name).await;
        assert_eq!(
            first,
            Say::Line {
                text: text::takeover_interrupts(&name)
            }
        );
        // The relay interrupts claude and closes its stdin: the turn
        // stops with an error, which is no fail of the session.
        assert_eq!(relay.next().await, Say::Hold { interrupt: true });
        assert_eq!(phase_of(&here.dir, &name).await, Phase::Holds);
        relay.event(2, TURN[1]).await;
        relay.event(3, STOPPED).await;
        relay.send(&Up::Held).await;
        assert_eq!(
            next_of(&mut taker).await,
            Some(Say::Held {
                session: "riff-issue-12-1a2b3c4d-session".into(),
                model: Some("sonnet".into())
            })
        );
        assert_eq!(phase_of(&here.dir, &name).await, Phase::Taken);
        let record = record_of(&here.dir, &name);
        assert!(record.interrupt && record.closed && !record.failed);

        // The terminal of the person ended: the session goes on.
        taker.go_on().await.unwrap();
        assert_eq!(next_of(&mut taker).await, Some(Say::Done));
        assert_eq!(relay.next().await, Say::GoOn);
        let go_on = user_line(text::TAKEOVER_GO_ON);
        assert_eq!(
            relay.next().await,
            Say::Input {
                line: go_on.clone()
            }
        );
        assert_eq!(phase_of(&here.dir, &name).await, Phase::Works);
        let record = record_of(&here.dir, &name);
        assert_eq!(record.inputs, [user_line("Do it."), go_on]);
        assert!(!record.takeover && !record.closed && !record.interrupt);

        // The new turn ends as each turn: the close, then the exit.
        relay.event(4, TURN[2]).await;
        relay.exit(5, 0).await;
        let (said, end) = to_the_end(&mut client).await;
        assert_eq!(events(&said).len(), 4);
        assert_eq!(
            end,
            Some(Say::Ended(Ended {
                code: Some(0),
                failed: false
            }))
        );
    }

    /// A fake `gh` in `dir`: a POST of a comment adds its body to the
    /// file `posted`. It writes a new file and renames it, so a test
    /// that waits for `posted` never reads a part of the body (#1259).
    /// With `down`, each call notes itself in the file `tried` and
    /// fails.
    fn usage_gh(dir: &Path, down: bool) -> crate::pr::Gh {
        let script = match down {
            true => {
                "#!/bin/sh\necho \"$*\" >> \"$(dirname \"$0\")/tried\"\necho 'you are not logged in' >&2\nexit 1\n"
            }
            false => concat!(
                "#!/bin/sh\n",
                "d=$(dirname \"$0\")\n",
                "if [ \"$1 $2 $3\" = \"api -X POST\" ]; then\n",
                "  { cat \"$d/posted\" 2>/dev/null; cat \"$7\"; } > \"$d/posted.new\"\n",
                "  mv \"$d/posted.new\" \"$d/posted\"\n",
                "fi\n",
            ),
        };
        crate::pr::Gh::at(isolated::write_program(dir.join("gh"), script))
    }

    /// Runs one turn of the container session `name` of `item` on a
    /// daemon with the marks in `marks` and `gh`: `claude` writes one
    /// reply with tokens in the transcript of the session, in its Claude
    /// folder. Gives how the session ended.
    async fn a_session_with_tokens(
        name: &str,
        item: &str,
        marks: &Path,
        gh: crate::pr::Gh,
    ) -> Ended {
        let server = Arc::new(Server::default().with_meter(marks, gh));
        a_session_with_tokens_on(server, name, item).await.1
    }

    /// [`a_session_with_tokens`] on a daemon whose world is `server`, with
    /// its marks and its `gh`. Gives the daemon and how the session ended.
    async fn a_session_with_tokens_on(
        server: Arc<Server>,
        name: &str,
        item: &str,
    ) -> (Here, Ended) {
        let world: Arc<dyn World> = server.clone();
        let here =
            Here::with_world(Fake::default().with_image(IMAGE), QUIET_LIMIT, Some(world)).await;
        let start = here.start(name, item);
        let project = start.folder.join("claude/projects/-data-clone");
        let transcript = project.join(format!("{}.jsonl", start.session));
        let (mut client, name) = here.started(start).await;
        let (mut relay, _) = Relay::connect(&session_dir(&here.dir, &name), 0, false).await;
        assert!(matches!(relay.next().await, Say::Input { .. }));
        std::fs::create_dir_all(&project).unwrap();
        // A reply counts from the start of the claim to before its end.
        std::thread::sleep(Duration::from_millis(5));
        let at = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        let reply = serde_json::json!({
            "type": "assistant",
            "timestamp": at,
            "message": {
                "id": "m1",
                "model": "claude-opus-5-5",
                "usage": {
                    "input_tokens": 1,
                    "output_tokens": 20,
                    "cache_creation_input_tokens": 300,
                    "cache_read_input_tokens": 4000,
                },
            },
        });
        std::fs::write(&transcript, format!("{reply}\n")).unwrap();
        std::thread::sleep(Duration::from_millis(5));
        for (seq, line) in (1..).zip(TURN) {
            relay.event(seq, line).await;
        }
        relay.exit(4, 0).await;
        match to_the_end(&mut client).await.1 {
            Some(Say::Ended(ended)) => (here, ended),
            other => panic!("{other:?}"),
        }
    }

    /// 01M588N85Z94PX1ZP0BDXTPX83: at the end of a container session,
    /// the daemon puts the tokens of its claim on the issue, as one
    /// comment, for a work claim and for a verify claim.
    #[tokio::test]
    async fn the_end_of_a_container_session_puts_the_tokens_of_its_claim_on_the_issue() {
        use crate::usage::Kind;
        let claims = [
            ("issue-12", Kind::Work, "work"),
            ("verify-issue-12", Kind::Verify, "verify"),
        ];
        for (item, of, kind) in claims {
            let (bin, marks) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
            let gh = usage_gh(bin.path(), false);
            let name = format!("riff-{item}-1a2b3c4d");
            let ended = a_session_with_tokens(&name, item, marks.path(), gh).await;
            assert!(!ended.failed);
            let posted = bin.path().join("posted");
            until(|| posted.exists()).await;
            // The fake keeps the body that `gh api --input` sends.
            let sent: Value =
                serde_json::from_str(&std::fs::read_to_string(&posted).unwrap()).unwrap();
            let comment = sent["body"].as_str().unwrap().to_owned();
            let report = crate::usage::Report::parse(&comment).expect(&comment);
            assert_eq!(report.item, item);
            assert_eq!(report.kind, of);
            // The first 8 characters of the session ID.
            let short = &name[..8];
            assert_eq!(report.session, short);
            assert_eq!(
                report.models["claude-opus-5-5"],
                crate::usage::Tokens {
                    input: 1,
                    output: 20,
                    cache_write: 300,
                    cache_read: 4000
                }
            );
            assert!(comment.starts_with(&format!("riff usage: {item}, {kind}, session {short}, ")));
            assert_eq!(comment.matches("riff:usage").count(), 1, "{comment}");
        }
    }

    /// 01M3Y1YP39VFX6GH33H7B8A8KR: a `gh` that fails does not fail the
    /// end of a container session. The sum stays in the marks.
    #[tokio::test]
    async fn a_gh_that_fails_keeps_the_tokens_of_a_container_session_in_the_marks() {
        let (bin, marks) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let gh = usage_gh(bin.path(), true);
        let ended =
            a_session_with_tokens("riff-issue-12-1a2b3c4d", "issue-12", marks.path(), gh).await;
        assert_eq!(
            ended,
            Ended {
                code: Some(0),
                failed: false
            }
        );
        let session = "riff-issue-12-1a2b3c4d-session";
        until(|| {
            crate::usage::load(marks.path(), session)
                .claims
                .iter()
                .any(|c| c.to_ms.is_some())
        })
        .await;
        let claims = crate::usage::load(marks.path(), session).claims;
        assert_eq!(claims.len(), 1);
        assert_eq!(claims[0].item, "issue-12");
        assert_eq!(claims[0].thread, "como-technologies/riff");
        assert_eq!(crate::usage::total(&claims[0].models).total(), 4321);
        // The daemon tried gh, and wrote no comment.
        until(|| bin.path().join("tried").exists()).await;
        assert!(!bin.path().join("posted").exists());
    }

    /// A fake `gh` in `dir` with the token of the person: it logs each
    /// call as `TOKEN ARGS` in the file `calls`. An issue has no comment,
    /// and each write does nothing.
    fn writes_gh(dir: &Path) -> crate::pr::Gh {
        let script = concat!(
            "#!/bin/sh\n",
            "echo \"${GH_TOKEN:-none} $*\" >> \"$(dirname \"$0\")/calls\"\n",
            "case \"$1 $2\" in\n",
            "  'issue view') echo '{\"comments\":[]}' ;;\n",
            "  'issue comment') cat > /dev/null ;;\n",
            "esac\n",
        );
        crate::pr::Gh::at(isolated::write_program(dir.join("gh"), script))
            .with_given_token("gho_person")
    }

    /// 01M6XZJFE2ZTR5RE3AWM30R704: the daemon writes the comment of the
    /// tokens of a container session and the comment `Merged in` with the
    /// token of the lead App that riff-server gives, and reads with the
    /// token of the person. With no lead App, it writes with the token of
    /// the person, and `riff daemon status` says why.
    #[tokio::test]
    async fn the_daemon_writes_its_comments_with_the_token_of_the_lead_app() {
        let why = "riff-como-technologies-lead is not installed on como-technologies/riff: \
                   riff github install como-technologies";
        let lead = || {
            let ends = sweep::date_text(gh_token::now_secs() + 3600);
            gh_token::Grant {
                token: Some(Zeroizing::new("ghs_lead".to_owned())),
                acts: gh_token::ActsAs::Bot {
                    bot: "riff-como-technologies-lead[bot]".into(),
                    role: riff_core::wire::GitHubRole::Lead,
                    rights: [("issues".to_owned(), "write".to_owned())].into(),
                    ends,
                    installation: Some(2020),
                },
                bot_id: Some(1202),
            }
        };
        for app in [true, false] {
            let (bin, marks) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
            let gh = writes_gh(bin.path());
            let merged = sweep::Fate::Merged {
                pull: 41,
                commit: "c41".into(),
                refs: true,
            };
            let server = Server {
                gh: Some(gh.clone()),
                ..Server::with_fates(&[(1, merged)])
            }
            .with_meter(marks.path(), gh)
            .with_daemon_token(move |_| match app {
                true => Ok(lead()),
                false => Ok(gh_token::Grant::none(why)),
            });
            let server = Arc::new(server);
            let name = "riff-issue-12-1a2b3c4d";
            let (here, ended) = a_session_with_tokens_on(server.clone(), name, "issue-12").await;
            assert!(!ended.failed);
            let calls = || std::fs::read_to_string(bin.path().join("calls")).unwrap_or_default();
            until(|| calls().contains(" api -X POST ")).await;

            // The pull request of the folder of issue-1 merged: the sweep
            // adds the comment `Merged in` to the issue.
            let folder = here.daemon.sessions_dir().join("issue-1-00000001");
            sweep::note_repo(&folder, "como-technologies/riff").unwrap();
            here.daemon.sweep(None).await;
            assert_eq!(server.comments().len(), 1);

            let calls = calls();
            let writer = if app { "ghs_lead" } else { "gho_person" };
            let repo = "como-technologies/riff";
            let comment = format!("{writer} api -X POST repos/{repo}/issues/12/comments --include");
            assert!(calls.contains(&comment), "{calls}");
            let merged_in = format!("{writer} issue comment 1 --body-file -\n");
            assert!(calls.contains(&merged_in), "{calls}");
            // Each read has the token of the person.
            let reads = [
                format!("gho_person api --paginate repos/{repo}/issues/12/comments"),
                "gho_person issue view 1 --json comments\n".to_owned(),
            ];
            for read in reads {
                assert!(calls.contains(&read), "{read}: {calls}");
            }
            // The token of the App goes only to the two writes.
            let as_app = calls.lines().filter(|l| l.starts_with("ghs_lead ")).count();
            assert_eq!(as_app, if app { 2 } else { 0 }, "{calls}");
            // One ask for the two writes.
            assert_eq!(server.daemon_asks(), 1);

            let status = here.daemon.status().await;
            assert_eq!(status.writes.len(), 1, "{:?}", status.writes);
            assert_eq!(status.writes[0].repo, repo);
            let text = text::daemon_status(&status, now_ms());
            let line = match app {
                true => format!(
                    "GitHub: the daemon writes on {repo} as riff-como-technologies-lead[bot].\n"
                ),
                false => format!(
                    "GitHub: the daemon writes on {repo} with the token of the person: {why}.\n"
                ),
            };
            assert!(text.contains(&line), "{text}");
        }
    }

    /// The record of the session `name` on disk.
    fn record_of(dir: &Path, name: &str) -> Record {
        serde_json::from_str(&std::fs::read_to_string(record_path(dir, name)).unwrap()).unwrap()
    }

    /// A daemon on the fake runtime with the riff-server of the test.
    async fn with_server() -> (Here, Arc<Server>) {
        let server = Arc::new(Server::default());
        let world: Arc<dyn World> = server.clone();
        let here =
            Here::with_world(Fake::default().with_image(IMAGE), QUIET_LIMIT, Some(world)).await;
        (here, server)
    }

    /// The wake of the message `seq` of the lead in the thread of the
    /// repository.
    fn a_wake(seq: u64) -> Wake {
        Wake {
            thread: "como-technologies/riff".parse().unwrap(),
            seq,
            from: "riff://mike@thelio/como-technologies/riff?session=lead"
                .parse()
                .unwrap(),
            kind: riff_core::wire::Kind::Message,
        }
    }

    /// 01M59235BBXEKPZBRH23C39574: one `riff relay watch --follow` gets
    /// two wakes in a row, and each wake once, with no restart.
    #[tokio::test]
    async fn a_follow_of_the_lead_gets_two_wakes_in_a_row_with_no_restart() {
        let (here, server) = with_server().await;
        let mut start = here.start("riff-lead-o-r", "lead");
        start.terminal = true;
        let (_client, name) = here.started(start).await;
        let socket = session_dir(&here.dir, &name);
        let conn = connect_in(&socket, SOCKET).await.unwrap();
        let (read, mut write) = conn.into_split();
        let ask = serde_json::to_string(&SessionAsk::Follow { protocol: PROTOCOL }).unwrap();
        write
            .write_all(format!("{ask}\n").as_bytes())
            .await
            .unwrap();
        let mut lines = BufReader::new(read).lines();
        until(|| server.watches() == 1).await;
        server.wake_all(&a_wake(417));
        server.wake_all(&a_wake(417));
        server.wake_all(&a_wake(418));
        for seq in [417, 418] {
            let line = lines.next_line().await.unwrap().unwrap();
            assert_eq!(
                serde_json::from_str::<Say>(&line).unwrap(),
                Say::Line {
                    text: text::wake_line(&a_wake(seq))
                }
            );
        }
    }
    #[tokio::test]
    async fn a_wake_during_the_turn_reaches_the_worker_and_a_wake_after_the_result_gets_a_refusal()
    {
        let (here, server) = with_server().await;
        let (_client, name, mut relay) = a_worker(&here).await;
        until(|| server.watches() == 1).await;

        // During the turn: the wake is one input on the stdin of claude.
        server.wake_all(&a_wake(7));
        let line = user_line(&text::wake_line(&a_wake(7)));
        assert_eq!(relay.next().await, Say::Input { line: line.clone() });
        assert_eq!(
            record_of(&here.dir, &name).inputs,
            [user_line("Do it."), line.clone()]
        );

        // A new watch of riff-server gives the same wake again: claude
        // gets it once.
        server.wake_all(&a_wake(7));
        server.wake_all(&a_wake(8));
        let eight = user_line(&text::wake_line(&a_wake(8)));
        assert_eq!(
            relay.next().await,
            Say::Input {
                line: eight.clone()
            }
        );

        // A relay that connects again gets no wake twice.
        drop(relay);
        let (mut relay, _) = Relay::connect(&session_dir(&here.dir, &name), 3, false).await;
        relay.event(2, TURN[2]).await;

        // After the result, the input is closed: the sender gets the
        // refusal, and claude gets no input.
        assert_eq!(phase_of(&here.dir, &name).await, Phase::Ends);
        server.wake_all(&a_wake(9));
        until(|| server.said().iter().any(|s| s.starts_with("refuse"))).await;
        assert_eq!(server.said(), ["refuse riff-issue-12-1a2b3c4d-session 9"]);
        assert_eq!(
            record_of(&here.dir, &name).inputs,
            [user_line("Do it."), line, eight]
        );
    }

    #[tokio::test]
    async fn a_closed_session_refuses_each_sender_once() {
        let (here, server) = with_server().await;
        let (_client, name, mut relay) = a_worker(&here).await;
        until(|| server.watches() == 1).await;
        relay.event(2, TURN[2]).await;
        assert_eq!(phase_of(&here.dir, &name).await, Phase::Ends);

        // Another closed session refuses each refusal: each one is a
        // new wake from it. The session refuses it once, so the two
        // do not refuse each other with no end.
        for seq in 9..12 {
            server.wake_all(&a_wake(seq));
        }
        // A wake from another sender gets its own refusal.
        let other = Wake {
            from: me("riff-issue-13-5e6f7a8b"),
            ..a_wake(12)
        };
        server.wake_all(&other);
        until(|| server.said().len() == 2).await;
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(
            server.said(),
            [
                "refuse riff-issue-12-1a2b3c4d-session 9",
                "refuse riff-issue-12-1a2b3c4d-session 12",
            ]
        );
    }

    #[tokio::test]
    async fn a_wake_during_a_takeover_reaches_the_worker_after_the_go_on() {
        let (here, server) = with_server().await;
        let (_client, name, mut relay) = a_worker(&here).await;
        until(|| server.watches() == 1).await;
        let (mut taker, _) = take_over(&here.dir, &name).await;
        assert_eq!(relay.next().await, Say::Hold { interrupt: true });
        relay.event(2, STOPPED).await;
        relay.send(&Up::Held).await;
        assert!(matches!(next_of(&mut taker).await, Some(Say::Held { .. })));

        // The terminal of the person holds claude: the wake waits.
        server.wake_all(&a_wake(7));
        until(|| owned_waiting(&here, &name) == 1).await;
        taker.go_on().await.unwrap();
        assert_eq!(relay.next().await, Say::GoOn);
        let go_on = user_line(text::TAKEOVER_GO_ON);
        let wake = user_line(&text::wake_line(&a_wake(7)));
        assert_eq!(
            relay.next().await,
            Say::Input {
                line: go_on.clone()
            }
        );
        assert_eq!(relay.next().await, Say::Input { line: wake.clone() });
        assert_eq!(
            record_of(&here.dir, &name).inputs,
            [user_line("Do it."), go_on, wake]
        );
        assert!(server.said().is_empty(), "{:?}", server.said());
    }

    /// The number of wakes of the session `name` that wait for the go on.
    fn owned_waiting(here: &Here, name: &str) -> usize {
        here.daemon
            .lock()
            .get(name)
            .map_or(0, |o| o.lock().waiting.len())
    }

    #[tokio::test]
    async fn the_daemon_watches_no_wake_of_the_lead() {
        let (here, server) = with_server().await;
        let mut start = here.start("riff-lead-o-r", "lead");
        start.terminal = true;
        let (mut client, _) = here.started(start).await;
        assert_eq!(client.next().await.unwrap(), Some(Say::Done));
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert_eq!(server.watches(), 0);
    }

    #[tokio::test]
    async fn a_takeover_waits_for_the_end_of_the_turn_with_at_end_or_after_the_result() {
        let waits = |name: &str| Say::Line {
            text: text::takeover_waits(name),
        };
        let at_end = Say::Hold { interrupt: false };

        // riff takeover --at-end.
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let (_client, name, mut relay) = a_worker(&here).await;
        let (_taker, first) = take_over_with(&here.dir, &name, true).await;
        assert_eq!(first, waits(&name));
        assert_eq!(relay.next().await, at_end);
        assert!(!record_of(&here.dir, &name).interrupt);

        // After the result, the input of claude is closed: claude ends,
        // or waits for its background tasks.
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let (_client, name, mut relay) = a_worker(&here).await;
        relay.event(2, TURN[2]).await;
        assert_eq!(phase_of(&here.dir, &name).await, Phase::Ends);
        let (_taker, first) = take_over(&here.dir, &name).await;
        assert_eq!(first, waits(&name));
        assert_eq!(relay.next().await, at_end);
    }

    #[tokio::test]
    async fn the_quiet_limit_does_not_stop_a_session_in_a_takeover() {
        let quiet = Duration::from_millis(200);
        let here = Here::with_quiet(Fake::default().with_image(IMAGE), quiet).await;
        let (_client, name, mut relay) = a_worker(&here).await;
        let (mut taker, _) = take_over(&here.dir, &name).await;
        assert_eq!(relay.next().await, Say::Hold { interrupt: true });
        // The result closes the input, and the quiet limit would count.
        relay.event(2, TURN[2]).await;
        relay.send(&Up::Held).await;
        assert!(matches!(next_of(&mut taker).await, Some(Say::Held { .. })));
        tokio::time::sleep(quiet * 4).await;
        assert!(
            !here.fake.calls().iter().any(|c| c.starts_with("stop")),
            "{:?}",
            here.fake.calls()
        );
        assert_eq!(phase_of(&here.dir, &name).await, Phase::Taken);
    }

    #[tokio::test]
    async fn the_daemon_refuses_a_takeover_with_no_relay_or_with_a_relay_of_protocol_3() {
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let start = here.start("riff-issue-12-1a2b3c4d", "issue-12");
        let (_client, name) = here.started(start).await;
        let refused = Say::Failed {
            error: text::takeover_no_relay(&name),
        };
        // No relay yet.
        assert_eq!(take_over(&here.dir, &name).await.1, refused);
        // A relay of protocol 3, before the takeover.
        let socket = session_dir(&here.dir, &name);
        let old = SessionAsk::Relay {
            protocol: 3,
            inputs: 0,
            closed: false,
            held: false,
        };
        let (_relay, _) = Relay::connect_as(&socket, old).await;
        assert_eq!(take_over(&here.dir, &name).await.1, refused);
        // A session that the daemon does not own.
        assert_eq!(
            take_over(&here.dir, "riff-other").await.1,
            Say::Failed {
                error: text::daemon_no_session("riff-other")
            }
        );
    }

    #[tokio::test]
    async fn a_person_who_leaves_before_the_end_of_the_turn_gets_no_terminal_and_the_session_goes_on()
     {
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let (_client, name, mut relay) = a_worker(&here).await;
        let (taker, _) = take_over(&here.dir, &name).await;
        assert_eq!(relay.next().await, Say::Hold { interrupt: true });
        // Ctrl-C before the end of the turn: the connection ends.
        drop(taker);
        until(|| {
            std::fs::read_to_string(record_path(&here.dir, &name))
                .ok()
                .and_then(|t| serde_json::from_str::<Record>(&t).ok())
                .is_some_and(|r| !r.takeover)
        })
        .await;
        // claude ends its turn for the hold: the daemon goes on at once.
        relay.event(2, TURN[2]).await;
        relay.send(&Up::Held).await;
        assert_eq!(relay.next().await, Say::GoOn);
        assert_eq!(
            relay.next().await,
            Say::Input {
                line: user_line(text::TAKEOVER_GO_ON)
            }
        );
        assert_eq!(phase_of(&here.dir, &name).await, Phase::Works);
    }

    #[tokio::test]
    async fn a_new_daemon_keeps_a_takeover_and_a_new_riff_takeover_gets_the_terminal_at_once() {
        let mut here = Here::new(Fake::default().with_image(IMAGE)).await;
        let (_client, name, mut relay) = a_worker(&here).await;
        // The first taker stays: its process went with the old daemon.
        let (mut first, _) = take_over(&here.dir, &name).await;
        assert_eq!(relay.next().await, Say::Hold { interrupt: true });
        relay.send(&Up::Held).await;
        assert!(matches!(next_of(&mut first).await, Some(Say::Held { .. })));

        here.restart().await;
        here.daemon.recover().await;
        let socket = session_dir(&here.dir, &name);
        let held = SessionAsk::Relay {
            protocol: PROTOCOL,
            inputs: 1,
            closed: true,
            held: true,
        };
        let (mut relay, had) = Relay::connect_as(&socket, held).await;
        assert_eq!(had, 1);
        let (mut taker, first_line) = take_over(&here.dir, &name).await;
        assert_eq!(
            first_line,
            Say::Held {
                session: "riff-issue-12-1a2b3c4d-session".into(),
                model: Some("sonnet".into())
            }
        );
        taker.go_on().await.unwrap();
        assert_eq!(next_of(&mut taker).await, Some(Say::Done));
        assert_eq!(relay.next().await, Say::GoOn);
        assert!(matches!(relay.next().await, Say::Input { .. }));
        drop(first);
    }

    /// 01M6XVBRQMBMK68K8GCDRZ5GJ5: the `claude` of the terminal turns on
    /// the mouse reports, and riff writes the reset after it.
    #[tokio::test]
    async fn riff_takeover_runs_the_terminal_of_the_person_and_gives_the_session_back() {
        let mouse_on = b"\x1b[?1049h\x1b[?1000h\x1b[?1002h\x1b[?1003h\x1b[?1006h";
        let fake = Fake::default()
            .with_image(IMAGE)
            .with_terminal_bytes(mouse_on);
        let here = Here::new(fake).await;
        let (_client, name, mut relay) = a_worker(&here).await;
        let (dir, fake, at) = (here.dir.clone(), here.fake.clone(), name.clone());
        let taken = tokio::spawn(async move {
            crate::takeover::takeover(&dir, &fake, &at, false, &mut fake.terminal()).await
        });
        assert_eq!(relay.next().await, Say::Hold { interrupt: true });
        relay.event(2, TURN[2]).await;
        relay.send(&Up::Held).await;
        assert_eq!(relay.next().await, Say::GoOn);
        assert!(matches!(relay.next().await, Say::Input { .. }));
        assert_eq!(taken.await.unwrap().unwrap(), 0);
        // 01M6VD1NSHTJQGR31VZ4689S8J: the terminal has the model of the
        // session.
        let exec = format!(
            "exec {name} /opt/riff/riff relay --terminal -- claude --resume \
             riff-issue-12-1a2b3c4d-session --model sonnet --permission-mode auto"
        );
        assert!(here.fake.calls().contains(&exec), "{:?}", here.fake.calls());
        // The output of the terminal of the takeover ends with the reset,
        // and the line of riff comes after it.
        let screen = String::from_utf8(here.fake.screen()).unwrap();
        let terminal = String::from_utf8(mouse_on.to_vec()).unwrap();
        assert_eq!(
            screen,
            format!(
                "{}\n{}\n{terminal}{}{}\n",
                text::takeover_interrupts(&name),
                text::takeover_held(&name),
                crate::runtime::TERMINAL_RESET,
                text::takeover_back(&name)
            )
        );
    }

    /// 01M6VD1NSHTJQGR31VZ4689S8J: the record on disk keeps the model of
    /// the session. The held of an older daemon, and the record of a
    /// session that an older daemon started, have no model. Then the
    /// terminal of a takeover has no `--model`.
    #[tokio::test]
    async fn the_record_keeps_the_model_and_an_older_daemon_gives_none() {
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let (_client, name, _relay) = a_worker(&here).await;
        let mut record = serde_json::to_value(record_of(&here.dir, &name)).unwrap();
        assert_eq!(record["model"], "sonnet");

        let held: Say = serde_json::from_str(r#"{"say":"held","session":"s1"}"#).unwrap();
        assert_eq!(
            held,
            Say::Held {
                session: "s1".into(),
                model: None
            }
        );
        record.as_object_mut().unwrap().remove("model");
        let record: Record = serde_json::from_value(record).unwrap();
        assert_eq!(record.model, None);
        let command = crate::takeover::command("s1", record.model.as_deref());
        assert!(!command.iter().any(|a| a == "--model"), "{command:?}");
    }

    #[tokio::test]
    async fn a_session_that_ends_while_a_takeover_waits_leaves_no_record() {
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let (mut client, name, mut relay) = a_worker(&here).await;
        let (mut taker, _) = take_over(&here.dir, &name).await;
        assert_eq!(relay.next().await, Say::Hold { interrupt: true });
        // claude ended its turn before the hold: an exit, and no held.
        relay.event(2, TURN[2]).await;
        relay.exit(3, 0).await;
        assert!(matches!(next_of(&mut taker).await, Some(Say::Ended(_))));
        let (_, end) = to_the_end(&mut client).await;
        assert!(matches!(end, Some(Say::Ended(_))));
        // The end of riff takeover writes no record of the session.
        drop(taker);
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert!(!record_path(&here.dir, &name).exists());
        assert!(status(&here.dir).await.unwrap().sessions.is_empty());
    }

    /// The path of the unit file of [`Units`].
    const UNIT_FILE: &str = "/home/mike/.config/systemd/user/riff.service";

    /// A service manager with its unit in memory. It logs each change.
    #[derive(Default)]
    struct Units {
        unit: Mutex<Option<Unit>>,
        calls: Mutex<Vec<&'static str>>,
    }

    impl Units {
        /// A unit that runs `exe`, with a `PATH`.
        fn of(exe: &Path) -> Units {
            let unit = Unit {
                exe: exe.to_owned(),
                env: vec![("PATH".into(), "/home/mike/.cargo/bin:/usr/bin".into())],
                desktop: false,
            };
            Units {
                unit: Mutex::new(Some(unit)),
                calls: Mutex::default(),
            }
        }

        fn calls(&self) -> Vec<&'static str> {
            self.calls.lock().unwrap().clone()
        }

        fn exe(&self) -> Option<PathBuf> {
            self.unit.lock().unwrap().as_ref().map(|u| u.exe.clone())
        }
    }

    impl ServiceManager for Units {
        fn install(&self, _: &Unit) -> Result<PathBuf> {
            bail!("this test installs nothing")
        }

        fn uninstall(&self) -> Result<Option<PathBuf>> {
            bail!("this test removes nothing")
        }

        fn state(&self) -> Result<String> {
            Ok("active".into())
        }

        fn installed(&self) -> Result<Option<Unit>> {
            Ok(self.unit.lock().unwrap().clone())
        }

        fn rewrite(&self, unit: &Unit) -> Result<PathBuf> {
            self.calls.lock().unwrap().push("rewrite");
            *self.unit.lock().unwrap() = Some(unit.clone());
            Ok(UNIT_FILE.into())
        }

        fn try_restart(&self) -> Result<()> {
            self.calls.lock().unwrap().push("try-restart");
            Ok(())
        }

        fn main_pid(&self) -> Result<Option<u32>> {
            Ok(Some(std::process::id()))
        }
    }

    /// The riff of a verify after the release, which a unit can still
    /// run, and the new riff on `PATH`.
    fn check_and_new(here: &Here) -> (PathBuf, PathBuf) {
        let check = PathBuf::from("/home/mike/.cache/riff/check/target/static/release/riff");
        (check, here.root.path().join("bin/riff"))
    }

    /// The unit runs an old riff, and the daemon owns no session: `riff
    /// update` writes the unit with the riff on `PATH`, keeps its
    /// variables, and starts the daemon again at once
    /// (01M517BTDRKDXD3X84P6AEAF7P, 01M517BTJ9EV4ZGPYRB6HXJJC9).
    #[tokio::test]
    async fn after_an_update_an_idle_daemon_runs_the_new_riff_at_once() {
        let here = Here::new(Fake::default()).await;
        let (check, riff) = check_and_new(&here);
        let units = Units::of(&check);
        let lines = after_update(&units, &riff, &here.dir).await.unwrap();
        assert_eq!(
            lines,
            [
                text::daemon_unit_moved(Path::new(UNIT_FILE), &check, &riff),
                text::DAEMON_STARTS_AGAIN.to_owned()
            ]
        );
        assert_eq!(units.calls(), ["rewrite", "try-restart"]);
        let unit = units.installed().unwrap().unwrap();
        assert_eq!(unit.exe, riff);
        assert_eq!(
            unit.env,
            Units::of(&check).installed().unwrap().unwrap().env
        );
    }

    /// A lead does not keep the daemon on the old riff: `riff update`
    /// starts the daemon again at once, and the new daemon takes the lead
    /// up with its container and its socket (#1324).
    #[tokio::test]
    async fn after_an_update_a_daemon_with_only_the_lead_starts_again_and_the_lead_stays() {
        let server = Arc::new(Server::default());
        let world: Arc<dyn World> = server.clone();
        let mut here = Here::with_world(
            Fake::default().with_image(IMAGE),
            QUIET_LIMIT,
            Some(world.clone()),
        )
        .await;
        let mut start = here.start("riff-lead-o-r", "lead");
        start.terminal = true;
        let (_client, name) = here.started(start).await;
        assert!(status(&here.dir).await.unwrap().sessions[0].lead);
        assert_eq!(status(&here.dir).await.unwrap().busy(), 0);

        let (check, riff) = check_and_new(&here);
        let units = Units::of(&check);
        let lines = after_update(&units, &riff, &here.dir).await.unwrap();
        assert_eq!(
            lines,
            [
                text::daemon_unit_moved(Path::new(UNIT_FILE), &check, &riff),
                text::DAEMON_STARTS_AGAIN.to_owned()
            ]
        );
        assert_eq!(units.calls(), ["rewrite", "try-restart"]);

        // The restart stops no container: the new daemon takes the lead
        // up, and the lead answers on its socket.
        here.restart().await;
        here.daemon.recover().await;
        let status = status(&here.dir).await.unwrap();
        assert_eq!(status.sessions.len(), 1);
        assert_eq!(status.sessions[0].name, name);
        assert!(here.fake.running(&name).await.unwrap());
        assert!(lead_in(&session_dir(&here.dir, &name)).await);
    }

    /// Starts the leads `names` on `here`, each with a terminal.
    async fn leads_on(here: &Here, names: &[&str]) -> Vec<Client> {
        let mut clients = Vec::new();
        for name in names {
            let mut start = here.start(name, "lead");
            start.terminal = true;
            clients.push(here.started(start).await.0);
        }
        clients
    }

    /// The notes of the world that tell a lead of the new start of the
    /// daemon, by the name of the lead.
    fn restart_notes(server: &Server) -> Vec<String> {
        server
            .said()
            .into_iter()
            .filter(|s| s.contains(text::LEAD_DAEMON_STARTS_AGAIN))
            .map(|s| s.split(':').next().unwrap().to_owned())
            .collect()
    }

    /// 01M5SNV7H3739PXW73H14XM4B8: `riff update` tells each lead on the
    /// host first, one note for each, and then starts the daemon again
    /// on the new riff.
    #[tokio::test]
    async fn before_riff_update_starts_the_daemon_again_each_lead_on_the_host_gets_one_note() {
        let server = Arc::new(Server::default());
        let world: Arc<dyn World> = server.clone();
        let here =
            Here::with_world(Fake::default().with_image(IMAGE), QUIET_LIMIT, Some(world)).await;
        let _leads = leads_on(&here, &["riff-lead-o-r", "riff-lead-o-s"]).await;
        assert!(restart_notes(&server).is_empty());

        let (check, riff) = check_and_new(&here);
        // The unit of this test moves the notes behind the restart: a note
        // that comes after the restart shows as a shorter list.
        struct Behind(Units, Arc<Server>, Mutex<Vec<String>>);
        impl ServiceManager for Behind {
            fn install(&self, unit: &Unit) -> Result<PathBuf> {
                self.0.install(unit)
            }
            fn uninstall(&self) -> Result<Option<PathBuf>> {
                self.0.uninstall()
            }
            fn state(&self) -> Result<String> {
                self.0.state()
            }
            fn installed(&self) -> Result<Option<Unit>> {
                self.0.installed()
            }
            fn rewrite(&self, unit: &Unit) -> Result<PathBuf> {
                self.0.rewrite(unit)
            }
            fn try_restart(&self) -> Result<()> {
                *self.2.lock().unwrap() = restart_notes(&self.1);
                self.0.try_restart()
            }
            fn main_pid(&self) -> Result<Option<u32>> {
                self.0.main_pid()
            }
        }
        let units = Behind(Units::of(&check), server.clone(), Mutex::default());
        let lines = after_update(&units, &riff, &here.dir).await.unwrap();
        assert_eq!(lines.last().unwrap(), text::DAEMON_STARTS_AGAIN);
        assert_eq!(units.0.calls(), ["rewrite", "try-restart"]);
        // At the restart, both leads had their note already.
        let mut at_restart = units.2.lock().unwrap().clone();
        at_restart.sort();
        assert_eq!(at_restart, ["note riff-lead-o-r", "note riff-lead-o-s"]);
        assert_eq!(restart_notes(&server).len(), 2, "one note for each lead");
    }

    /// 01M5SNV7H3739PXW73H14XM4B8: the daemon that looks at the end of a
    /// session tells each lead before it asks for its new start.
    #[tokio::test]
    async fn before_the_daemon_asks_for_its_new_start_each_lead_gets_one_note() {
        let server = Arc::new(Server::default());
        let world: Arc<dyn World> = server.clone();
        let here =
            Here::with_world(Fake::default().with_image(IMAGE), QUIET_LIMIT, Some(world)).await;
        let _leads = leads_on(&here, &["riff-lead-o-r", "riff-lead-o-s"]).await;
        let seen = Arc::new(Mutex::new(Vec::new()));
        let restart = {
            let (server, seen) = (server.clone(), seen.clone());
            move || {
                *seen.lock().unwrap() = restart_notes(&server);
                Ok(())
            }
        };
        tokio::time::timeout(
            Duration::from_secs(5),
            here.daemon.restart_when_old(|| true, restart),
        )
        .await
        .expect("a daemon with only the leads asks at once");
        let mut at_restart = seen.lock().unwrap().clone();
        at_restart.sort();
        assert_eq!(at_restart, ["note riff-lead-o-r", "note riff-lead-o-s"]);
        assert_eq!(restart_notes(&server).len(), 2);
    }

    /// 01M5SNV7H3739PXW73H14XM4B8: `riff daemon restart` tells each lead
    /// at once, before the wait of the reply and the new start.
    #[tokio::test]
    async fn a_daemon_restart_tells_each_lead_before_the_new_start() {
        let server = Arc::new(Server::default());
        let world: Arc<dyn World> = server.clone();
        let asked = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let again = {
            let counted = asked.clone();
            remote::Again {
                old: Box::new(|| true),
                restart: Box::new(move || {
                    counted.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    Ok(())
                }),
            }
        };
        let root = tempfile::tempdir().unwrap();
        let dir = dir_in(root.path());
        std::fs::create_dir_all(&dir).unwrap();
        let listener = listen(&dir).await.unwrap();
        riff_client::secrets::mock_store();
        let fake = Fake::default().with_image(IMAGE);
        let daemon = Arc::new(
            Daemon::new(fake, dir.clone())
                .unwrap()
                .with_relay(static_riff(&dir))
                .with_world(world)
                .with_again(again),
        );
        let serving = tokio::spawn(daemon.clone().serve(listener, std::future::pending()));
        let mut start = start_in(root.path(), "riff-lead-o-r", "lead");
        start.terminal = true;
        let mut client = Client::connect(&dir).await.unwrap();
        client.ask(Ask::Start(Box::new(start))).await.unwrap();
        assert!(matches!(
            client.next().await.unwrap(),
            Some(Say::Started { .. })
        ));
        let mut lines = Vec::new();
        ask_done(&dir, Ask::Restart, |line| lines.push(line.to_owned()))
            .await
            .unwrap();
        until(|| restart_notes(&server).len() == 1).await;
        assert_eq!(restart_notes(&server), ["note riff-lead-o-r"]);
        assert_eq!(
            asked.load(std::sync::atomic::Ordering::SeqCst),
            0,
            "after the wait"
        );
        serving.abort();
    }

    /// While the daemon runs a session, `riff update` writes the unit and
    /// starts nothing. The daemon looks, and asks for its new start only
    /// at the end of its last session (01M517BTJ9EV4ZGPYRB6HXJJC9,
    /// 01M517BTP6BAGTRBYWPX9GPVE0).
    #[tokio::test]
    async fn after_an_update_a_busy_daemon_starts_again_after_its_last_session() {
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let (check, riff) = check_and_new(&here);
        let units = Arc::new(Units::of(&check));
        let (mut client, _, mut relay) = a_worker(&here).await;

        let lines = after_update(&*units, &riff, &here.dir).await.unwrap();
        assert_eq!(
            lines,
            [
                text::daemon_unit_moved(Path::new(UNIT_FILE), &check, &riff),
                text::daemon_starts_again_later(1)
            ]
        );
        assert_eq!(units.calls(), ["rewrite"]);

        // The daemon runs the riff of the test, not the riff of the unit.
        let watch = {
            let (daemon, units) = (here.daemon.clone(), units.clone());
            tokio::spawn(async move {
                let own = own_binary().unwrap();
                let old = || stale(units.installed().unwrap().as_ref(), &own, false);
                let restart = || units.try_restart();
                daemon.restart_when_old(old, restart).await;
            })
        };
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(units.calls(), ["rewrite"], "a new start with a session");
        assert!(!watch.is_finished());

        relay.exit(2, 0).await;
        let (_, end) = to_the_end(&mut client).await;
        assert!(matches!(end, Some(Say::Ended(_))));
        tokio::time::timeout(Duration::from_secs(5), watch)
            .await
            .expect("the end of the session looks")
            .unwrap();
        assert_eq!(units.calls(), ["rewrite", "try-restart"]);
    }

    /// 01M5QVBTXE8YRY44A1C1VP71QS: a real-session test that runs counts
    /// as one in [`Status::busy`], so `riff update` waits for it. A status
    /// of an old daemon has no test.
    #[test]
    fn a_real_session_test_that_runs_counts_as_one_busy() {
        let mut json = serde_json::json!({
            "pid": 7, "build": "4.1.0", "since_ms": 0, "dir": "/d", "sessions": [],
        });
        let old: Status = serde_json::from_value(json.clone()).unwrap();
        assert_eq!((old.test.clone(), old.busy()), (None, 0));

        json["test"] = serde_json::json!({"tag": "v4.1.1", "commit": "90e36bfd", "secs": 60});
        let testing: Status = serde_json::from_value(json).unwrap();
        assert_eq!(testing.test.as_ref().map(|t| t.secs), Some(60));
        assert_eq!(testing.busy(), 1);
        assert_eq!(
            remote::Restart::of(true, testing.busy()),
            remote::Restart::Later(1)
        );

        let more = Status { jobs: 2, ..testing };
        assert_eq!(more.busy(), 3);
    }

    /// With the limit 0, a start of a wave waits for room always. `riff
    /// update` and the look of the daemon start the daemon again on the
    /// new riff all the same (01M517BTJ9EV4ZGPYRB6HXJJC9,
    /// 01M517BTP6BAGTRBYWPX9GPVE0, 01M5MS1Q78AFEY3ZVXNAQXM1FJ).
    #[tokio::test]
    async fn after_an_update_a_wave_that_waits_for_room_does_not_keep_the_old_riff() {
        let here = Here::new(Fake::default()).await;
        a_wave_that_waits(&here.daemon, &here.dir).await;
        assert_eq!(here.daemon.status().await.busy(), 0);

        let (check, riff) = check_and_new(&here);
        let units = Arc::new(Units::of(&check));
        let lines = after_update(&*units, &riff, &here.dir).await.unwrap();
        assert_eq!(
            lines,
            [
                text::daemon_unit_moved(Path::new(UNIT_FILE), &check, &riff),
                text::DAEMON_STARTS_AGAIN.to_owned()
            ]
        );
        assert_eq!(units.calls(), ["rewrite", "try-restart"]);

        let asked = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let restart = {
            let asked = asked.clone();
            move || {
                asked.store(true, std::sync::atomic::Ordering::SeqCst);
                Ok(())
            }
        };
        tokio::time::timeout(
            Duration::from_secs(5),
            here.daemon.restart_when_old(|| true, restart),
        )
        .await
        .expect("a start that waits does not keep the daemon");
        assert!(asked.load(std::sync::atomic::Ordering::SeqCst));
        assert_eq!(here.daemon.room().waiting(), [text::wave_slot("o/r")]);
    }

    /// The unit runs the riff on `PATH`, and the daemon runs that riff:
    /// `riff update` changes nothing, and the daemon asks nothing. With
    /// no unit, riff changes nothing. With no daemon, riff only writes
    /// the unit.
    #[tokio::test]
    async fn after_an_update_a_daemon_on_the_new_riff_stays() {
        let here = Here::new(Fake::default()).await;
        let own = own_binary().unwrap();
        let units = Arc::new(Units::of(&own));
        assert!(
            after_update(&*units, &own, &here.dir)
                .await
                .unwrap()
                .is_empty()
        );
        assert!(units.calls().is_empty());
        let watch = {
            let (daemon, units) = (here.daemon.clone(), units.clone());
            tokio::spawn(async move {
                let own = own_binary().unwrap();
                let old = || stale(units.installed().unwrap().as_ref(), &own, false);
                let restart = || units.try_restart();
                daemon.restart_when_old(old, restart).await;
            })
        };
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert!(!watch.is_finished());
        watch.abort();
        assert!(units.calls().is_empty());

        let none = Units::default();
        assert!(
            after_update(&none, &own, &here.dir)
                .await
                .unwrap()
                .is_empty()
        );
        assert!(none.calls().is_empty());

        let (check, riff) = check_and_new(&here);
        let units = Units::of(&check);
        let away = here.root.path().join("no-daemon");
        let lines = after_update(&units, &riff, &away).await.unwrap();
        assert_eq!(
            lines,
            [text::daemon_unit_moved(Path::new(UNIT_FILE), &check, &riff)]
        );
        assert_eq!(units.calls(), ["rewrite"]);
        assert_eq!(units.exe(), Some(riff));
    }

    /// Two fake hosts, `a` and `b`, whose daemons serve the repository
    /// on one riff-server, and the lead on `a`.
    struct Hosts {
        api: riff_client::api::Api,
        lead: SessionUri,
        a: Here,
        b: Here,
    }

    const REPO: &str = "como-technologies/riff";

    async fn hosts() -> Hosts {
        // The person comes from the keyring: a test that runs alone has it too.
        riff_client::secrets::mock_store();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, riff_server::router()).await.unwrap();
        });
        let server = format!("http://{addr}");
        let api = riff_client::api::Api::new(&server);
        let place = crate::identity::place_from_text(&format!("a/{REPO}")).unwrap();
        let user = crate::identity::person(&place, &server).unwrap();
        let lead = SessionUri::new(
            riff_core::name::Who::new(user.who().user(), Some("l1")).unwrap(),
            place,
        );
        api.register(&lead).await.unwrap();
        api.lead(&user, "l1").await.unwrap();
        let mut both = Vec::new();
        for host in ["a", "b"] {
            let here = Here::new(Fake::default().with_image(IMAGE)).await;
            let wave = crate::wave::Wave {
                repo: REPO.into(),
                main: here.root.path().to_owned(),
                server: server.clone(),
                host: host.into(),
            };
            let served = remote::Served {
                wave,
                session: format!("daemon-{host}"),
            };
            tokio::spawn(remote::serve(
                here.dir.clone(),
                served,
                here.daemon.news.clone(),
                here.daemon.sends.clone(),
                here.daemon.starts.clone(),
                facts::every(),
            ));
            both.push(here);
        }
        let b = both.pop().unwrap();
        let a = both.pop().unwrap();
        let hosts = Hosts { api, lead, a, b };
        for host in ["a", "b"] {
            until_async(|| async {
                let who = hosts.api.who(&hosts.lead, false).await.unwrap();
                remote::find(&who, hosts.lead.who().user(), REPO, host).is_some()
            })
            .await;
        }
        hosts
    }

    /// 01M5SNV75DRFHR26BT2M8243VV, 01M5SNV78EBAYY4SZ891DM2MQG: in a
    /// container, the lead holds a release and ends its hold through the
    /// socket of its session, and each session reads the holds and posts
    /// the note of a step. A work session cannot hold. The note and the
    /// hold wake the lead of the other repository.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_lead_holds_a_release_through_its_socket_and_a_work_session_cannot() {
        use crate::hold::Held;
        use crate::reach::Reach;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, riff_server::router()).await.unwrap();
        });
        let server = format!("http://{addr}");
        let api = riff_client::api::Api::new(&server);
        let here = Here::new(Fake::default().with_image(IMAGE)).await;

        let mut sockets = Vec::new();
        let mut others = Vec::new();
        for (name, item, repo, user, terminal) in [
            ("riff-lead-o-r", "lead", format!("a/{REPO}"), "mike", true),
            (
                "riff-issue-1-aaaaaaaa",
                "issue-1",
                format!("a/{REPO}"),
                "mike",
                false,
            ),
            (
                "riff-lead-n-s",
                "lead",
                "b/n8behavior/sens-o-matic".into(),
                "nate",
                true,
            ),
        ] {
            let place = crate::identity::place_from_text(&repo).unwrap();
            let mut start = here.start(name, item);
            start.server = server.clone();
            start.me = SessionUri::new(
                riff_core::name::Who::new(user, Some(&start.session)).unwrap(),
                place.clone(),
            );
            start.terminal = terminal;
            api.register(&start.me).await.unwrap();
            if terminal {
                let person = SessionUri::new(riff_core::name::Who::new(user, None).unwrap(), place);
                api.lead(&person, &start.session).await.unwrap();
            }
            let me = start.me.clone();
            let (client, name) = here.started(start).await;
            drop(client);
            let reach = Reach::Daemon(session_dir(&here.dir, &name).join(SOCKET));
            if user == "nate" {
                others.push(me);
            } else {
                sockets.push(reach);
            }
        }
        let worker = sockets.pop().unwrap();
        let lead = sockets.pop().unwrap();
        let other = others.pop().unwrap();

        // A work session reads the holds and posts a note, and cannot hold.
        let refused = worker.release_hold("v3.3.0", Some("x")).await.unwrap_err();
        assert_eq!(refused.to_string(), text::DAEMON_HOLD_ONLY_LEAD);
        let refused = worker.release_hold("v3.3.0", None).await.unwrap_err();
        assert_eq!(refused.to_string(), text::DAEMON_HOLD_ONLY_LEAD);

        // The lead holds: the lead of the other repository is woken.
        let held = lead
            .release_hold("v3.3.0", Some("I migrate a database."))
            .await;
        assert_eq!(held.unwrap(), Held::Set { told: 1 });
        for reach in [&lead, &worker] {
            let lines = reach.release_lines().await.unwrap();
            let holds = crate::hold::holds(&lines, "v3.3.0");
            assert_eq!(holds.len(), 1, "{lines:?}");
            assert_eq!(holds[0].reason, "I migrate a database.");
            assert_eq!(holds[0].repo, REPO);
        }
        let heard = api
            .read(&other, &crate::hold::thread(), false)
            .await
            .unwrap();
        assert_eq!(heard.len(), 1);
        assert!(heard[0].message.body.contains("asks to wait for v3.3.0"));

        // A note of a step wakes the lead of the other repository, and not
        // the lead of the session that posts it.
        assert_eq!(lead.release_news("a note").await.unwrap(), 1);
        assert_eq!(worker.release_news("a note").await.unwrap(), 1);
        assert_eq!(
            api.read(&other, &crate::hold::thread(), false)
                .await
                .unwrap()
                .len(),
            2
        );

        // The lead ends its hold once.
        assert_eq!(
            lead.release_hold("v3.3.0", None).await.unwrap(),
            Held::Ended { told: 1 }
        );
        assert_eq!(
            lead.release_hold("v3.3.0", None).await.unwrap(),
            Held::NoHold
        );
        let lines = worker.release_lines().await.unwrap();
        assert!(crate::hold::holds(&lines, "v3.3.0").is_empty());
    }

    /// 01M5GVPNAKAPA596K9361HSAAV: a riff command in the container of the
    /// lead reaches riff-server through the socket of its session. The
    /// daemon makes the call on the riff-server of the session. A work
    /// session reads too, but cannot resume the riff.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_session_reaches_its_riff_server_through_its_socket() {
        use crate::reach::Reach;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, riff_server::router()).await.unwrap();
        });
        let server = format!("http://{addr}");
        let api = riff_client::api::Api::new(&server);
        let place = crate::identity::place_from_text(&format!("a/{REPO}")).unwrap();
        let user = crate::identity::person(&place, &server).unwrap();
        let here = Here::new(Fake::default().with_image(IMAGE)).await;

        let mut sockets = Vec::new();
        for (name, item, terminal) in [
            ("riff-lead-o-r", "lead", true),
            ("riff-issue-1-aaaaaaaa", "issue-1", false),
        ] {
            let mut start = here.start(name, item);
            start.server = server.clone();
            start.me = SessionUri::new(
                riff_core::name::Who::new(user.who().user(), Some(&start.session)).unwrap(),
                place.clone(),
            );
            start.terminal = terminal;
            api.register(&start.me).await.unwrap();
            if terminal {
                // The person names the lead (01M5NJAXTQ0YKN7Q7XN0A7ZMPF).
                api.lead(&user, &start.session).await.unwrap();
            }
            let (client, name) = here.started(start).await;
            drop(client);
            sockets.push(Reach::Daemon(session_dir(&here.dir, &name).join(SOCKET)));
        }
        let worker = sockets.pop().unwrap();
        let lead = sockets.pop().unwrap();

        for reach in [&lead, &worker] {
            let served = reach.served().await;
            assert_eq!(served.server, Ok(env!("CARGO_PKG_VERSION").to_owned()));
            assert_eq!(served.hosts, Ok(vec![]));
            let who = reach.who(false).await.unwrap();
            assert!(
                who.iter()
                    .any(|s| s.uri.who().session() == Some("riff-lead-o-r-session")),
                "{who:?}"
            );
            let thread: riff_core::name::ThreadName = REPO.parse().unwrap();
            assert!(reach.holds(&thread).await.unwrap().is_empty());
        }
        let refused = worker.resume_riff().await.unwrap_err();
        assert_eq!(refused.to_string(), text::DAEMON_RESUME_ONLY_LEAD);
        lead.resume_riff().await.unwrap();

        // #1338: the ends read through the socket, also for a work
        // session. Only the lead reads the log for an audit and runs an
        // item. A riff with no sign-in has no members to read: the daemon
        // gives the answer of riff-server (a signed riff is in
        // `the_lead_reads_the_members_and_the_log_of_a_riff_with_sign_in`).
        for reach in [&lead, &worker] {
            let seen = reach.whoami().await.unwrap();
            assert!(seen.state.is_ok(), "{:?}", seen.state);
            assert!(seen.uri.is_some(), "the server knows the session");
            let facts = reach.who_facts(false).await.unwrap();
            assert!(
                facts
                    .who
                    .sessions
                    .iter()
                    .any(|s| s.uri.who().session() == Some("riff-lead-o-r-session")),
                "{:?}",
                facts.who.sessions
            );
        }
        for reach in [&lead, &worker] {
            assert!(reach.ends().await.unwrap().is_empty());
            let no_sign_in = reach.members().await.unwrap_err().to_string();
            assert!(no_sign_in.contains("Nobody is signed in"), "{no_sign_in}");
        }
        let repo: riff_core::name::ThreadName = REPO.parse().unwrap();
        let refused = worker.log(&repo).await.unwrap_err();
        assert_eq!(refused.to_string(), text::DAEMON_AUDIT_ONLY_LEAD);
        let refused = worker.run("issue-1").await.unwrap_err();
        assert_eq!(refused.to_string(), text::DAEMON_RUN_ONLY_LEAD);
        let refused = lead.run("verify-issue-1").await.unwrap_err();
        assert_eq!(
            refused.to_string(),
            text::run_not_an_issue("verify-issue-1")
        );
        let refused = lead.run("issue-1").await.unwrap_err();
        assert_eq!(refused.to_string(), text::run_no_wave(REPO));

        // #1239: a --host request of the lead goes through its socket and
        // riff-server to the daemon of the host. A worker is refused.
        let request = remote::Request::Status;
        let no_daemon = lead.host("a", &request).await.unwrap_err().to_string();
        assert!(
            no_daemon.contains("no daemon of your user on a"),
            "{no_daemon}"
        );
        let host_me = SessionUri::new(
            riff_core::name::Who::new(user.who().user(), Some("host-daemon")).unwrap(),
            place.clone(),
        );
        api.register(&host_me).await.unwrap();
        // A watch makes the session live until the test ends.
        let _watch = api.watch(&host_me).await.unwrap();
        api.alive(&host_me).await.unwrap();
        let step = remote::status_line(1, "4.0.0", 0);
        api.status(&host_me, &riff_core::wire::Status { step })
            .await
            .unwrap();
        // Signals reach the state a moment later.
        for _ in 0..100 {
            let sessions = api.who(&host_me, false).await.unwrap();
            if remote::find(&sessions, user.who().user(), REPO, "a").is_some() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let fake = tokio::spawn({
            let (api, me) = (api.clone(), host_me.clone());
            async move {
                loop {
                    let inbox = api.inbox(&me, None, false).await.unwrap();
                    for m in inbox.into_iter().flat_map(|i| i.messages) {
                        if m.message.body == "daemon status" {
                            let reply = Ok("Sessions: none.".to_owned());
                            let body = remote::reply_body(m.message.seq, "a", &reply);
                            let to = [riff_core::selector::Selector::session(
                                m.message.from.who().session().unwrap(),
                            )];
                            let kind = riff_core::wire::Kind::Note;
                            api.post(&me, None, &to, &body, kind).await.unwrap();
                            return;
                        }
                    }
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
            }
        });
        let reply = lead.host("a", &request).await.unwrap();
        assert_eq!(reply, "Sessions: none.");
        fake.await.unwrap();
        let refused = worker.host("a", &request).await.unwrap_err();
        assert_eq!(refused.to_string(), text::DAEMON_HOST_ONLY_LEAD);

        // `riff daemon status` in a container asks the daemon of the socket.
        let Reach::Daemon(socket) = &worker else {
            unreachable!()
        };
        let status = Reach::daemon_status(socket, STATUS_WAIT).await.unwrap();
        assert!(
            status.build.starts_with(env!("CARGO_PKG_VERSION")),
            "{}",
            status.build
        );

        // With no riff-server, the error names the server of the session.
        let dead = Reach::Direct("http://127.0.0.1:9".into());
        assert!(dead.build().await.is_err());
    }

    /// 01M74A8D1GV6TCPXV2XEPVA53A: through the socket of its session,
    /// each session posts, reads, sets its status, starts a long step and
    /// says that it is blocked. Only the lead pauses and resumes, tells the
    /// state of a pull request and reads the thread denials. Each session
    /// reads the projects of the riff (01M776HMKPTH3S6MYJZ8RJGWXV).
    #[tokio::test(flavor = "multi_thread")]
    async fn a_session_talks_through_its_socket_and_only_the_lead_pauses() {
        use crate::reach::Reach;
        use riff_core::wire::{Kind, PullState, RiffState, StepChange};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, riff_server::router()).await.unwrap();
        });
        let server = format!("http://{addr}");
        let api = riff_client::api::Api::new(&server);
        let place = crate::identity::place_from_text(&format!("a/{REPO}")).unwrap();
        let user = crate::identity::person(&place, &server).unwrap();
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let mut sockets = Vec::new();
        for (name, item, terminal) in [
            ("riff-lead-o-r", "lead", true),
            ("riff-issue-1-aaaaaaaa", "issue-1", false),
        ] {
            let mut start = here.start(name, item);
            start.server = server.clone();
            start.me = SessionUri::new(
                riff_core::name::Who::new(user.who().user(), Some(&start.session)).unwrap(),
                place.clone(),
            );
            start.terminal = terminal;
            api.register(&start.me).await.unwrap();
            if terminal {
                api.lead(&user, &start.session).await.unwrap();
            }
            let (client, name) = here.started(start).await;
            drop(client);
            sockets.push(Reach::Daemon(session_dir(&here.dir, &name).join(SOCKET)));
        }
        let worker = sockets.pop().unwrap();
        let lead = sockets.pop().unwrap();
        let thread: riff_core::name::ThreadName = REPO.parse().unwrap();

        for (reach, step) in [(&lead, "plans the wave"), (&worker, "writes the tests")] {
            let line = reach.set_status(&api, &user, step).await.unwrap();
            assert!(line.contains(step), "{line}");
            let note = format!("a note: {step}");
            let line = reach.post(&api, &user, &thread, &[], &note, Kind::Note);
            assert!(line.await.unwrap().starts_with("Posted"));
            let start = StepChange::Start {
                name: "a live window".into(),
            };
            assert!(!reach.step(&api, &user, start).await.unwrap().is_empty());
        }
        let line = worker.blocked(&api, &user, "which design?").await.unwrap();
        assert!(line.contains("which design?"), "{line}");
        let read = lead.read(&api, &user, None, None, true).await.unwrap();
        assert!(read.contains("a note: writes the tests"), "{read}");
        assert!(read.contains("which design?"), "{read}");
        let who = lead.who(false).await.unwrap();
        let steps: Vec<_> = who
            .iter()
            .filter_map(|s| s.status.as_ref().map(|s| s.status.step.clone()))
            .collect();
        assert!(steps.contains(&"plans the wave".to_owned()), "{steps:?}");

        // A work session cannot pause, tell a fact or read the denials.
        let quiet = crate::proof::Asker::quiet();
        let refused = worker.pause_as(&api, &user, &place, false, None, RiffState::Paused, &quiet);
        assert_eq!(
            refused.await.unwrap_err().to_string(),
            text::DAEMON_PAUSE_ONLY_LEAD
        );
        let refused = worker.denials(&api, &user, 0).await.unwrap_err();
        assert_eq!(refused.to_string(), text::DAEMON_DENIALS_ONLY_LEAD);
        let Reach::Daemon(socket) = &worker else {
            unreachable!()
        };
        let fact = ServerCall::Fact {
            issue: 1,
            number: 40,
            state: PullState::Asked,
        };
        let refused = crate::session_relay::ask_server(socket, &fact).await;
        assert_eq!(
            refused.unwrap_err().to_string(),
            text::DAEMON_FACT_ONLY_LEAD
        );

        // The lead pauses and resumes the repository, and reads the
        // denials.
        for state in [RiffState::Paused, RiffState::Running] {
            let line = lead.pause_as(&api, &user, &place, false, None, state, &quiet);
            assert!(line.await.unwrap().contains(REPO));
        }
        assert!(lead.denials(&api, &user, 0).await.unwrap().is_empty());
        lead.fact(&api, &user, 1, 40, PullState::Asked).await;
        let Reach::Daemon(socket) = &lead else {
            unreachable!()
        };
        let told = crate::session_relay::ask_server(socket, &fact).await;
        assert_eq!(told.unwrap(), Value::Null);
        for reach in [&lead, &worker] {
            assert!(reach.projects().await.unwrap().projects.is_empty());
        }
    }

    /// #1619: `riff plan hold` and `riff plan free` in the container of the
    /// lead reach riff-server through the socket of the session. The lead
    /// holds and frees; riff-server refuses a work session.
    #[tokio::test(flavor = "multi_thread")]
    async fn the_lead_holds_and_frees_an_item_through_its_socket() {
        use crate::reach::Reach;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, riff_server::router()).await.unwrap();
        });
        let server = format!("http://{addr}");
        let api = riff_client::api::Api::new(&server);
        let place = crate::identity::place_from_text(&format!("a/{REPO}")).unwrap();
        let user = crate::identity::person(&place, &server).unwrap();
        let here = Here::new(Fake::default().with_image(IMAGE)).await;

        let mut sockets = Vec::new();
        for (name, item, terminal) in [
            ("riff-lead-o-r", "lead", true),
            ("riff-issue-1-aaaaaaaa", "issue-1", false),
        ] {
            let mut start = here.start(name, item);
            start.server = server.clone();
            start.me = SessionUri::new(
                riff_core::name::Who::new(user.who().user(), Some(&start.session)).unwrap(),
                place.clone(),
            );
            start.terminal = terminal;
            api.register_as(&start.me, !terminal).await.unwrap();
            if terminal {
                api.lead(&user, &start.session).await.unwrap();
            }
            let (client, name) = here.started(start).await;
            drop(client);
            sockets.push(Reach::Daemon(session_dir(&here.dir, &name).join(SOCKET)));
        }
        let worker = sockets.pop().unwrap();
        let lead = sockets.pop().unwrap();
        let thread: riff_core::name::ThreadName = REPO.parse().unwrap();

        // A work session is refused by riff-server, and holds nothing.
        let refused = worker
            .plan_hold(&thread, "issue-12", "no right")
            .await
            .unwrap_err();
        assert!(
            refused.to_string().contains("a worker cannot hold an item"),
            "{refused:#}"
        );
        assert!(worker.holds(&thread).await.unwrap().is_empty());

        // The lead holds, replaces the reason, and frees.
        let line = lead
            .plan_hold(&thread, "issue-12", "waits for the word of Mike")
            .await
            .unwrap();
        assert!(line.contains("issue-12"), "{line}");
        assert!(line.contains("is on hold now"), "{line}");
        let holds = worker.holds(&thread).await.unwrap();
        assert_eq!(holds["issue-12"].reason, "waits for the word of Mike");
        let line = lead
            .plan_hold(&thread, "issue-12", "waits for the word of Mike")
            .await
            .unwrap();
        assert!(
            line.contains("was on hold with this reason already"),
            "{line}"
        );

        let refused = worker.plan_free(&thread, "issue-12").await.unwrap_err();
        assert!(
            refused.to_string().contains("a worker cannot free an item"),
            "{refused:#}"
        );
        assert_eq!(worker.holds(&thread).await.unwrap().len(), 1);
        let line = lead.plan_free(&thread, "issue-12").await.unwrap();
        assert!(line.contains("is free of its hold"), "{line}");
        assert!(lead.holds(&thread).await.unwrap().is_empty());
        let line = lead.plan_free(&thread, "issue-12").await.unwrap();
        assert!(line.contains("was not on hold"), "{line}");
    }

    /// #1338: the lead reads the members and the records of the log
    /// through the socket of its session, from a riff with sign-in. The
    /// daemon makes the calls with the sign-in of the person on the
    /// host. A work session reads the members, and cannot read the log.
    #[tokio::test(flavor = "multi_thread")]
    async fn the_lead_reads_the_members_and_the_log_of_a_riff_with_sign_in() {
        use crate::reach::Reach;
        use riff_server::Service;
        use riff_server::auth::Config;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let server = format!("http://{}", listener.local_addr().unwrap());
        riff_client::secrets::mock_store();
        riff_client::login::logout(&server).unwrap();
        let service = Service::new(Config {
            provider: Some(riff_server::oidc::Provider {
                issuer: "https://accounts.example.com".into(),
                client_id: "riff".into(),
                client_secret: None,
                allowed_domains: Vec::new(),
            }),
            ..Config::new(&server)
        });
        let router = service.router();
        tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
        // The first person to sign in is an admin.
        let jkt = riff_client::device::key(&server).unwrap().thumbprint();
        let pair = service.admit("ada@gmail.com", false, &jkt).await.unwrap();
        riff_client::login::store(
            &server,
            &riff_client::login::SignIn {
                user: pair.user.clone(),
                access_token: pair.access_token.clone(),
                refresh_token: pair.refresh_token.clone(),
                expires_at: u64::MAX,
                riff_id: service.riff_id(),
            },
        )
        .unwrap();
        let api = riff_client::api::Api::new(&server).signed_in(None).unwrap();
        let place = crate::identity::place_from_text(&format!("a/{REPO}")).unwrap();
        let person = SessionUri::new(
            riff_core::name::Who::new(&pair.user, None).unwrap(),
            place.clone(),
        );
        // A fake forge: the token of a session on GitHub asks no real `gh`.
        let world: Arc<dyn World> = Arc::new(Server::default());
        let here =
            Here::with_world(Fake::default().with_image(IMAGE), QUIET_LIMIT, Some(world)).await;

        let mut sockets = Vec::new();
        for (name, item, terminal) in [
            ("riff-lead-o-r", "lead", true),
            ("riff-issue-1-aaaaaaaa", "issue-1", false),
        ] {
            let mut start = here.start(name, item);
            start.server = server.clone();
            let who = riff_core::name::Who::new(&pair.user, Some(&start.session)).unwrap();
            start.me = SessionUri::new(who, place.clone());
            start.terminal = terminal;
            let session = api.clone().signed_in(Some(&start.session)).unwrap();
            session
                .start(&start.me, riff_core::wire::StartReason::Process, !terminal)
                .await
                .unwrap();
            if terminal {
                api.lead(&person, &start.session).await.unwrap();
            }
            let (client, name) = here.started(start).await;
            drop(client);
            sockets.push(Reach::Daemon(session_dir(&here.dir, &name).join(SOCKET)));
        }
        let worker = sockets.pop().unwrap();
        let lead = sockets.pop().unwrap();

        for reach in [&lead, &worker] {
            let members = reach.members().await.unwrap();
            assert_eq!(members.admins, ["ada@gmail.com"]);
        }
        let repo: riff_core::name::ThreadName = REPO.parse().unwrap();
        let log = lead.log(&repo).await.unwrap();
        assert!(!log.records.is_empty());
        assert_eq!(log.pruned, None);
        let refused = worker.log(&repo).await.unwrap_err();
        assert_eq!(refused.to_string(), text::DAEMON_AUDIT_ONLY_LEAD);
    }

    /// Waits until `done` is true.
    async fn until_async<F: std::future::Future<Output = bool>>(mut done: impl FnMut() -> F) {
        let start = std::time::Instant::now();
        while !done().await {
            assert!(start.elapsed() < Duration::from_secs(30), "timed out");
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    /// #1858, 01M749XKWD72JYB3QD8RYNHKTV, 01M749XKZ7N13R6EDJEREZZ0F4:
    /// riff-server refuses one send of the facts of a host. The daemon
    /// keeps the cause for `riff daemon status`, and the next look sends
    /// the facts again. The host then stays in the part `Hosts` of `who`
    /// while its wave runs, and the daemon keeps no failure.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_send_of_the_facts_that_fails_one_time_goes_out_at_the_next_look() {
        use axum::extract::Request;
        use axum::middleware::{Next, from_fn};
        use axum::response::IntoResponse;
        use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

        let sent = Arc::new(AtomicUsize::new(0));
        let go = Arc::new(tokio::sync::Notify::new());
        let router = {
            let (sent, go) = (sent.clone(), go.clone());
            riff_server::router().layer(from_fn(move |request: Request, next: Next| {
                let (sent, go) = (sent.clone(), go.clone());
                async move {
                    if request.uri().path() == "/v1/machine" {
                        match sent.fetch_add(1, SeqCst) {
                            0 => {
                                let build = Build::this().to_string();
                                let refused = axum::http::StatusCode::INTERNAL_SERVER_ERROR;
                                let header = [(riff_core::build::HEADER, build)];
                                return (refused, header, "the test refuses the facts")
                                    .into_response();
                            }
                            // The second send waits until the test saw the
                            // failure.
                            1 => go.notified().await,
                            _ => {}
                        }
                    }
                    next.run(request).await
                }
            }))
        };
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
        let server = format!("http://{addr}");
        let api = riff_client::api::Api::new(&server);
        let place = crate::identity::place_from_text(&format!("a/{REPO}")).unwrap();
        let user = crate::identity::person(&place, &server).unwrap();
        let lead = SessionUri::new(
            riff_core::name::Who::new(user.who().user(), Some("l1")).unwrap(),
            place,
        );
        api.register(&lead).await.unwrap();

        // The wave of o/r runs on the host `a`: it waits for room.
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        a_wave_that_waits(&here.daemon, &here.dir).await;
        let wave = Wave {
            repo: REPO.into(),
            main: here.root.path().to_owned(),
            server,
            host: "a".into(),
        };
        let served = remote::serve_in_file(&here.dir, &wave).unwrap();
        let every = Duration::from_millis(200);
        let serving = tokio::spawn(remote::serve(
            here.dir.clone(),
            served,
            here.daemon.news.clone(),
            here.daemon.sends.clone(),
            here.daemon.starts.clone(),
            every,
        ));

        // The first send failed: `riff daemon status` says why.
        until_async(|| async {
            let status = here.daemon.status().await;
            status.sends.iter().any(|s| s.failed.is_some())
        })
        .await;
        let status = here.daemon.status().await;
        assert_eq!(status.sends.len(), 1, "{:?}", status.sends);
        assert_eq!(status.sends[0].repo, REPO);
        let failed = status.sends[0].failed.clone().unwrap();
        assert_eq!(failed.count, 1);
        assert!(
            failed.cause.contains("the test refuses the facts"),
            "{failed:?}"
        );
        let shown = text::daemon_status(&status, now_ms());
        let line = format!("Facts: 1 send of the facts of this host for {REPO} failed in");
        assert!(shown.contains(&line), "{shown}");

        // The next look sends them: the host is in `Hosts`, with its wave.
        go.notify_one();
        let listed = || async {
            let who = api.who(&lead, false).await.unwrap();
            let hosts = riff_client::daemons::hosts(&who);
            hosts.into_iter().find(|h| h.host == "a")
        };
        until_async(|| async { listed().await.is_some() }).await;
        let status = here.daemon.status().await;
        assert_eq!(status.sends[0].failed, None, "{:?}", status.sends);
        assert!(status.sends[0].ok_ms.is_some());
        assert!(!text::daemon_status(&status, now_ms()).contains("Facts:"));

        // The host stays listed while the wave runs, look after look.
        let before = sent.load(SeqCst);
        for _ in 0..10 {
            let host = listed().await.expect("the host stays in Hosts");
            assert!(host.age_secs <= 1, "{}", host.age_secs);
            assert!(host.facts.waves.iter().any(|w| w.repo == "o/r"), "{host:?}");
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        assert!(sent.load(SeqCst) > before, "the looks go on");
        assert_eq!(here.daemon.status().await.sends[0].failed, None);

        // The end of the session forgets its sends.
        serving.abort();
        let _ = serving.await;
        assert!(here.daemon.status().await.sends.is_empty());
    }

    /// #2075, 01M7AYXJ4VR06W2C9G3XV59FE1, 01M7AYXJ7TBRHAANV6S5TV5EP1: the
    /// keyring is locked at the start of the session of the daemon on
    /// riff-server, as at a login with a security key. The start fails,
    /// and `riff daemon status` names the repository and the cause. The
    /// keyring answers at the next look: the session starts, riff-server
    /// lists it, and the status has no such line.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_start_on_a_locked_keyring_fails_and_the_next_look_starts_the_session() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, riff_server::router()).await.unwrap() });
        let server = format!("http://{addr}");
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        parts::set(&here.dir, REPO, |p| p.workers = true).unwrap();
        // The keyring refuses the next read of the sign-in at this server.
        let name = riff_client::login::secret_name(&server);
        let entry = keyring_core::Entry::new(riff_client::secrets::SERVICE, &name).unwrap();
        let cred: &keyring_core::mock::Cred = entry.as_any().downcast_ref().unwrap();
        let locked = std::io::Error::other("object locked");
        cred.set_error(keyring_core::Error::NoStorageAccess(Box::new(locked)));

        let wave = Wave {
            repo: REPO.into(),
            main: here.root.path().to_owned(),
            server: server.clone(),
            host: "a".into(),
        };
        let served = remote::serve_in_file(&here.dir, &wave).unwrap();
        // The time to the next look lets the test see the failure first.
        let every = Duration::from_secs(2);
        let serving = tokio::spawn(remote::serve(
            here.dir.clone(),
            served,
            here.daemon.news.clone(),
            here.daemon.sends.clone(),
            here.daemon.starts.clone(),
            every,
        ));

        until_async(|| async { !here.daemon.status().await.unserved.is_empty() }).await;
        let status = here.daemon.status().await;
        let unserved = &status.unserved[0];
        assert_eq!((unserved.repo.as_str(), unserved.count), (REPO, 1));
        assert!(unserved.cause.contains("is locked"), "{unserved:?}");
        let shown = text::daemon_status(&status, now_ms());
        let line = format!("riff-server: this daemon has no session for {REPO}. 1 start failed in");
        assert!(shown.contains(&line), "{shown}");

        // The next look starts the session: riff-server lists it.
        let api = riff_client::api::Api::new(&server);
        let place = crate::identity::place_from_text(&format!("a/{REPO}")).unwrap();
        let person = crate::identity::person(&place, &server).unwrap();
        let me = SessionUri::new(
            riff_core::name::Who::new(person.who().user(), Some("p1")).unwrap(),
            place,
        );
        api.register(&me).await.unwrap();
        until_async(|| async {
            let who = api.who(&me, false).await.unwrap();
            remote::find(&who, me.who().user(), REPO, "a").is_some()
        })
        .await;
        let status = here.daemon.status().await;
        assert!(status.unserved.is_empty(), "{:?}", status.unserved);
        let shown = text::daemon_status(&status, now_ms());
        assert!(!shown.contains("riff-server:"), "{shown}");
        serving.abort();
        let _ = serving.await;
    }

    /// 01M57D4FX5VHQR150QTDS6BA1C, 01M57D4G1TS8BHJF5A8PW2D79C: the lead
    /// on `a` follows a session of `b` up to its end. It gets the same
    /// lines as `riff daemon events` on `b`, and no secret.
    #[tokio::test(flavor = "multi_thread")]
    async fn the_lead_follows_the_events_of_a_session_of_another_host_with_no_secret() {
        let h = hosts().await;
        let (client, name) =
            h.b.started(h.b.start("riff-issue-12-1a2b3c4d", "issue-12"))
                .await;
        drop(client);
        let socket = session_dir(&h.b.dir, &name);
        let (mut relay, _) = Relay::connect(&socket, 1, false).await;
        // 01M7G9W1GMGYDY64DP2QVSJ9WX: the daemon scrubs the decoded text
        // of the JSON, so an escape sequence that splits a token, as JSON
        // writes it, keeps no part of it.
        let split = r#"{"type":"user","message":{"content":[{"type":"tool_result","is_error":true,"content":"gho_sec\u001b[0mret1"}]}}"#;
        let early = [TURN[0], TURN[1], split];
        for (seq, line) in (1..).zip(early) {
            relay.event(seq, line).await;
        }

        let lines = Arc::new(Mutex::new(Vec::new()));
        let follow = {
            let (api, lead, name, lines) =
                (h.api.clone(), h.lead.clone(), name.clone(), lines.clone());
            tokio::spawn(async move {
                let show = |line: &str| lines.lock().unwrap().push(line.to_owned());
                remote::follow_events(&api, &lead, "b", &name, show).await
            })
        };
        // The lines of `riff daemon events` on b: with no secret.
        let scrub = Scrub::new(["gho_secret1".to_owned()]);
        let mut view = crate::run::View::default();
        let mut on_b = |line: &str| view.shown(&scrub.event(line));
        let first: Vec<String> = early.iter().flat_map(|l| on_b(l)).collect();
        until_async(|| async { lines.lock().unwrap().len() >= first.len() }).await;
        relay.event(4, TURN[2]).await;
        relay.exit(5, 0).await;
        let failed = follow.await.unwrap().unwrap();
        assert!(!failed);

        let mut want = first;
        want.extend(on_b(TURN[2]));
        want.push(text::daemon_session_ends(&name, Some(0)));
        let got = lines.lock().unwrap().clone();
        assert_eq!(got, want);
        assert!(
            got.contains(&"! the tool failed: [secret]".to_owned()),
            "{got:?}"
        );
        assert!(got.iter().all(|l| !l.contains("ret1")), "{got:?}");

        // The daemon of a owns no such session.
        let none = remote::follow_events(&h.api, &h.lead, "a", &name, |_| {}).await;
        assert_eq!(
            none.unwrap_err().to_string(),
            text::daemon_no_session(&name)
        );
    }

    /// 01M57D4FTP2NXAE18XFRXCJ79H, 01M57D4FZGCVE62AP4MVG59HM4: the status
    /// of the daemon of `b` comes to the lead in their direct thread.
    /// Another user does not read it.
    #[tokio::test(flavor = "multi_thread")]
    async fn the_view_of_another_host_comes_in_a_direct_thread_that_no_other_user_reads() {
        let h = hosts().await;
        let (_client, name) =
            h.b.started(h.b.start("riff-issue-12-1a2b3c4d", "issue-12"))
                .await;
        let status = remote::state(&h.api, &h.lead, "b").await.unwrap();
        assert_eq!(status.dir, h.b.dir);
        assert!(status.sessions.iter().any(|s| s.name == name));
        let empty = remote::state(&h.api, &h.lead, "a").await.unwrap();
        assert_eq!(empty.dir, h.a.dir);
        assert!(empty.sessions.is_empty());

        let brett: SessionUri = format!("riff://brett@k/{REPO}?session=b1").parse().unwrap();
        h.api.register(&brett).await.unwrap();
        let threads = h.api.threads(&brett).await.unwrap();
        assert!(threads.iter().all(|t| !t.thread.is_direct()), "{threads:?}");
        let repo = brett.default_thread().unwrap();
        let read = h.api.read(&brett, &repo, true).await.unwrap_or_default();
        assert!(
            read.iter().all(|m| !m.message.body.contains(&name)),
            "{read:?}"
        );
        let mine = h.api.threads(&h.lead).await.unwrap();
        assert!(mine.iter().any(|t| t.thread.is_direct()), "{mine:?}");
    }

    /// 01M57D4FX5VHQR150QTDS6BA1C: with no new event, the page is empty
    /// after the hold, and starts after the same event.
    #[tokio::test]
    async fn a_page_with_no_new_event_ends_after_the_hold() {
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let (client, name) = here
            .started(here.start("riff-issue-12-1a2b3c4d", "issue-12"))
            .await;
        drop(client);
        let socket = session_dir(&here.dir, &name);
        let (mut relay, _) = Relay::connect(&socket, 1, false).await;
        relay.event(1, TURN[0]).await;
        let hold = Duration::from_millis(200);
        let page = remote::page(&here.dir, &name, (0, 0), hold).await.unwrap();
        assert_eq!(page.last, 1);
        assert!(!page.lines.is_empty());
        let empty = remote::page(&here.dir, &name, (1, 0), hold).await.unwrap();
        assert_eq!(
            empty,
            remote::Page {
                lines: Vec::new(),
                last: 1,
                notes: 0,
                end: None
            }
        );
    }

    /// 01M57D4FX5VHQR150QTDS6BA1C: the lines of the daemon about a
    /// session count in the limit of a page too. A page has at most
    /// [`remote::PAGE_LINES`] of them, and the next page goes on after the
    /// last one, with each line one time.
    #[tokio::test]
    async fn a_page_has_at_most_its_limit_of_lines_of_the_daemon() {
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let (client, name) = here
            .started(here.start("riff-issue-12-1a2b3c4d", "issue-12"))
            .await;
        drop(client);
        let owned = here.daemon.lock().get(&name).cloned().unwrap();
        let all: Vec<String> = (0..remote::PAGE_LINES + 5)
            .map(|n| format!("line {n}"))
            .collect();
        for line in &all {
            Owned::say_line(&mut owned.lock(), line.clone());
        }
        let hold = Duration::from_millis(200);
        let first = remote::page(&here.dir, &name, (0, 0), hold).await.unwrap();
        assert_eq!(first.lines, all[..remote::PAGE_LINES]);
        assert_eq!(first.notes, u64::try_from(remote::PAGE_LINES).unwrap());
        let next = remote::page(&here.dir, &name, (0, first.notes), hold)
            .await
            .unwrap();
        assert_eq!(next.lines, all[remote::PAGE_LINES..]);
    }

    /// 01M5SMP2FFEHJPZBJVGAWBXNNP (#1441): the lead asks a page of the
    /// events of a session on the socket of its own session, and gets the
    /// same page as `remote::page` gives. A worker gets a refusal.
    #[tokio::test]
    async fn the_lead_asks_a_page_of_events_through_its_socket_and_a_worker_is_refused() {
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let (client, name) = here
            .started(here.start("riff-issue-12-1a2b3c4d", "issue-12"))
            .await;
        drop(client);
        let worker = session_dir(&here.dir, &name);
        let (mut relay, _) = Relay::connect(&worker, 1, false).await;
        relay.event(1, TURN[0]).await;
        relay.event(2, TURN[2]).await;
        let mut lead = here.start("riff-lead-o-r", "lead");
        lead.terminal = true;
        let (_lead_client, lead_name) = here.started(lead).await;
        let lead = session_dir(&here.dir, &lead_name).join(SOCKET);

        let call = ServerCall::Events {
            name: name.clone(),
            after: 0,
            notes: 0,
        };
        let reply = crate::session_relay::ask_server(&lead, &call)
            .await
            .unwrap();
        let page: remote::Page = reply.as_str().unwrap().parse().unwrap();
        let mut view = crate::run::View::default();
        let mut want = view.shown(TURN[0]);
        want.extend(view.shown(TURN[2]));
        assert_eq!((page.last, page.end), (2, None));
        assert_eq!(page.lines, want);

        let error = crate::session_relay::ask_server(&worker.join(SOCKET), &call)
            .await
            .unwrap_err();
        assert!(
            format!("{error:#}").contains(text::DAEMON_EVENTS_ONLY_LEAD),
            "{error:#}"
        );

        let next = ServerCall::Events {
            name: name.clone(),
            after: 2,
            notes: page.notes,
        };
        relay.exit(3, 0).await;
        let reply = crate::session_relay::ask_server(&lead, &next)
            .await
            .unwrap();
        let page: remote::Page = reply.as_str().unwrap().parse().unwrap();
        assert_eq!(page.end, Some(false), "{page:?}");
    }

    /// A log of the daemon with a line of issue-12 before 07:12, and
    /// three after it, with token-like texts, a secret value after a quote
    /// with a space, and the value of a header of an MCP server of the
    /// host ([`MCP`]).
    const LOG: &str = "2026-11-14T07:00:00Z riff daemon: o/r: claims issue-12\n\
         2026-11-14T07:12:00Z riff daemon: o/r: claims issue-12 again\n\
         2026-11-14T07:13:00Z riff daemon: issue-12 pushes with ghs_abc1, sk-ant-oat01-x_y \
         and {\"msg\":\"x y\",\"env\":\"DB_PASSWORD=qqone qqtwo\"} x\n\
         2026-11-14T07:14:00Z riff daemon: o/r: claims issue-13\n\
         2026-11-14T07:15:00Z riff daemon: issue-12: docs refused docs-header-value-1\n";

    /// The MCP servers of the host: `docs`, with a secret header.
    const MCP: &str =
        r#"{"mcpServers": {"docs": {"url": "u", "headers": {"X-Docs": "docs-header-value-1"}}}}"#;

    /// The lines of [`LOG`] of issue-12 since 07:12, with no secret. A
    /// word that starts like a token goes whole, with its comma
    /// (01M7FXE86QYC8D6P6WDK69ZSMA). The rest of the line after
    /// `DB_PASSWORD=` goes (01M7GGCT0Z0GXM3BCAAGX7CE6Q).
    const LOG_SHOWN: &str = "2026-11-14T07:12:00Z riff daemon: o/r: claims issue-12 again\n\
         2026-11-14T07:13:00Z riff daemon: issue-12 pushes with [secret] [secret] \
         and {\"msg\":\"x y\",\"env\":\"DB_PASSWORD=[secret]\n\
         2026-11-14T07:15:00Z riff daemon: issue-12: docs refused [secret]";

    /// #2156, 01M7EX1PYJ99BDSVJK7MAPDFD0, 01M7EX1Q1F468NWGPJJS0W0ZG9,
    /// 01M7GGCT0Z0GXM3BCAAGX7CE6Q: the lead on `a` reads the log of the
    /// daemon of `b` through riff-server: the lines since a time with a
    /// text, and no secret, also of the MCP servers of `b` and no word
    /// after `DB_PASSWORD=`. The daemon of `a` has no log file: its error
    /// names the file. A worker gets a refusal.
    #[tokio::test(flavor = "multi_thread")]
    #[allow(clippy::await_holding_lock)]
    async fn the_lead_reads_the_log_of_another_host_and_a_worker_is_refused() {
        let _token = crate::claude_token::test_token();
        let h = hosts().await;
        std::fs::write(h.b.dir.join(log::FILE), LOG).unwrap();
        std::fs::write(h.b.dir.join(crate::session_mcp::FILE), MCP).unwrap();
        let since = log::since_at("2026-11-14T07:12Z", &chrono::Utc::now()).unwrap();
        let query = log::Query::new(Some(since), None, vec!["issue-12".into()]).unwrap();
        let request = remote::Request::Log(query);
        let wait = remote::REPLY_WAIT;
        let reply = remote::ask(&h.api, &h.lead, "b", &request, wait).await;
        assert_eq!(reply.unwrap(), LOG_SHOWN);
        let probe = vec!["docs-header".into(), "qqtwo".into()];
        let probe = log::Query::new(None, None, probe).unwrap();
        let reply = remote::ask(&h.api, &h.lead, "b", &remote::Request::Log(probe), wait).await;
        assert_eq!(reply.unwrap(), text::daemon_log(&log::Found::default()));

        let none = remote::ask(&h.api, &h.lead, "a", &request, wait).await;
        let none = none.unwrap_err().to_string();
        let file = h.a.dir.join(log::FILE).display().to_string();
        assert!(none.contains(&file), "{none}");

        let worker = SessionUri::new(
            riff_core::name::Who::new(h.lead.who().user(), Some("w1")).unwrap(),
            h.lead.place().clone(),
        );
        h.api.register(&worker).await.unwrap();
        let refused = remote::ask(&h.api, &worker, "b", &request, wait).await;
        let refused = refused.unwrap_err().to_string();
        assert!(
            refused.starts_with("refused: \"daemon log --since 2026-11-14T07:12:00Z\n"),
            "{refused}"
        );
        assert!(refused.contains("which is not the lead"), "{refused}");
    }

    /// #2156, 01M7EX1PYJ99BDSVJK7MAPDFD0, 01M7EX1Q1F468NWGPJJS0W0ZG9,
    /// 01M7GGCT0Z0GXM3BCAAGX7CE6Q: the lead in a container reads the log of
    /// the daemon of its host on the socket of its session, with no
    /// secret, also of the MCP servers of the host and no word after
    /// `DB_PASSWORD=`. A worker gets a refusal.
    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn the_lead_reads_the_log_of_its_daemon_through_its_socket_and_a_worker_is_refused() {
        let _token = crate::claude_token::test_token();
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        std::fs::write(here.dir.join(log::FILE), LOG).unwrap();
        let (client, name) = here
            .started(here.start("riff-issue-12-1a2b3c4d", "issue-12"))
            .await;
        drop(client);
        let worker = session_dir(&here.dir, &name).join(SOCKET);
        let mut lead = here.start("riff-lead-o-r", "lead");
        lead.terminal = true;
        let (_lead_client, lead_name) = here.started(lead).await;
        let lead = session_dir(&here.dir, &lead_name).join(SOCKET);
        std::fs::write(here.dir.join(crate::session_mcp::FILE), MCP).unwrap();

        let since = log::since_at("2026-11-14T07:12:00Z", &chrono::Utc::now()).unwrap();
        let query = log::Query::new(Some(since), None, vec!["issue-12".into()]).unwrap();
        let shown = crate::reach::Reach::daemon_log(&lead, &query).await;
        assert_eq!(shown.unwrap(), LOG_SHOWN);
        let probe = vec!["docs-header".into(), "qqtwo".into()];
        let probe = log::Query::new(None, None, probe).unwrap();
        let shown = crate::reach::Reach::daemon_log(&lead, &probe).await;
        assert_eq!(shown.unwrap(), text::daemon_log(&log::Found::default()));
        let refused = crate::reach::Reach::daemon_log(&worker, &query).await;
        let refused = format!("{:#}", refused.unwrap_err());
        assert!(refused.contains(text::DAEMON_LOG_ONLY_LEAD), "{refused}");
    }

    /// #2156, 01M7EX1Q1F468NWGPJJS0W0ZG9: the filter of the log of the
    /// daemon holds each secret that the daemon takes out of the events of
    /// a session of the same host: the token of `riff claude-token` in the
    /// OS keyring, else the tokens of the sign-in file of claude, and each
    /// secret of the MCP servers of the host.
    #[tokio::test]
    #[allow(clippy::await_holding_lock)]
    async fn the_log_filter_holds_each_secret_of_the_events_filter() {
        let _token = crate::claude_token::test_token();
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        std::fs::write(
            here.dir.join(crate::session_mcp::FILE),
            r#"{"mcpServers": {"docs": {"url": "u", "headers": {"X-Docs": "docs-header-value-1"}},
                "db": {"command": "db", "env": {"DB_AUTH": "db-env-value-2"}}}}"#,
        )
        .unwrap();
        let credentials = here.root.path().join(".credentials.json");
        let file = r#"{"claudeAiOauth":{"accessToken":"an-access-token-1",
            "refreshToken":"a-refresh-token-1","expiresAt":9000000000000}}"#;
        std::fs::write(&credentials, file).unwrap();
        let mcp = ["docs-header-value-1", "db-env-value-2"];
        for token in [None, Some("a-keyring-token-1")] {
            let mut want = match token {
                Some(token) => {
                    crate::claude_token::store(&here.dir, token).unwrap();
                    vec![token]
                }
                None => vec!["an-access-token-1", "a-refresh-token-1"],
            };
            want.extend(mcp);
            // The secrets of a start, as `riff run` and the daemon make them.
            let claude = crate::run::claude_of(&here.dir, &credentials, 0).unwrap();
            let host = crate::run::Host {
                home: here.root.path().to_owned(),
                user: "u".into(),
                claude,
            };
            let start = here.start("riff-issue-12-1a2b3c4d", "issue-12");
            let (mut spec, mut values, mut events) = (start.spec, start.values, host.secrets());
            here.daemon.give_mcp(&mut spec, &mut values, &mut events);
            events.sort();
            want.sort();
            assert_eq!(events, want);

            let log = log::secrets_of(&here.dir, Some(&credentials)).unwrap();
            let missing: Vec<&String> = events.iter().filter(|s| !log.contains(s)).collect();
            assert!(missing.is_empty(), "{token:?}: {missing:?}");
        }
    }

    /// #2156, 01M7F3YFHRQ54RKN9SBJGYWGYY: the lead on `a` asks for the most
    /// lines of the log of `b`, with lines that have more bytes in JSON
    /// than in the log: the answer at its byte cap comes back through
    /// riff-server. Signed, as a daemon with a sign-in posts it, the
    /// answer fits in one call to riff-server, and riff-server refuses a
    /// larger call.
    #[tokio::test(flavor = "multi_thread")]
    #[allow(clippy::await_holding_lock)]
    async fn an_answer_of_the_log_at_its_byte_cap_comes_through_riff_server() {
        use riff_core::wire::{Call, Post};
        let _token = crate::claude_token::test_token();
        let h = hosts().await;
        // Each line has 1000 characters, and about 3300 bytes in JSON.
        let log: String = (0..log::MOST_LINES)
            .map(|n| {
                let rest = "\"\\\u{1}".repeat(log::LINE_CHARS);
                format!("2026-11-14T07:12:00Z {n:04} {rest}\n")
            })
            .collect();
        std::fs::write(h.b.dir.join(log::FILE), &log).unwrap();
        let query = log::Query::new(None, Some(log::MOST_LINES), vec![]).unwrap();
        let request = remote::Request::Log(query.clone());
        let wait = Duration::from_secs(60);
        let reply = remote::ask(&h.api, &h.lead, "b", &request, wait).await;
        let found = log::pick([log.as_bytes()], &query, &Scrub::default()).unwrap();
        let more = found.more().map(|more| more.limit);
        assert_eq!(more, Some(log::Limit::MostBytes));
        assert!(!found.lines().is_empty());
        let reply = reply.unwrap();
        assert_eq!(reply, text::daemon_log(&found));

        let body = remote::reply_body(1, "b", &Ok(reply));
        let to = vec![riff_core::selector::Selector::session("l1")];
        let mut post = Post::new(&h.lead, None, to, &body);
        post.sign(&riff_core::dpop::Key::generate(), 1_794_640_320_000);
        let call = serde_json::to_vec(&post).unwrap().len();
        assert!(call > log::SERVER_BYTES * 3 / 4, "{call}");
        assert!(call <= log::SERVER_BYTES, "{call}");

        let url = format!("{}{}", h.api.base(), Post::PATH);
        for (bytes, refused) in [(log::SERVER_BYTES, false), (log::SERVER_BYTES + 1, true)] {
            let status = reqwest::Client::new()
                .post(&url)
                .header(riff_core::build::HEADER, riff_core::build::VERSION)
                .header(reqwest::header::CONTENT_TYPE, "application/json")
                .body(vec![b' '; bytes])
                .send()
                .await
                .unwrap()
                .status();
            let too_large = status == reqwest::StatusCode::PAYLOAD_TOO_LARGE;
            assert_eq!(too_large, refused, "{bytes}: {status}");
        }
    }

    /// 01M57GCZXZZRPGGWC5HZS49DGM: a replay gives each line of the
    /// daemon after the event before it, and only the lines that came
    /// after the event `after`.
    #[test]
    fn a_replay_gives_each_line_of_the_daemon_in_its_place() {
        let log = "e1\ne2\ne3\n";
        let lines = [(1, "A".to_owned()), (2, "B".to_owned())];
        let shown = |after: u64| {
            let (out, mut said) = Out::keep();
            replay(&out, log, 3, after, &lines);
            drop(out);
            let mut shown = Vec::new();
            while let Ok(say) = said.try_recv() {
                shown.push(match say {
                    Say::Event { line, .. } => line,
                    Say::Line { text } => text,
                    other => panic!("{other:?}"),
                });
            }
            shown
        };
        assert_eq!(shown(0), ["e1", "A", "e2", "B", "e3"]);
        assert_eq!(shown(1), ["A", "e2", "B", "e3"]);
        assert_eq!(shown(2), ["B", "e3"]);
        assert_eq!(shown(3), Vec::<String>::new());
    }

    /// Waits until the daemon in the folder `dir` runs no session.
    async fn until_no_session(dir: &Path) {
        let start = std::time::Instant::now();
        while !status(dir).await.unwrap().sessions.is_empty() {
            assert!(start.elapsed() < Duration::from_secs(5), "timed out");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    /// 01M57D4FX5VHQR150QTDS6BA1C, 01M57GCZVJAHAMPEYY1T6GA48P: the
    /// session ends between two pages, while no follower is on it. The
    /// next page gives the events after the page before and the end, not
    /// an error.
    #[tokio::test]
    async fn a_session_that_ends_between_two_pages_gives_the_end_on_the_next_page() {
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let (client, name) = here
            .started(here.start("riff-issue-12-1a2b3c4d", "issue-12"))
            .await;
        drop(client);
        let socket = session_dir(&here.dir, &name);
        let (mut relay, _) = Relay::connect(&socket, 1, false).await;
        relay.event(1, TURN[0]).await;
        let hold = Duration::from_millis(200);
        let first = remote::page(&here.dir, &name, (0, 0), hold).await.unwrap();
        assert_eq!((first.last, first.end), (1, None));

        relay.event(2, TURN[2]).await;
        relay.exit(3, 0).await;
        until_no_session(&here.dir).await;
        let next = remote::page(&here.dir, &name, (1, 0), hold).await.unwrap();
        let mut view = crate::run::View::default();
        view.shown(TURN[0]);
        let mut want = view.shown(TURN[2]);
        want.push(text::daemon_session_ends(&name, Some(0)));
        assert_eq!(
            next,
            remote::Page {
                lines: want,
                last: 2,
                notes: 0,
                end: Some(false)
            }
        );
    }

    /// 01M57GCZXZZRPGGWC5HZS49DGM: the daemon stops a quiet session while
    /// no follower is on it. A later follow gets the line of the stop in
    /// its place, and the page with the line shows it one time.
    #[tokio::test]
    async fn a_line_of_the_daemon_with_no_follower_comes_to_a_later_follow() {
        let quiet = Duration::from_millis(300);
        let here = Here::with_quiet(Fake::default().with_image(IMAGE), quiet).await;
        let (client, name) = here
            .started(here.start("riff-issue-12-1a2b3c4d", "issue-12"))
            .await;
        drop(client);
        let socket = session_dir(&here.dir, &name);
        let (mut relay, _) = Relay::connect(&socket, 1, false).await;
        relay.event(1, TURN[0]).await;
        relay.event(2, TURN[2]).await;
        until_no_session(&here.dir).await;
        let stop = text::daemon_quiet(&name, quiet);
        let ended = Ended {
            code: None,
            failed: true,
        };

        // The host: riff daemon events NAME.
        let mut follow = Client::connect(&here.dir).await.unwrap();
        follow
            .ask(Ask::Follow {
                name: name.clone(),
                after: 0,
            })
            .await
            .unwrap();
        let (said, end) = to_the_end(&mut follow).await;
        assert_eq!(events(&said).len(), 2);
        assert_eq!(said.last(), Some(&Say::Line { text: stop.clone() }));
        assert_eq!(end, Some(Say::Ended(ended)));

        // Another host: the line shows on the page after the event 2.
        let hold = Duration::from_millis(200);
        let page = remote::page(&here.dir, &name, (2, 0), hold).await.unwrap();
        let end_line = text::daemon_session_ends(&name, None);
        assert_eq!(page.lines, [stop, end_line.clone()]);
        assert_eq!((page.last, page.notes, page.end), (2, 1, Some(true)));
        let again = remote::page(&here.dir, &name, (2, 1), hold).await.unwrap();
        assert_eq!(again.lines, [end_line]);
    }

    /// 01M57GCZVJAHAMPEYY1T6GA48P: after the keep, the daemon owns no
    /// such session.
    #[tokio::test]
    async fn the_daemon_forgets_the_end_of_a_session_after_the_keep() {
        let keep = Duration::from_millis(300);
        let fake = Fake::default().with_image(IMAGE);
        let here = Here::with_keep_end(fake, (QUIET_LIMIT, keep), None).await;
        let (client, name) = here
            .started(here.start("riff-issue-12-1a2b3c4d", "issue-12"))
            .await;
        drop(client);
        let socket = session_dir(&here.dir, &name);
        let (mut relay, _) = Relay::connect(&socket, 1, false).await;
        relay.event(1, TURN[0]).await;
        relay.exit(2, 0).await;
        until_no_session(&here.dir).await;

        let hold = Duration::from_millis(100);
        let kept = remote::page(&here.dir, &name, (0, 0), hold).await.unwrap();
        assert_eq!(kept.end, Some(false));
        tokio::time::sleep(keep).await;
        let none = remote::page(&here.dir, &name, (0, 0), hold).await;
        assert_eq!(
            none.unwrap_err().to_string(),
            text::daemon_no_session(&name)
        );
    }

    /// A riff-server for the tests of the refusals of auto mode, and a
    /// reader of its thread `denials`.
    async fn denials_server() -> (String, riff_client::api::Api, SessionUri) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, riff_server::router()).await.unwrap();
        });
        let server = format!("http://{addr}");
        let api = riff_client::api::Api::new(&server);
        let reader: SessionUri = "riff://ann@heron/acme/app?session=r1".parse().unwrap();
        api.register(&reader).await.unwrap();
        (server, api, reader)
    }

    /// Gives the denials of `kept` to the session `name` through its
    /// socket, as `riff relay denied --send` does, and gives the bodies
    /// of the thread `denials`: none when the thread is missing.
    async fn send_denials_of(
        here: &Here,
        name: &str,
        api: &riff_client::api::Api,
        reader: &SessionUri,
    ) -> Vec<String> {
        let queue_dir = here.root.path().join("claude-of-the-session");
        let queue = crate::denied::Queue::in_dir(&queue_dir);
        let input: crate::denied::Input = serde_json::from_value(serde_json::json!({
            "tool_name": "Bash",
            "tool_input": {"command": "GH_TOKEN=gho_secret1 git push origin main"},
            "reason": "[Git Push to Default Branch]",
        }))
        .unwrap();
        let scrub = Scrub::new(["gho_secret1".to_owned()]);
        queue
            .keep(&[crate::denied::Denial::of(&input, &scrub, false, 5)])
            .unwrap();
        let socket = session_dir(&here.dir, name).join(SOCKET);
        crate::session_relay::send_denials(&socket, &queue)
            .await
            .unwrap();
        assert!(queue.take().is_empty(), "the daemon posted each denial");
        api.read(reader, &crate::denied::thread(), true)
            .await
            .unwrap_or_default()
            .into_iter()
            .map(|m| m.message.body)
            .collect()
    }

    /// 01M57XY3Q6HEYQG27FE0CEQ7HB, 01M57XY3SEG8HCXPZFBVATQ1W2,
    /// 01M57XY405BSXEH3K3Z977RWAW: a refusal in a container session makes
    /// one record in the thread `denials`, with the claim of its item and
    /// no secret. The session is no member of the thread after it.
    #[tokio::test]
    async fn a_refusal_in_a_container_session_makes_one_record() {
        let (server, api, reader) = denials_server().await;
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let mut start = here.start("riff-issue-12-1a2b3c4d", "issue-12");
        start.server = server;
        api.register(&start.me).await.unwrap();
        let me = start.me.clone();
        let (client, name) = here.started(start).await;
        drop(client);

        let bodies = send_denials_of(&here, &name, &api, &reader).await;
        assert_eq!(
            bodies,
            [
                "denied reason=git-push-to-default-branch tool=Bash head=\"git push\" \
                 role=container user=mike host=thelio repo=como-technologies/riff \
                 session=riff-iss claim=issue-12: GH_TOKEN=[secret] git push origin main"
            ]
        );
        let threads = api.threads(&me).await.unwrap();
        let denials = threads
            .iter()
            .find(|t| t.thread.to_string() == crate::denied::THREAD);
        assert!(
            denials.is_none_or(|t| t.members.iter().all(|m| m.who() != me.who())),
            "{threads:?}"
        );
    }

    /// 01M57XY3Q6HEYQG27FE0CEQ7HB: a refusal in a container session that
    /// left the riff makes no record, and the relay keeps none.
    #[tokio::test]
    async fn a_refusal_in_a_container_session_that_left_makes_no_record() {
        let (server, api, reader) = denials_server().await;
        let marks = tempfile::tempdir().unwrap();
        let world: Arc<dyn World> = Arc::new(Server::default().with_marks(marks.path()));
        let fake = Fake::default().with_image(IMAGE);
        let here = Here::with_world(fake, QUIET_LIMIT, Some(world)).await;
        let mut start = here.start("riff-issue-12-1a2b3c4d", "issue-12");
        start.server = server;
        api.register(&start.me).await.unwrap();
        riff_client::marks::leave(marks.path(), &start.session).unwrap();
        let (client, name) = here.started(start).await;
        drop(client);

        let bodies = send_denials_of(&here, &name, &api, &reader).await;
        assert!(bodies.is_empty(), "{bodies:?}");
    }

    /// 01M57XY3Q6HEYQG27FE0CEQ7HB: a refusal in the lead makes one record
    /// with the role lead and no claim.
    #[tokio::test]
    async fn a_refusal_in_the_lead_makes_one_record() {
        let (server, api, reader) = denials_server().await;
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let mut start = here.start("riff-lead-o-r", "lead");
        start.terminal = true;
        start.server = server;
        api.register(&start.me).await.unwrap();
        let (client, name) = here.started(start).await;
        drop(client);

        let bodies = send_denials_of(&here, &name, &api, &reader).await;
        assert_eq!(bodies.len(), 1, "{bodies:?}");
        let record = crate::denied::Record::parse(&bodies[0], 0).unwrap();
        assert_eq!(record.tag("role"), "lead");
        assert_eq!(record.tag("claim"), "-");
    }

    /// The block of the session `me` on riff-server, as `who` shows it.
    async fn block_of(api: &riff_client::api::Api, reader: &SessionUri, me: &SessionUri) -> bool {
        let who = api.roster(reader, false).await.unwrap();
        let row = who.sessions.iter().find(|s| s.uri.who() == me.who());
        row.expect("the session is in who").blocked.is_some()
    }

    /// 01M5GVQQ8NK3RD9CM3VTGXEHZQ, 01M48VDWPDYRPEAXHR1MYDN1M7: the
    /// prompt hook of the lead ends its block, and `who` no longer shows
    /// it as blocked.
    #[tokio::test]
    async fn a_prompt_in_the_lead_ends_its_block() {
        let (server, api, reader) = denials_server().await;
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let mut start = here.start("riff-lead-o-r", "lead");
        start.terminal = true;
        start.server = server;
        api.register(&start.me).await.unwrap();
        let me = start.me.clone();
        let (client, name) = here.started(start).await;
        drop(client);
        api.blocked(&me, "run riff admin add ada@gmail.com")
            .await
            .unwrap();
        assert!(block_of(&api, &reader, &me).await, "the block holds");

        let socket = session_dir(&here.dir, &name).join(SOCKET);
        crate::session_relay::prompt(&socket).await.unwrap();
        assert!(!block_of(&api, &reader, &me).await, "the prompt ended it");
    }

    /// 01M5GVQQ8NK3RD9CM3VTGXEHZQ: a prompt in a worker is a wake of the
    /// daemon, and ends no block.
    #[tokio::test]
    async fn a_prompt_in_a_worker_ends_no_block() {
        let (server, api, reader) = denials_server().await;
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let mut start = here.start("riff-issue-12-1a2b3c4d", "issue-12");
        start.server = server;
        api.register(&start.me).await.unwrap();
        let me = start.me.clone();
        let (client, name) = here.started(start).await;
        drop(client);
        api.blocked(&me, "which of two designs?").await.unwrap();

        let socket = session_dir(&here.dir, &name).join(SOCKET);
        crate::session_relay::prompt(&socket).await.unwrap();
        assert!(block_of(&api, &reader, &me).await, "the block holds");
    }
    /// 01M5RGCW5NCKQYA61RM63914TX: a session registers a watch through
    /// its socket, for the repository of the session, and each session
    /// may (a watch only wakes the lead).
    #[tokio::test]
    async fn a_session_registers_a_watch_through_its_socket() {
        use crate::watches::{Op, Registered, Watches};
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let wave = Wave {
            repo: "como-technologies/riff".into(),
            main: here.root.path().to_owned(),
            server: "http://127.0.0.1:1".into(),
            host: "thelio".into(),
        };
        crate::wave::write_waves(&here.dir, &BTreeMap::from([(wave.repo.clone(), wave)])).unwrap();
        let start = here.start("riff-issue-12-1a2b3c4d", "issue-12");
        let (_client, name) = here.started(start).await;
        let socket = session_dir(&here.dir, &name).join(SOCKET);

        let op = Op::Deploy {
            tag: "v1.2.3".into(),
            stale: None,
        };
        let call = ServerCall::Watch { op: op.clone() };
        let reply = crate::session_relay::ask_server(&socket, &call)
            .await
            .unwrap();
        assert_eq!(
            serde_json::from_value::<Registered>(reply).unwrap(),
            Registered::New
        );
        let reply = crate::session_relay::ask_server(&socket, &call)
            .await
            .unwrap();
        assert_eq!(
            serde_json::from_value::<Registered>(reply).unwrap(),
            Registered::Kept
        );

        let all = Watches::new(&here.dir).read().unwrap();
        assert_eq!(all.len(), 1);
        assert_eq!(
            (all[0].repo.as_str(), &all[0].op),
            ("como-technologies/riff", &op)
        );
    }

    /// A session of a repository that the daemon does not serve gets the
    /// fault, and no watch registers.
    #[tokio::test]
    async fn a_watch_for_a_repository_that_the_daemon_does_not_serve_is_refused() {
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let start = here.start("riff-issue-12-1a2b3c4d", "issue-12");
        let (_client, name) = here.started(start).await;
        let socket = session_dir(&here.dir, &name).join(SOCKET);
        let call = ServerCall::Watch {
            op: crate::watches::Op::Wave,
        };
        let error = crate::session_relay::ask_server(&socket, &call)
            .await
            .unwrap_err();
        assert!(format!("{error:#}").contains("does not serve"), "{error:#}");
        assert!(
            crate::watches::Watches::new(&here.dir)
                .read()
                .unwrap()
                .is_empty()
        );
    }
    /// 01M5RGCW5NCKQYA61RM63914TX: the status of the daemon lists the
    /// watches of the operations, and not the watch of a wave: a wave has
    /// its line in `Waves:`.
    #[tokio::test]
    async fn the_status_lists_the_watches_but_not_the_watch_of_a_wave() {
        use crate::watches::{Op, Watches};
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let wave = Wave {
            repo: "o/r".into(),
            main: here.root.path().to_owned(),
            server: "http://127.0.0.1:1".into(),
            host: "thelio".into(),
        };
        crate::wave::write_waves(&here.dir, &BTreeMap::from([(wave.repo.clone(), wave)])).unwrap();
        assert!(here.daemon.status().await.watches.is_empty());
        let watches = Watches::new(&here.dir);
        watches.register("o/r", Op::Wave, 5).unwrap();
        let deploy = Op::Deploy {
            tag: "v1.2.3".into(),
            stale: None,
        };
        watches.register("o/r", deploy, 7).unwrap();
        let shown = here.daemon.status().await.watches;
        assert_eq!(
            shown,
            [WatchShown {
                repo: "o/r".into(),
                what: "the deploy of v1.2.3".into(),
                since_ms: 7,
                release: None,
            }]
        );
        let text = text::daemon_status(&here.daemon.status().await, 60_007);
        assert!(
            text.contains("Watches:\n  o/r  the deploy of v1.2.3, for 1m\n"),
            "{text}"
        );
        assert!(here.daemon.status().await.complete.is_empty());

        // 01M75N6YNHQQHGS0VGKTKSNJTR: the complete wave that the watch of
        // the wave saw goes into the status, and from there into the facts
        // of the host.
        let complete = riff_client::daemons::Complete {
            repo: "o/r".into(),
            wave: 41,
            waits: Some(riff_client::daemons::CutWaits::MainRuns),
        };
        let mut all = watches.read().unwrap();
        all.iter_mut()
            .find(|w| w.op == Op::Wave)
            .unwrap()
            .seen
            .complete = Some(complete.clone());
        let file = here.dir.join(crate::watches::FILE);
        std::fs::write(&file, serde_json::to_vec(&all).unwrap()).unwrap();
        let status = here.daemon.status().await;
        assert_eq!(status.complete, std::slice::from_ref(&complete));
        assert_eq!(status.watches.len(), 1, "{:?}", status.watches);
        assert_eq!(facts::of_status(&status).complete, [complete]);
        assert!(status.releases.is_empty());

        // 01M75R6FPVZA3JA5C48PQ26A85: the release that the watch of the wave
        // read at its step goes into the status, and from there into the
        // facts of the host, with the release of each other watch.
        let release = riff_client::daemons::Release {
            repo: "o/r".into(),
            tag: "v1.2.3".into(),
            step: riff_client::daemons::ReleaseStep::TestRuns,
        };
        let mut all = watches.read().unwrap();
        all.iter_mut()
            .find(|w| w.op == Op::Wave)
            .unwrap()
            .seen
            .release = Some(crate::watches::ReleaseRead {
            issue: "Release v1.2.3".into(),
            at_ms: 9,
            release: Some(release.clone()),
        });
        std::fs::write(&file, serde_json::to_vec(&all).unwrap()).unwrap();
        let status = here.daemon.status().await;
        assert_eq!(status.releases, std::slice::from_ref(&release));
        assert_eq!(status.watches.len(), 1, "{:?}", status.watches);
        assert_eq!(facts::of_status(&status).releases, [release]);
    }

    /// 01M6GYN0CSFRBSHGE5CEBHDVZH (#1549): the status of the daemon has the
    /// calls of `gh` of the last hour, and `riff daemon status` shows them
    /// with the points that GitHub says are left. A `gh` of the daemon
    /// counts its calls in the count of the process.
    #[tokio::test]
    async fn the_status_shows_the_calls_of_gh_of_the_last_hour() {
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let dir = tempfile::tempdir().unwrap();
        let reply = r#"{"data":{"rateLimit":{"cost":1,"remaining":4300,"resetAt":"2026-11-03T15:00:00Z"},"repository":{}}}"#;
        let gh = isolated::write_program(
            dir.path().join("gh"),
            format!("#!/bin/sh\necho '{reply}'\n"),
        );
        crate::pr::Gh::at(gh)
            .by("unit-test")
            .with_calls(crate::ghcalls::Calls::global().clone())
            .run(&["api", "graphql", "-f", "query=x"], None)
            .unwrap();

        let status = here.daemon.status().await;
        let row = status
            .github
            .rows
            .iter()
            .find(|r| r.caller == "unit-test")
            .expect("the call is in the status");
        assert_eq!(
            (row.kind.as_str(), row.calls, row.points),
            ("api graphql", 1, 1)
        );
        assert!(status.github.left.is_some());
        let text = text::daemon_status(&status, now_ms());
        assert!(text.contains("GitHub, last hour: "), "{text}");
        assert!(text.contains("unit-test  api graphql"), "{text}");
        assert!(text.contains("GraphQL points left: "), "{text}");
    }

    /// 01M6JGF6Z6Y8FP86Q9VAS3NPZ7 (#1582): a process in a container sends
    /// its calls of `gh` on the socket of its session. The daemon cleans
    /// them and adds them to the tally, and the status shows them with the
    /// calls of the daemon. A caller that riff does not know is a session.
    #[tokio::test]
    async fn a_session_sends_its_calls_of_gh_and_the_status_shows_them() {
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let (_client, name) = here
            .started(here.start("riff-issue-12-1a2b3c4d", "issue-12"))
            .await;
        let call = |caller: &str, kind: &str, points| ghcalls::Record {
            caller: caller.into(),
            kind: kind.into(),
            points,
            pid: 7,
        };
        let mut calls = vec![
            call("pr wait", "pr view", 1),
            call("pr wait", "pr view", 1),
            call("a name of my own", "api graphql", 1_000_000),
            call("session", "pr\nlist", 2),
        ];
        // Past the most of one send: dropped.
        calls.extend((0..200).map(|_| call("session", "issue view", 1)));
        let ask = SessionAsk::GhCalls {
            protocol: PROTOCOL,
            calls,
        };
        let conn = connect_in(&session_dir(&here.dir, &name), SOCKET)
            .await
            .unwrap();
        let (read, mut write) = conn.into_split();
        write
            .write_all(format!("{}\n", serde_json::to_string(&ask).unwrap()).as_bytes())
            .await
            .unwrap();
        let line = BufReader::new(read).lines().next_line().await.unwrap();
        assert_eq!(
            serde_json::from_str::<Say>(&line.unwrap()).unwrap(),
            Say::Done
        );

        let status = here.daemon.status().await;
        let rows: Vec<(&str, &str, u32, u32)> = status
            .github
            .rows
            .iter()
            .filter(|r| r.caller == "pr wait" || r.caller == "session")
            .map(|r| (r.caller.as_str(), r.kind.as_str(), r.calls, r.points))
            .collect();
        assert!(rows.contains(&("pr wait", "pr view", 2, 2)), "{rows:?}");
        // The unknown name is a session, and the points are cut to 100.
        assert!(
            rows.contains(&("session", "api graphql", 1, 100)),
            "{rows:?}"
        );
        assert!(rows.contains(&("session", "pr list", 1, 2)), "{rows:?}");
        // 4 calls, and 60 of the 200: the send has at most 64.
        let total: u32 = rows.iter().map(|r| r.2).sum();
        assert_eq!(
            total,
            u32::try_from(ghcalls::MAX_RECORDS).unwrap(),
            "{rows:?}"
        );
        let shown = text::daemon_status(&status, now_ms());
        let line = shown
            .lines()
            .find(|l| l.contains("pr wait"))
            .expect("a row");
        assert!(
            line.contains("pr view") && line.ends_with("2 points"),
            "{shown}"
        );
    }

    /// 01M6QBXNMEBANX439DF7J1PQ3S, 01M6QBXNTMH7B2SNXBHAFKCN81 (#1610): the
    /// daemon answers `riff ps` with the riff processes of the host and,
    /// for each session container, its kind and its processes with the PID
    /// in the container. A process shows the calls of `gh` that it made: a
    /// process in a container sends its PID with its calls on the socket of
    /// its session, and a process on the host writes the tally.
    #[tokio::test(flavor = "multi_thread")]
    async fn the_daemon_answers_riff_ps_with_the_processes_and_their_calls() {
        use crate::ps::{Kind, Proc};
        let proc = |pid, ppid, secs, args: &str| Proc {
            pid,
            ppid,
            secs,
            args: args.into(),
            ..Proc::default()
        };
        let work = "riff-issue-12-1a2b3c4d";
        let verify = "riff-verify-issue-12-2b3c4d5e";
        let fake = Fake::default()
            .with_image(IMAGE)
            .with_processes(
                work,
                vec![
                    proc(1, 0, 600, "/opt/riff/riff relay -- claude -p"),
                    proc(14, 1, 30, "riff pr wait"),
                ],
            )
            .with_processes(
                verify,
                vec![proc(1, 0, 60, "/opt/riff/riff relay -- claude -p")],
            );
        let here = Here::new(fake).await;
        let (_work, work_name) = here.started(here.start(work, "issue-12")).await;
        let (_verify, verify_name) = here.started(here.start(verify, "verify-issue-12")).await;
        let mut lead = here.start("riff-lead-o-r", "lead");
        lead.terminal = true;
        let (_lead, lead_name) = here.started(lead).await;

        // `riff pr wait` in the work container (PID 14) made 2 calls.
        let call = |pid| ghcalls::Record {
            caller: "pr wait".into(),
            kind: "pr view".into(),
            points: 1,
            pid,
        };
        let ask = SessionAsk::GhCalls {
            protocol: PROTOCOL,
            calls: vec![call(14), call(14), call(1)],
        };
        let conn = connect_in(&session_dir(&here.dir, &work_name), SOCKET)
            .await
            .unwrap();
        let (read, mut write) = conn.into_split();
        write
            .write_all(format!("{}\n", serde_json::to_string(&ask).unwrap()).as_bytes())
            .await
            .unwrap();
        BufReader::new(read).lines().next_line().await.unwrap();
        // `riff wave list` on the host (PID 3002) made 1 call.
        let now = now_ms();
        let host_call = ghcalls::Record {
            caller: "waves".into(),
            kind: "issue list".into(),
            points: 2,
            pid: 3002,
        };
        ghcalls::Tally::in_folder(&here.dir).record_all(now, vec![host_call]);

        // The host: the daemon, and `watch` with its `riff wave list`.
        let me = std::process::id();
        let process = |(pid, ppid), name: &str, args: &str, secs| crate::platform::Process {
            pid,
            ppid,
            secs,
            name: name.into(),
            args: args.split(' ').map(String::from).collect(),
            ..crate::platform::Process::default()
        };
        let all = vec![
            process((me, 1), "riff", "riff daemon", 900),
            process((3001, 900), "watch", "watch -n 5 riff wave list", 500),
            process((3002, 3001), "riff", "riff wave list", 10),
            process((900, 1), "bash", "bash", 800),
        ];
        let ps = here.daemon.ps_of(move || all).await;

        assert_eq!(ps.daemon, me);
        // In the order of the PIDs. `bash` is no riff process and has no riff
        // child.
        let mut host: Vec<(u32, u32, &str)> = ps
            .host
            .iter()
            .map(|p| (p.pid, p.ppid, p.args.as_str()))
            .collect();
        let mut expected = vec![
            (me, 1, "riff daemon"),
            (3001, 900, "watch -n 5 riff wave list"),
            (3002, 3001, "riff wave list"),
        ];
        host.sort_unstable();
        expected.sort_unstable();
        assert_eq!(host, expected);
        let wave = ps.host.iter().find(|p| p.pid == 3002).unwrap();
        assert_eq!((wave.calls, wave.points), (1, 2));
        let names: Vec<(&str, Kind)> = ps
            .containers
            .iter()
            .map(|c| (c.name.as_str(), c.kind))
            .collect();
        assert_eq!(
            names,
            [
                (work, Kind::Work),
                ("riff-lead-o-r", Kind::Lead),
                (verify, Kind::Verify)
            ]
        );
        let container = &ps.containers[0];
        assert_eq!(container.session, format!("{work}-session"));
        let counts: Vec<(u32, u32, u32)> = container
            .procs
            .iter()
            .map(|p| (p.pid, p.calls, p.points))
            .collect();
        // The PID in the container: 14 made 2 calls, and 1 made 1.
        assert_eq!(counts, [(1, 1, 1), (14, 2, 2)]);
        // The verify container has the same PIDs, and none of those calls.
        assert!(ps.containers[2].procs.iter().all(|p| p.calls == 0));

        // The lead reads the answer on its socket, and a worker may not.
        let lead = crate::reach::Reach::daemon_ps(
            &session_dir(&here.dir, &lead_name).join(SOCKET),
            STATUS_WAIT,
        )
        .await
        .unwrap();
        assert_eq!(lead.daemon, me);
        assert_eq!(lead.containers.len(), 3);
        let refused = crate::reach::Reach::daemon_ps(
            &session_dir(&here.dir, &verify_name).join(SOCKET),
            STATUS_WAIT,
        )
        .await
        .unwrap_err();
        assert_eq!(refused.to_string(), text::DAEMON_PS_ONLY_LEAD);
    }

    /// 01M6QBXNMEBANX439DF7J1PQ3S (#1610): a container whose list of
    /// processes does not come in time shows why, and the other containers
    /// show.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_container_that_gives_no_list_does_not_stop_riff_ps() {
        let hung = "riff-issue-12-1a2b3c4d";
        let fake = Fake::default().with_image(IMAGE).with_hung_processes(hung);
        let here = Here::new(fake).await;
        let (_a, _) = here.started(here.start(hung, "issue-12")).await;
        let (_b, _) = here
            .started(here.start("riff-issue-13-2b3c4d5e", "issue-13"))
            .await;
        let ps = here
            .daemon
            .ps_within(Vec::new, Duration::from_millis(50))
            .await;
        assert_eq!(ps.containers.len(), 2);
        assert_eq!(
            ps.containers[0].error.as_deref(),
            Some("the runtime gave no answer in 0 s")
        );
        assert!(ps.containers[0].procs.is_empty());
        assert_eq!(ps.containers[1].error, None);
        assert_eq!(ps.containers[1].procs[0].args, "riff relay");
    }

    /// 01M6QBXNMEBANX439DF7J1PQ3S (#1610): the control socket answers
    /// [`Ask::Ps`] with the containers that run, and a session that the
    /// runtime lists gets `riff relay` only.
    #[tokio::test(flavor = "multi_thread")]
    async fn riff_ps_asks_the_control_socket() {
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let none = ps(&here.dir).await.unwrap();
        assert!(none.containers.is_empty(), "{none:?}");
        let (_client, name) = here
            .started(here.start("riff-issue-12-1a2b3c4d", "issue-12"))
            .await;
        let shown = ps(&here.dir).await.unwrap();
        assert_eq!(shown.containers.len(), 1);
        assert_eq!(shown.containers[0].name, name);
        assert_eq!(shown.containers[0].procs[0].args, "riff relay");
    }

    /// 01M6JGF6Z6Y8FP86Q9VAS3NPZ7, 01M6JGF755TSQKWJBBZNEAW1GP (#1582): a
    /// call of `gh` that `riff top` and `riff pr wait` wrote to the folder
    /// of the daemon is in the status, with the calls of the daemon, and the
    /// other line shows the points of the counter that no riff process used.
    #[tokio::test]
    async fn the_status_adds_the_tally_of_the_other_processes_and_shows_the_other_points() {
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let tally = ghcalls::Tally::in_folder(&here.dir);
        let now = now_ms();
        tally.record_at(now - 60_000, "top", "pr list", 2);
        tally.record_at(now - 30_000, "pr wait", "pr view", 1);
        // A counter that started 20 minutes ago: it used 400 points.
        let reset = chrono::DateTime::from_timestamp_millis(now + 40 * 60_000)
            .unwrap()
            .to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        ghcalls::Calls::global().keep_left(ghcalls::Left {
            remaining: ghcalls::GRAPHQL_LIMIT - 400,
            reset_at: reset,
            read_ms: now,
            limit: ghcalls::GRAPHQL_LIMIT,
        });
        let status = here.daemon.status().await;
        let rows = &status.github.rows;
        for (caller, kind) in [("top", "pr list"), ("pr wait", "pr view")] {
            assert!(
                rows.iter().any(|r| r.caller == caller && r.kind == kind),
                "{caller}: {rows:?}"
            );
        }
        let other = status.github.other.expect("the other line");
        assert_eq!(other.used, 400);
        // riff counted at least the 3 points of the two processes.
        assert!(other.counted >= 3 && other.points <= 397, "{other:?}");
        let shown = text::daemon_status(&status, now_ms());
        assert!(shown.contains("Other callers: "), "{shown}");
        assert!(
            shown.contains("the counter used 400, and riff counted "),
            "{shown}"
        );
    }

    /// 01M5TKPG5WZ1T58FNAMZNP6CJ5: the status gives the short digest of the
    /// image that the container of each session runs, as the runtime says
    /// it. The facts carry it, and `riff who --long` shows it. A container
    /// that the runtime cannot say shows `image ?`.
    #[tokio::test]
    async fn the_status_gives_the_digest_of_the_image_of_each_session_container() {
        let old = format!("sha256:{}", "a1b2c3d4e5f6a7b8".repeat(4));
        let new = format!("sha256:{}", "0123456789abcdef".repeat(4));
        let fake = Fake::default()
            .with_image(IMAGE)
            .with_digest("riff-issue-1-aaaaaaaa", &old)
            .with_digest("riff-issue-2-bbbbbbbb", &new);
        let here = Here::new(fake).await;
        let mut clients = Vec::new();
        for (name, item) in [
            ("riff-issue-1-aaaaaaaa", "issue-1"),
            ("riff-issue-2-bbbbbbbb", "issue-2"),
            ("riff-issue-3-cccccccc", "issue-3"),
        ] {
            clients.push(here.started(here.start(name, item)).await);
        }

        let status = here.daemon.status().await;
        let digest = |name: &str| {
            let live = status.sessions.iter().find(|l| l.name == name);
            live.unwrap().digest.clone()
        };
        assert_eq!(digest("riff-issue-1-aaaaaaaa"), "a1b2c3d4e5f6");
        assert_eq!(digest("riff-issue-2-bbbbbbbb"), "0123456789ab");
        assert_eq!(digest("riff-issue-3-cccccccc"), "");

        let facts = facts::of_status(&status);
        let mut info: riff_core::wire::SessionInfo = serde_json::from_value(serde_json::json!({
            "uri": "riff://mike@thelio/o/r?session=d1", "live": true,
        }))
        .unwrap();
        info.machine = Some(riff_core::wire::MachineInfo {
            numbers: facts.line(),
            age_secs: 5,
        });
        let long = crate::view::hosts(&[info.clone()], true);
        let long = anstream::adapter::strip_str(&long).to_string();
        for line in [
            "riff-issue-1-aaaaaaaa  issue-1  works  image a1b2c3d4e5f6",
            "riff-issue-2-bbbbbbbb  issue-2  works  image 0123456789ab",
            "riff-issue-3-cccccccc  issue-3  works  image ?",
        ] {
            assert!(long.contains(line), "{line}\n{long}");
        }
        // Without --long, no digest.
        let short = crate::view::hosts(&[info], false);
        assert!(!short.contains("a1b2c3d4e5f6"), "{short}");
    }
    /// 01M6WPMNXN1BSBEH74TG5DDRTF, 01M6WPMP035A93SM6SAJGS6MTC: a session
    /// with a token of an App gets the folder of its token with no write,
    /// and `GH_CONFIG_DIR`. Its container has no `GH_TOKEN`. Its git
    /// identity is the name and the email of the bot
    /// (01M6Y6B8VBM3TKC3YHZKSA4PFZ). The daemon writes a new token 10
    /// minutes before the end of the old one, and at the end of the session
    /// it revokes the token and removes the folder.
    #[tokio::test]
    async fn a_session_gets_the_file_of_its_token_a_new_token_before_the_end_and_a_revoke() {
        // The first token ends in 10 minutes and 2 seconds: the daemon asks
        // for the next one 2 seconds after the start.
        let server = Arc::new(Server::with_github(|n| {
            Ok(match n {
                0 => app_token("ghs_first", gh_token::RENEW_BEFORE + Duration::from_secs(2)),
                _ => app_token("ghs_second", Duration::from_secs(3600)),
            })
        }));
        let world: Arc<dyn World> = server.clone();
        let here =
            Here::with_world(Fake::default().with_image(IMAGE), QUIET_LIMIT, Some(world)).await;
        let start = here.start_asking("riff-issue-12-1a2b3c4d", "issue-12");
        let folder = start.folder.clone();
        let (mut client, name) = here.started(start).await;
        until(|| here.fake.spec(&name).is_some()).await;

        let dir = gh_token::dir(&folder);
        let hosts = dir.join(gh_token::HOSTS);
        let spec = here.fake.spec(&name).unwrap();
        assert!(spec.binds.contains(&Bind {
            source: Source::Path(dir.clone()),
            target: dir.clone(),
            write: false,
        }));
        let config = Env::Value("GH_CONFIG_DIR".into(), dir.to_string_lossy().into_owned());
        assert!(spec.env.contains(&config), "{:?}", spec.env);
        let named = |e: &Env| matches!(e, Env::Host(n) | Env::Value(n, _) if n == "GH_TOKEN");
        assert!(!spec.env.iter().any(named), "{:?}", spec.env);
        assert!(here.fake.values(&name).iter().all(|(n, _)| n != "GH_TOKEN"));
        // Each commit has the bot of the App as its author: its name
        // (01M6Y6B8VBM3TKC3YHZKSA4PFZ) and its email
        // (01M6WZ2C8JXEA888XYMRXTS17V).
        assert_eq!(
            git_setting(&spec.env, "user.name").as_deref(),
            Some("riff-acme[bot]")
        );
        assert_eq!(
            git_setting(&spec.env, "user.email").as_deref(),
            Some("1101+riff-acme[bot]@users.noreply.github.com")
        );
        let text = std::fs::read_to_string(&hosts).unwrap();
        assert!(text.contains("oauth_token: ghs_first\n"), "{text}");
        assert!(text.contains("user: \"riff-acme[bot]\"\n"), "{text}");
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&hosts).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        // The record knows the bot and the end, and no token.
        let saved = std::fs::read_to_string(record_path(&here.dir, &name)).unwrap();
        assert!(
            saved.contains("riff-acme[bot]") && !saved.contains("ghs_"),
            "{saved}"
        );
        // `riff whoami` in the session shows the bot, the role and the
        // rights of its token, and no token (01M6WPMWYSW98MQYQCCJ54ZX04).
        let socket = session_dir(&here.dir, &name).join(SOCKET);
        let reply = crate::session_relay::ask_server(&socket, &ServerCall::Whoami)
            .await
            .unwrap();
        assert!(!reply.to_string().contains("ghs_"), "{reply}");
        let facts: crate::reach::WhoamiFacts = serde_json::from_value(reply).unwrap();
        let Some(gh_token::ActsAs::Bot {
            bot, role, rights, ..
        }) = facts.github
        else {
            panic!("{:?}", facts.github);
        };
        assert_eq!(bot, "riff-acme[bot]");
        assert_eq!(role, riff_core::wire::GitHubRole::Worker);
        assert_eq!(rights["contents"], "write");

        // 10 minutes before the end: a new token in the same file.
        let renewed = || {
            std::fs::read_to_string(&hosts)
                .is_ok_and(|text| text.contains("oauth_token: ghs_second\n"))
        };
        for _ in 0..1000 {
            if renewed() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert!(renewed(), "no new token in 10 s");
        assert_eq!(server.asks(), 2);
        assert!(server.revoked().is_empty());

        // The end of the session revokes the token, and the folder goes.
        let socket = session_dir(&here.dir, &name);
        let (mut relay, _) = Relay::connect(&socket, 1, false).await;
        relay.exit(1, 0).await;
        let (_, end) = to_the_end(&mut client).await;
        assert!(matches!(end, Some(Say::Ended(_))), "{end:?}");
        until(|| !server.revoked().is_empty()).await;
        assert_eq!(
            server.revoked(),
            [("como-technologies/riff".to_owned(), "ghs_second".to_owned())]
        );
        assert!(!dir.exists());
    }

    /// 01M6WZ2CG9DFB45E3BQCGQQYNY: a session asks the daemon on its socket
    /// for its person on GitHub, for the line `Co-authored-by:` of `riff pr
    /// open`. The daemon reads it with the `gh` of the person on the host.
    #[tokio::test]
    async fn the_daemon_reads_the_person_of_a_session_on_github_with_the_gh_of_the_host() {
        let dir = tempfile::tempdir().unwrap();
        let reply = r#"{"login":"mike","id":7,"name":"Mike Sandman","plan":{}}"#;
        let gh = isolated::write_program(
            dir.path().join("gh"),
            format!(
                "#!/bin/sh\necho \"$*\" >> \"$(dirname \"$0\")/asked\"\n\
                 [ \"$*\" = 'api user' ] && echo '{reply}'\n"
            ),
        );
        let world: Arc<dyn World> = Arc::new(Server::with_gh(crate::pr::Gh::at(gh)));
        let here =
            Here::with_world(Fake::default().with_image(IMAGE), QUIET_LIMIT, Some(world)).await;
        let (_client, name) = here
            .started(here.start("riff-issue-12-1a2b3c4d", "issue-12"))
            .await;
        let socket = session_dir(&here.dir, &name).join(SOCKET);
        let reply = crate::session_relay::ask_server(&socket, &ServerCall::Person)
            .await
            .unwrap();
        let person: crate::pr::GitHubUser = serde_json::from_value(reply).unwrap();
        assert_eq!(
            person,
            crate::pr::GitHubUser {
                login: "mike".into(),
                id: 7,
                name: Some("Mike Sandman".into()),
            }
        );
        let asked = std::fs::read_to_string(dir.path().join("asked")).unwrap();
        assert_eq!(asked, "api user\n");
    }

    /// The why of riff-server for a repository with no installation of the
    /// Apps, with the prompt for `claude` on the host, in the tests.
    fn no_app() -> String {
        text::gh_repair(
            "como-technologies/riff",
            "riff-como-technologies is not installed on como-technologies/riff: riff github \
             install como-technologies",
        )
    }

    /// 01M6Z87A04EXTT1FFJSJ1EM6TB, 01M6Z87JTXW0Y99X08VHA2SSSR: with no token
    /// of an App, no worker and no verify starts, and the reason shows with
    /// the fix and the prompt for `claude` on the host. The lead starts with
    /// no `GH_TOKEN` and no `FOLDER/gh/hosts.yml`, and hears the fix: `riff
    /// lead start` prints it, and its first prompt ends with it. `riff
    /// daemon status` names both.
    #[tokio::test]
    async fn with_no_token_of_an_app_no_worker_starts_and_the_lead_starts_with_no_token() {
        let why = no_app();
        let given = why.clone();
        let server = Arc::new(Server::with_github(move |_| {
            Ok(gh_token::Grant::none(&given))
        }));
        let world: Arc<dyn World> = server.clone();
        let here =
            Here::with_world(Fake::default().with_image(IMAGE), QUIET_LIMIT, Some(world)).await;
        let repo = "como-technologies/riff";
        for (name, item) in [
            ("riff-issue-12-1a2b3c4d", "issue-12"),
            ("riff-verify-issue-12-5e6f7a8b", "verify-issue-12"),
        ] {
            let start = here.start_asking(name, item);
            let folder = start.folder.clone();
            let mut client = Client::connect(&here.dir).await.unwrap();
            client.ask(Ask::Start(Box::new(start))).await.unwrap();
            let (_, end) = to_the_end(&mut client).await;
            let Some(Say::Failed { error }) = end else {
                panic!("{end:?}");
            };
            assert_eq!(error, text::daemon_gh_no_start(name, &why));
            assert!(
                error.contains("riff github install como-technologies"),
                "{error}"
            );
            assert!(error.contains("paste this prompt"), "{error}");
            assert!(here.fake.spec(name).is_none(), "{name}");
            assert!(!gh_token::dir(&folder).exists(), "{name}");
        }
        assert!(here.fake.calls().is_empty(), "{:?}", here.fake.calls());
        // The wave waits, and tells the lead one time.
        assert_eq!(
            here.daemon.no_start_waits(repo).as_deref(),
            Some(why.as_str())
        );
        assert_eq!(
            here.daemon.no_start_untold(repo).as_deref(),
            Some(why.as_str())
        );
        assert_eq!(here.daemon.no_start_untold(repo), None);

        // The lead starts with no token on GitHub. `riff lead start` hears
        // the fix first.
        let mut start = here.start_asking(LEAD, "lead");
        start.terminal = true;
        let folder = start.folder.clone();
        let mut client = Client::connect(&here.dir).await.unwrap();
        client.ask(Ask::Start(Box::new(start))).await.unwrap();
        let line = text::daemon_gh_none_status(repo, &why);
        assert_eq!(client.next().await.unwrap(), Some(Say::Line { text: line }));
        assert!(matches!(
            client.next().await.unwrap(),
            Some(Say::Started { .. })
        ));
        assert_eq!(client.next().await.unwrap(), Some(Say::Done));
        let spec = here.fake.spec(LEAD).unwrap();
        assert!(gh_token::check_env(&spec).is_ok(), "{:?}", spec.env);
        let values = here.fake.values(LEAD);
        assert!(
            values
                .iter()
                .all(|(n, _)| !gh_token::TOKEN_VARS.contains(&n.as_str())),
            "{values:?}"
        );
        let dir = gh_token::dir(&folder);
        let config = Env::Value("GH_CONFIG_DIR".into(), dir.to_string_lossy().into_owned());
        assert!(spec.env.contains(&config), "{:?}", spec.env);
        assert!(dir.join(gh_token::CONFIG).is_file());
        assert!(!dir.join(gh_token::HOSTS).exists());
        let first = spec.command.last().unwrap();
        assert!(first.ends_with(&text::lead_no_github(&why)), "{first}");
        // `riff whoami` in the lead shows `no token` and why.
        let socket = session_dir(&here.dir, LEAD).join(SOCKET);
        let reply = crate::session_relay::ask_server(&socket, &ServerCall::Whoami)
            .await
            .unwrap();
        let facts: crate::reach::WhoamiFacts = serde_json::from_value(reply).unwrap();
        assert_eq!(
            facts.github,
            Some(gh_token::ActsAs::NoToken { why: why.clone() })
        );

        let status = here.daemon.status().await;
        let shown = |why: &str| NoTokenShown {
            repo: repo.into(),
            why: why.into(),
        };
        assert_eq!(status.no_starts, [shown(&why)]);
        assert_eq!(status.no_tokens, [shown(&why)]);
        let text = text::daemon_status(&status, now_ms());
        for line in [
            text::daemon_no_start_status(repo, &why),
            text::daemon_gh_none_status(repo, &why),
        ] {
            assert!(text.contains(&format!("{line}\n")), "{line}\n{text}");
        }
    }

    /// 01M6Z87A04EXTT1FFJSJ1EM6TB: no code path of the daemon gives a
    /// container the token of the person. For each answer of riff-server
    /// and each role, and for a session of `riff run --no-github`, the env
    /// of each container names no variable of a token of `gh`, and no value
    /// is the token of the person. A start whose spec names one starts no
    /// container: the check of the env is the last step before each start.
    #[tokio::test]
    async fn no_code_path_of_the_daemon_gives_a_container_the_token_of_the_person() {
        // An answer of riff-server to the ask for the token of a session.
        type Answer = fn() -> Result<gh_token::Grant>;
        const PERSON: &str = "gho_person0token";
        let answers: [(&str, Answer); 3] = [
            ("a token of an App", || {
                Ok(app_token("ghs_app", Duration::from_secs(3600)))
            }),
            ("no App", || Ok(gh_token::Grant::none(&no_app()))),
            ("the pause of the keys", || {
                Ok(gh_token::Grant::none(NO_KEYS))
            }),
        ];
        for (answer, give) in answers {
            let server = Arc::new(Server::with_github(move |_| give()));
            let world: Arc<dyn World> = server.clone();
            let here =
                Here::with_world(Fake::default().with_image(IMAGE), QUIET_LIMIT, Some(world)).await;
            let worker = here.start_asking("riff-issue-12-1a2b3c4d", "issue-12");
            let verify = here.start_asking("riff-verify-issue-12-5e6f7a8b", "verify-issue-12");
            let mut lead = here.start_asking(LEAD, "lead");
            lead.terminal = true;
            let offline = here.start("riff-issue-13-9c8d7e6f", "issue-13");
            for start in [worker, verify, lead, offline] {
                let name = start.spec.name.clone();
                let mut client = Client::connect(&here.dir).await.unwrap();
                client.ask(Ask::Start(Box::new(start))).await.unwrap();
                let started = loop {
                    match client.next().await.unwrap() {
                        Some(Say::Started { .. }) => break true,
                        Some(Say::Failed { .. }) | None => break false,
                        Some(_) => {}
                    }
                };
                if !started {
                    assert!(here.fake.spec(&name).is_none(), "{answer}: {name}");
                    continue;
                }
                until(|| here.fake.spec(&name).is_some()).await;
                let spec = here.fake.spec(&name).unwrap();
                assert!(
                    gh_token::check_env(&spec).is_ok(),
                    "{answer}: {name}: {:?}",
                    spec.env
                );
                for (var, value) in here.fake.values(&name) {
                    assert!(
                        !gh_token::TOKEN_VARS.contains(&var.as_str()),
                        "{answer}: {name}: {var}"
                    );
                    assert_ne!(value, PERSON, "{answer}: {name}: {var}");
                }
            }
        }

        // A spec that names a variable of a token of `gh` starts no
        // container, from each source of a value.
        let here = Here::new(Fake::default().with_image(IMAGE)).await;
        let named = [
            (Env::Host("GH_TOKEN".into()), Some(("GH_TOKEN", PERSON))),
            (Env::Value("GITHUB_TOKEN".into(), PERSON.into()), None),
        ];
        for (n, (env, value)) in named.into_iter().enumerate() {
            let name = format!("riff-issue-1{n}-0a0b0c0d");
            let mut start = here.start(&name, "issue-12");
            start.spec.env.push(env.clone());
            start
                .values
                .extend(value.map(|(var, value)| (var.to_owned(), value.to_owned())));
            let mut client = Client::connect(&here.dir).await.unwrap();
            client.ask(Ask::Start(Box::new(start))).await.unwrap();
            let (_, end) = to_the_end(&mut client).await;
            let Some(Say::Failed { error }) = end else {
                panic!("{env:?}: {end:?}");
            };
            let (Env::Host(var) | Env::Value(var, _)) = &env;
            assert_eq!(error, text::daemon_person_token(&name, var));
            assert!(!error.contains(PERSON), "{error}");
            assert!(here.fake.spec(&name).is_none(), "{env:?}");
        }
        assert!(here.fake.calls().is_empty(), "{:?}", here.fake.calls());
    }

    /// 01M6Z87JY83V3KR72E2AG8V8KG: a session of `riff run --no-github` asks
    /// riff-server for no token. It starts with the folder of its token
    /// with no `hosts.yml`, no `GH_TOKEN`, and no renew. `riff whoami`
    /// shows `none`.
    #[tokio::test]
    async fn a_session_of_riff_run_no_github_asks_for_no_token() {
        let server = Arc::new(Server::with_github(|_| {
            Ok(app_token("ghs_unused", Duration::from_secs(3600)))
        }));
        let world: Arc<dyn World> = server.clone();
        let here =
            Here::with_world(Fake::default().with_image(IMAGE), QUIET_LIMIT, Some(world)).await;
        let start = here.start("riff-issue-12-1a2b3c4d", "issue-12");
        assert!(start.no_github());
        let folder = start.folder.clone();
        let (_client, name) = here.started(start).await;
        until(|| here.fake.spec(&name).is_some()).await;
        assert_eq!(server.asks(), 0);
        let spec = here.fake.spec(&name).unwrap();
        assert!(gh_token::check_env(&spec).is_ok(), "{:?}", spec.env);
        let dir = gh_token::dir(&folder);
        let config = Env::Value("GH_CONFIG_DIR".into(), dir.to_string_lossy().into_owned());
        assert!(spec.env.contains(&config), "{:?}", spec.env);
        assert!(!dir.join(gh_token::HOSTS).exists());
        // No author of a bot: the git identity of `~/.gitconfig`.
        assert_eq!(git_setting(&spec.env, "user.name"), None);
        let owned = here.daemon.lock().get(&name).cloned().unwrap();
        assert!(
            owned
                .renewal
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .is_none()
        );
        let socket = session_dir(&here.dir, &name).join(SOCKET);
        let reply = crate::session_relay::ask_server(&socket, &ServerCall::Whoami)
            .await
            .unwrap();
        let facts: crate::reach::WhoamiFacts = serde_json::from_value(reply).unwrap();
        assert_eq!(facts.github, Some(gh_token::ActsAs::NoGitHub));
        let status = here.daemon.status().await;
        assert!(status.no_starts.is_empty() && status.no_tokens.is_empty());
    }

    /// 01M6WPMNXN1BSBEH74TG5DDRTF: when riff-server cannot give the token
    /// of a session, the daemon starts no container: it never falls back to
    /// the token of the person for a fault.
    #[tokio::test]
    async fn a_fault_of_the_token_starts_no_container() {
        let server = Arc::new(Server::with_github(|_| {
            bail!("a token of riff-acme: GitHub replied 500")
        }));
        let world: Arc<dyn World> = server.clone();
        let here =
            Here::with_world(Fake::default().with_image(IMAGE), QUIET_LIMIT, Some(world)).await;
        let start = here.start_asking("riff-issue-12-1a2b3c4d", "issue-12");
        let mut client = Client::connect(&here.dir).await.unwrap();
        client.ask(Ask::Start(Box::new(start))).await.unwrap();
        let (_, end) = to_the_end(&mut client).await;
        let Some(Say::Failed { error }) = end else {
            panic!("{end:?}");
        };
        assert!(error.contains("GitHub replied 500"), "{error}");
        assert!(here.fake.spec("riff-issue-12-1a2b3c4d").is_none());
        assert!(here.fake.calls().is_empty(), "{:?}", here.fake.calls());
        assert!(status(&here.dir).await.unwrap().sessions.is_empty());
    }

    /// 01M6WPMNXN1BSBEH74TG5DDRTF: a new daemon takes up the token of a
    /// session that runs: it reads the token from its file, and revokes it
    /// at the end.
    #[tokio::test]
    async fn a_new_daemon_takes_up_the_token_of_a_session_and_revokes_it_at_the_end() {
        let server = Arc::new(Server::with_github(|_| {
            Ok(app_token("ghs_only", Duration::from_secs(3600)))
        }));
        let world: Arc<dyn World> = server.clone();
        let mut here =
            Here::with_world(Fake::default().with_image(IMAGE), QUIET_LIMIT, Some(world)).await;
        let start = here.start_asking("riff-issue-12-1a2b3c4d", "issue-12");
        let folder = start.folder.clone();
        let (client, name) = here.started(start).await;
        until(|| here.fake.spec(&name).is_some()).await;
        drop(client);
        here.restart().await;
        until(|| status_has(&here.dir, &name)).await;
        assert!(server.revoked().is_empty());

        let socket = session_dir(&here.dir, &name);
        let (mut relay, _) = Relay::connect(&socket, 1, false).await;
        relay.exit(1, 0).await;
        until(|| !server.revoked().is_empty()).await;
        assert_eq!(
            server.revoked(),
            [("como-technologies/riff".to_owned(), "ghs_only".to_owned())]
        );
        assert!(!gh_token::dir(&folder).exists());
        // One ask: the new daemon renews the token only before its end.
        assert_eq!(server.asks(), 1);
    }

    /// True when the record of the session `name` is in the folder `dir`
    /// of the daemon.
    fn status_has(dir: &Path, name: &str) -> bool {
        record_path(dir, name).exists()
    }
    /// 01M6WPMWW7T0Y8SY3522GS4YF0: the lead in a container gets the token
    /// of the lead App at its start, in the folder of its token, and no
    /// `GH_TOKEN`.
    #[tokio::test]
    async fn the_lead_in_a_container_gets_the_token_of_the_lead_app() {
        let server = Arc::new(Server::with_github(|_| {
            let mut grant = app_token("ghs_lead", Duration::from_secs(3600));
            if let gh_token::ActsAs::Bot { bot, role, .. } = &mut grant.acts {
                *bot = "riff-acme-lead[bot]".into();
                *role = riff_core::wire::GitHubRole::Lead;
            }
            Ok(grant)
        }));
        let world: Arc<dyn World> = server.clone();
        let here =
            Here::with_world(Fake::default().with_image(IMAGE), QUIET_LIMIT, Some(world)).await;
        let record = started_lead_asking(&here).await;
        let dir = gh_token::dir(&record.folder);
        let spec = here.fake.spec(LEAD).unwrap();
        let config = Env::Value("GH_CONFIG_DIR".into(), dir.to_string_lossy().into_owned());
        assert!(spec.env.contains(&config), "{:?}", spec.env);
        assert!(!spec.env.contains(&Env::Host("GH_TOKEN".into())));
        let text = std::fs::read_to_string(dir.join(gh_token::HOSTS)).unwrap();
        assert!(text.contains("user: \"riff-acme-lead[bot]\"\n"), "{text}");
        assert!(text.contains("oauth_token: ghs_lead\n"), "{text}");
        assert!(matches!(
            record.github,
            Some(gh_token::ActsAs::Bot {
                role: riff_core::wire::GitHubRole::Lead,
                ..
            })
        ));
    }

    /// 01M74MB99RT6B9MKSBMSVD4JRG: the lead and the worker of issue-12 have a token of the
    /// install 2020, and the worker of issue-13 a token of the install
    /// 1010. The daemon follows the renews of its riff-server one time. A
    /// renew of the install 2020 gives the lead and the worker of issue-12
    /// a new token at once, in the same file, long before the end of the
    /// old one. The worker of issue-13 keeps its token. The token of the
    /// writes of the daemon of the install 2020 asks again at the next
    /// write.
    #[tokio::test]
    async fn a_renew_of_an_install_gives_its_lead_and_its_sessions_a_new_token_at_once() {
        let of_install = |token: &str, installation| {
            let mut grant = app_token(token, Duration::from_secs(3600));
            if let gh_token::ActsAs::Bot {
                installation: id, ..
            } = &mut grant.acts
            {
                *id = Some(installation);
            }
            grant
        };
        let server = Server::with_github(move |n| {
            Ok(match n {
                0 => of_install("ghs_lead_old", 2020),
                1 => of_install("ghs_w12_old", 2020),
                2 => of_install("ghs_w13_old", 1010),
                n => of_install(&format!("ghs_new_{n}"), 2020),
            })
        })
        .with_daemon_token(move |n| Ok(of_install(&format!("ghs_writes_{n}"), 2020)));
        let server = Arc::new(server);
        let world: Arc<dyn World> = server.clone();
        let here =
            Here::with_world(Fake::default().with_image(IMAGE), QUIET_LIMIT, Some(world)).await;
        let lead = started_lead_asking(&here).await;
        let mut folders = vec![("lead", lead.folder.clone())];
        let mut clients = Vec::new();
        for (name, item) in [
            ("riff-issue-12-1a2b3c4d", "issue-12"),
            ("riff-issue-13-1a2b3c4d", "issue-13"),
        ] {
            let start = here.start_asking(name, item);
            folders.push((item, start.folder.clone()));
            let (client, name) = here.started(start).await;
            until(|| here.fake.spec(&name).is_some()).await;
            clients.push(client);
        }
        assert_eq!(server.asks(), 3);
        let token_of = |item: &str| {
            let (_, folder) = folders.iter().find(|(i, _)| *i == item).unwrap();
            gh_token::read_token(folder).map(|token| token.to_string())
        };
        assert_eq!(token_of("lead").as_deref(), Some("ghs_lead_old"));
        assert_eq!(token_of("issue-12").as_deref(), Some("ghs_w12_old"));
        // One follow of the renews for the one riff-server of the sessions.
        assert_eq!(server.follows(), ["http://127.0.0.1:1"]);
        let repo = "como-technologies/riff";
        let writes = || {
            let gh = crate::pr::Gh::at("/nonexistent/gh");
            gh_token::writer(&*server, Some("http://127.0.0.1:1"), repo, gh)
        };
        writes().await;
        writes().await;
        assert_eq!(server.daemon_asks(), 1, "the daemon keeps its token");

        // A renew of an install that no token has changes nothing.
        server.renew(4040);
        server.renew(2020);
        let renewed =
            |item: &str| token_of(item).is_some_and(|token| token.starts_with("ghs_new_"));
        until(|| renewed("lead") && renewed("issue-12")).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(
            server.asks(),
            5,
            "one new token for each session of the install"
        );
        assert_eq!(token_of("issue-13").as_deref(), Some("ghs_w13_old"));
        assert!(
            server.revoked().is_empty(),
            "riff-server revokes the old tokens"
        );
        writes().await;
        assert_eq!(server.daemon_asks(), 2, "the writes ask for a new token");
        let owned = here.daemon.lock().get(LEAD).cloned().unwrap();
        let acts = owned.lock().record.github.clone();
        assert!(
            acts.is_some_and(|acts| acts.of_install(2020)),
            "the record keeps the install"
        );
    }

    /// The why of riff-server when it cannot read the keys of the GitHub
    /// Apps, in the tests.
    const NO_KEYS: &str = "riff-server cannot read the keys of the GitHub Apps: \
                           projects/p/secrets/s: 403 Forbidden. The fix: riff cloud create NAME";

    /// 01M6YC3T0TXANJH6YMTJZR1HCR: while riff-server cannot read the keys of the
    /// GitHub Apps, the lead starts with no token on GitHub: no
    /// `GH_TOKEN`, no token of the person, and the folder of its token
    /// with no token in it. Its first prompt ends with the fix, and `riff
    /// daemon status` names the reason.
    #[tokio::test]
    async fn in_the_pause_of_the_keys_a_lead_starts_with_no_token_on_github() {
        let server = Arc::new(Server::with_github(|_| Ok(gh_token::Grant::none(NO_KEYS))));
        let world: Arc<dyn World> = server.clone();
        let here =
            Here::with_world(Fake::default().with_image(IMAGE), QUIET_LIMIT, Some(world)).await;
        let record = started_lead_asking(&here).await;
        let spec = here.fake.spec(LEAD).unwrap();
        let named = |e: &Env| matches!(e, Env::Host(n) | Env::Value(n, _) if n == "GH_TOKEN");
        assert!(!spec.env.iter().any(named), "{:?}", spec.env);
        assert!(here.fake.values(LEAD).iter().all(|(n, _)| n != "GH_TOKEN"));
        let dir = gh_token::dir(&record.folder);
        let config = Env::Value("GH_CONFIG_DIR".into(), dir.to_string_lossy().into_owned());
        assert!(spec.env.contains(&config), "{:?}", spec.env);
        assert!(gh_token::read_token(&record.folder).is_none());
        assert!(!dir.join(gh_token::HOSTS).exists());
        let start = spec.command.last().unwrap();
        assert!(start.ends_with(&text::lead_no_github(NO_KEYS)), "{start}");
        assert_eq!(
            record.github,
            Some(gh_token::ActsAs::NoToken {
                why: NO_KEYS.into()
            })
        );

        let status = here.daemon.status().await;
        assert!(status.no_starts.is_empty(), "{:?}", status.no_starts);
        assert_eq!(
            status.no_tokens,
            [NoTokenShown {
                repo: "como-technologies/riff".into(),
                why: NO_KEYS.into(),
            }]
        );
        let shown = text::daemon_status(&status, now_ms());
        let line = text::daemon_gh_none_status("como-technologies/riff", NO_KEYS);
        assert!(shown.contains(&line), "{shown}");
    }

    /// 01M6YC3T0TXANJH6YMTJZR1HCR: a lead that runs loses its token at its next renew
    /// while riff-server cannot read the keys: the file of its token has
    /// no token, and the daemon revokes the old one.
    #[tokio::test]
    async fn in_the_pause_of_the_keys_a_running_lead_has_no_token_after_its_next_renew() {
        let server = Arc::new(Server::with_github(|n| {
            if n > 0 {
                return Ok(gh_token::Grant::none(NO_KEYS));
            }
            // The first token ends in 10 minutes and 2 seconds: the
            // daemon asks again 2 seconds after the start.
            let ends = gh_token::RENEW_BEFORE + Duration::from_secs(2);
            let mut grant = app_token("ghs_lead", ends);
            if let gh_token::ActsAs::Bot { bot, role, .. } = &mut grant.acts {
                *bot = "riff-acme-lead[bot]".into();
                *role = riff_core::wire::GitHubRole::Lead;
            }
            Ok(grant)
        }));
        let world: Arc<dyn World> = server.clone();
        let here =
            Here::with_world(Fake::default().with_image(IMAGE), QUIET_LIMIT, Some(world)).await;
        let record = started_lead_asking(&here).await;
        assert!(gh_token::read_token(&record.folder).is_some());
        for _ in 0..1000 {
            if gh_token::read_token(&record.folder).is_none() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert!(
            gh_token::read_token(&record.folder).is_none(),
            "the token stays after 10 s"
        );
        assert!(
            gh_token::dir(&record.folder).is_dir(),
            "the bind keeps its folder"
        );
        until(|| !server.revoked().is_empty()).await;
        assert_eq!(
            server.revoked(),
            [("como-technologies/riff".to_owned(), "ghs_lead".to_owned())]
        );
        let status = here.daemon.status().await;
        assert_eq!(
            status
                .no_tokens
                .iter()
                .map(|t| t.why.as_str())
                .collect::<Vec<_>>(),
            [NO_KEYS]
        );
        let owned = here.daemon.lock().get(LEAD).cloned().unwrap();
        let acts = owned.lock().record.github.clone();
        assert_eq!(
            acts,
            Some(gh_token::ActsAs::NoToken {
                why: NO_KEYS.into()
            })
        );
    }

    /// 01M6YC3T0TXANJH6YMTJZR1HCR: while riff-server cannot read the keys of the
    /// GitHub Apps, it answers the token call of a worker and of a
    /// verifier with a 503: no worker and no verify starts.
    #[tokio::test]
    async fn in_the_pause_of_the_keys_no_worker_and_no_verify_starts() {
        let server = Arc::new(Server::with_github(|_| bail!("HTTP 503: {NO_KEYS}")));
        let world: Arc<dyn World> = server.clone();
        let here =
            Here::with_world(Fake::default().with_image(IMAGE), QUIET_LIMIT, Some(world)).await;
        for (name, item) in [
            ("riff-issue-12-1a2b3c4d", "issue-12"),
            ("riff-verify-issue-12-5e6f7a8b", "verify-issue-12"),
        ] {
            let start = here.start_asking(name, item);
            let mut client = Client::connect(&here.dir).await.unwrap();
            client.ask(Ask::Start(Box::new(start))).await.unwrap();
            let (_, end) = to_the_end(&mut client).await;
            let Some(Say::Failed { error }) = end else {
                panic!("{end:?}");
            };
            assert!(error.contains("riff cloud create NAME"), "{error}");
            assert!(here.fake.spec(name).is_none(), "{name}");
        }
        assert!(here.fake.calls().is_empty(), "{:?}", here.fake.calls());
        assert!(status(&here.dir).await.unwrap().sessions.is_empty());
    }

    /// 01M74BVSFDAE67FA1PRYK7E2PN, 01M74BVZ8V7YQJM8QPZ2KEKS0T, #1855: the
    /// status line of a daemon whose wave waits reads as a wave in which
    /// item 724 waits for the pull request #728. `riff daemon status`
    /// shows the wait.
    #[tokio::test]
    async fn a_status_line_with_a_wait_reads_as_a_wave_in_which_the_item_waits() {
        let root = tempfile::tempdir().unwrap();
        let dir = dir_in(root.path());
        let said = says_once(&dir, A_WAIT).await;
        let read = status(&dir).await.unwrap();
        said.await.unwrap();
        assert_eq!(read.waves.len(), 1);
        assert_eq!(read.waves[0].waits, BTreeMap::from([(724, 728)]));
        let text = text::daemon_status(&read, 0);
        assert!(
            text.contains(
                "Waves:\n  como-technologies/strata  no free work now\n    waits for #728: #724\n"
            ),
            "{text}"
        );
    }

    /// 01M74BVSFDAE67FA1PRYK7E2PN, #1855: the daemon gives the waits of its
    /// wave in its status, with no wait, one wait and several. riff reads
    /// the status through the socket, as `riff daemon status`, `riff lead
    /// start` and the status loop of the daemon read it, and the facts of
    /// the daemon keep the waits.
    #[tokio::test]
    async fn each_status_of_a_wave_with_waits_reads_again_through_the_socket() {
        let here = Here::new(Fake::default()).await;
        a_wave_that_waits(&here.daemon, &here.dir).await;
        for waits in [
            vec![],
            vec![(724, 728)],
            vec![(724, 728), (725, 728), (730, 731)],
        ] {
            let waits: BTreeMap<u64, u64> = waits.into_iter().collect();
            here.daemon.waves_lock()["o/r"].waits.lock().unwrap().waits = waits.clone();
            let read = status(&here.dir).await.unwrap();
            assert_eq!(read.waves, here.daemon.waves_shown());
            assert_eq!(read.waves[0].waits, waits);
            let line = facts::of_status(&read).line();
            let facts = riff_client::daemons::Facts::parse(&line).unwrap();
            assert_eq!(facts.waves[0].waits, waits, "{line}");
        }
        let read = status(&here.dir).await.unwrap();
        let text = text::daemon_status(&read, now_ms());
        let wave = format!(
            "  o/r  {}\n    waits for #728: #724 #725\n    waits for #731: #730\n",
            read.waves[0].word
        );
        assert!(text.contains(&wave), "{text}");
        // #2128: the rebases that do not start, with their causes, read
        // again too, and the facts keep them.
        use riff_client::waves::NoRebase;
        let stops = BTreeMap::from([(12, NoRebase::Tried), (13, NoRebase::Record)]);
        here.daemon.waves_lock()["o/r"].waits.lock().unwrap().stops = stops.clone();
        let read = status(&here.dir).await.unwrap();
        assert_eq!(read.waves[0].stops, stops);
        let line = facts::of_status(&read).line();
        assert!(
            line.contains(r#""stops":{"12":"tried","13":"record"}"#),
            "{line}"
        );
        let facts = riff_client::daemons::Facts::parse(&line).unwrap();
        assert_eq!(facts.waves[0].stops, stops, "{line}");
        let text = text::daemon_status(&read, now_ms());
        let line = "    no rebase of #12: its rebase was tried: riff host join starts it again\n";
        assert!(text.contains(line), "{text}");
    }

    /// 01M74BVSFDAE67FA1PRYK7E2PN, #1855: a status with each field set,
    /// with no wait, with one wait, and with several waits in several
    /// waves. The writer of a connection of the daemon writes it, and
    /// the reader of `riff` ([`Client::next`]) reads the same status.
    #[tokio::test]
    async fn each_status_that_the_daemon_writes_reads_again_in_riff() {
        let wave = |repo: &str, waits: &[(u64, u64)]| WaveShown {
            repo: repo.into(),
            word: "no free work now".into(),
            waits: waits.iter().copied().collect(),
            stops: BTreeMap::new(),
            unfollowed: Vec::new(),
        };
        let full = |waves: Vec<WaveShown>| Status {
            pid: 4242,
            build: "b".into(),
            since_ms: 1,
            dir: "/d".into(),
            sessions: vec![Live {
                name: "riff-issue-724-1a2b3c4d".into(),
                session: "1a2b3c4d".into(),
                item: "issue-724".into(),
                image: "img".into(),
                digest: "0123456789ab".into(),
                since_ms: 2,
                phase: Phase::Works,
                last: "> Bash: just check".into(),
                lead: false,
                cause: None,
            }],
            limit: Some(Limit::default()),
            waiting: vec!["riff-issue-725-2b3c4d5e".into()],
            waves,
            parts: vec![riff_client::daemons::RepoParts {
                repo: "o/r".into(),
                parts: riff_client::daemons::Parts {
                    workers: true,
                    lead: true,
                    no_lead: false,
                },
            }],
            leaving: vec![riff_client::daemons::Leaving {
                repo: "o/s".into(),
                sessions: vec!["riff-issue-7-3c4d5e6f".into()],
            }],
            jobs: 1,
            test: Some(riff_client::daemons::Test {
                tag: "v1.0.0".into(),
                commit: "90e36bfd".into(),
                secs: 3,
            }),
            mcp: vec!["riff".into()],
            claude_token: riff_client::daemons::Token::Set,
            watches: vec![WatchShown {
                repo: "o/r".into(),
                what: "the deploy of v1.0.0".into(),
                since_ms: 4,
                release: Some(riff_client::daemons::Release {
                    repo: "o/r".into(),
                    tag: "v1.0.0".into(),
                    step: riff_client::daemons::ReleaseStep::Waits,
                }),
            }],
            complete: vec![riff_client::daemons::Complete {
                repo: "o/q".into(),
                wave: 41,
                waits: Some(riff_client::daemons::CutWaits::MainFailed),
            }],
            releases: vec![riff_client::daemons::Release {
                repo: "o/s".into(),
                tag: "v2.0.0".into(),
                step: riff_client::daemons::ReleaseStep::TestRuns,
            }],
            lost: vec![LostShown {
                repo: "o/r".into(),
                name: "riff-lead-o-r".into(),
            }],
            github: ghcalls::Shown {
                rows: vec![ghcalls::Row {
                    caller: "wave".into(),
                    kind: "pr list".into(),
                    calls: 2,
                    points: 4,
                }],
                left: Some(ghcalls::Left {
                    remaining: 4000,
                    reset_at: "2026-11-11T12:00:00Z".into(),
                    read_ms: 5,
                    limit: 5000,
                }),
                waits: vec![ghcalls::Wait::until(ghcalls::Resource::Graphql, 6)],
                other: Some(ghcalls::Other {
                    points: 7,
                    used: 8,
                    counted: 1,
                    since_ms: 9,
                    read_ms: 10,
                }),
                own_gh: vec!["img".into()],
            },
            no_starts: vec![NoTokenShown {
                repo: "o/t".into(),
                why: "no App".into(),
            }],
            no_tokens: vec![NoTokenShown {
                repo: "o/u".into(),
                why: "no App".into(),
            }],
            writes: vec![WritesShown {
                repo: "o/r".into(),
                acts: gh_token::ActsAs::NoGitHub,
            }],
            unserved: vec![remote::Unserved {
                repo: "o/s".into(),
                since_ms: 15,
                cause: "the OS keyring of thelio is locked".into(),
                count: 2,
            }],
            sends: vec![facts::Sent {
                repo: "o/r".into(),
                ok_ms: Some(11),
                failed: Some(facts::Failed {
                    since_ms: 12,
                    cause: "machine failed".into(),
                    count: 3,
                }),
            }],
            events: vec![crate::hooks::Shown {
                repo: "o/r".into(),
                last_ms: 13,
                on: true,
                lost: false,
                dropped: 1,
                last_dropped: Some(crate::hooks::Dropped {
                    repo: "o/r".into(),
                    change: crate::hooks::Change {
                        number: 724,
                        pull: false,
                        kind: riff_core::wire::GitHubEvent::Issues,
                    },
                    at_ms: 14,
                }),
            }],
            volumes: Some(VolumesUnread {
                since_ms: 16,
                cause: "podman info: Error: no store".into(),
            }),
            disk: Some(crate::room::Space {
                folder: "/h/.local/share/containers/storage".into(),
                disk: riff_client::machines::Disk {
                    free_gb: 5,
                    total_gb: 915,
                },
            }),
        };
        for waves in [
            vec![wave("o/r", &[])],
            vec![wave("o/r", &[(724, 728)])],
            vec![
                wave("o/r", &[(724, 728), (725, 728), (730, 731)]),
                wave("o/s", &[(12, 14)]),
            ],
            // A follower of the wave that does not run (#2085).
            vec![WaveShown {
                unfollowed: vec![crate::followers::Unfollowed {
                    follower: crate::followers::Follower::Wakes,
                    since_ms: 15,
                    cause: "the OS keyring of thelio is locked".into(),
                    count: 2,
                    every_secs: 30,
                }],
                ..wave("o/r", &[])
            }],
        ] {
            let said = Say::Status(Box::new(full(waves)));
            let (ours, theirs) = UnixStream::pair().unwrap();
            let (out, task) = writer(theirs.into_split().1);
            out.say(said.clone());
            drop(out);
            task.await.unwrap();
            let (read, write) = ours.into_split();
            let mut client = Client {
                lines: BufReader::new(read).lines(),
                write,
            };
            assert_eq!(client.next().await.unwrap(), Some(said));
        }
    }
}
