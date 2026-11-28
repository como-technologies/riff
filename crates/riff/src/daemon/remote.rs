//! The daemon of another host (#1063): the lead asks it through
//! riff-server.
//!
//! # Design
//!
//! The daemon of a host has a session of its own on riff-server for each
//! repository that it serves, as `riff workers host` has
//! (01M579Z9JE6HY9HG3PWR1RR0RQ). It serves a repository after `riff host join`
//! on that host, and while the host has a part in it
//! ([`super::parts`], #1643). It keeps
//! each one in [`SERVED_FILE`] in its folder, with its session ID, so a
//! new start of the daemon serves with the same session. Its status is
//! [`PREFIX`] with its pid and its build: the lead finds it in `who`.
//!
//! The start of a session reads the user and the key of the device from
//! the keyring. At a login with a security key, the keyring is locked, so
//! the start fails. The task of the session then tries again at each look
//! of the daemon, until the start works ([`serve`], #2075,
//! 01M7AYXJ4VR06W2C9G3XV59FE1). [`Starts`] keeps the failures: the log
//! gets one line at the first failure and one line at the start, not one
//! line for each look. While the starts fail, `riff daemon status` names
//! the repository and the last cause (01M7AYXJ7TBRHAANV6S5TV5EP1).
//!
//! ```mermaid
//! sequenceDiagram
//!     participant D as riff daemon on thelio
//!     participant K as the keyring
//!     participant S as riff-server
//!     D->>K: the user and the key, with no prompt
//!     K-->>D: locked: one line in the log
//!     loop each look while the keyring is locked
//!         D->>K: the user and the key
//!         K-->>D: locked: no line
//!     end
//!     Note over K: the person unlocks it at the desktop
//!     D->>K: the user and the key, at the next look
//!     K-->>D: the secrets
//!     D->>S: watch, status: one line in the log
//! ```
//!
//! `riff daemon status`, `riff daemon limit`, `riff daemon cache`, `riff
//! daemon events`, `riff daemon sweep`, `riff daemon end`, `riff daemon
//! restart`, `riff host join` and `riff host leave` take `--host HOST`
//! (01M579Z9MPS86MX7890T6HV18S), and so does `riff daemon log`
//! (01M7EX1PYJ99BDSVJK7MAPDFD0). With it, riff posts the [`Request`] as
//! a direct message to the session of the daemon of HOST ([`ask`]).
//! The daemon judges it ([`judge`]), does it through its own control
//! socket, as the command does on that host ([`answer`]), and posts the
//! reply as a direct note to the sender. The note starts with the
//! sequence number of the request ([`reply_body`]). riff reads the
//! direct thread after its request until the reply comes, prints it,
//! and exits with 1 when the daemon refused or failed. A note wakes
//! nobody. Only the sender and the daemon read their direct thread
//! (01M57D4FTP2NXAE18XFRXCJ79H): a person in a terminal gets the reply
//! in the direct thread of the person (01M57D4FR8TPY47WPT9G66H4PE).
//!
//! `riff daemon events NAME --host HOST` follows the session as on HOST
//! (01M57D4FX5VHQR150QTDS6BA1C). It asks for one [`Page`] after the
//! other: `daemon events NAME --after N --notes K` gives the lines of
//! each event after the event N, and each line of the daemon after its
//! line K, for example why it stops the container
//! (01M57GCZXZZRPGGWC5HZS49DGM), at most [`PAGE_LINES`]. The daemon
//! draws them as `riff daemon events` draws them on HOST, from the same
//! events: the daemon took each secret out of each event before it kept
//! it (01M57D4G1TS8BHJF5A8PW2D79C). When no event comes, the daemon
//! holds the request for at most [`EVENT_HOLD`]. The last page has the
//! end of the session. No follower is on the session between two pages,
//! so the session can end there. The daemon keeps the end of a session
//! for [`KEEP_END`](super::KEEP_END) (01M57GCZVJAHAMPEYY1T6GA48P): the
//! next page gets the events and the end.
//!
//! ```mermaid
//! sequenceDiagram
//!     participant L as riff daemon events --host thelio
//!     participant D as riff daemon on thelio
//!     L->>D: daemon events NAME --after 0
//!     D-->>L: events to 12 (no event for 500 ms)
//!     Note over D: event 13, then the end: no follower
//!     D->>D: keep the end: events 1 to 13, the lines, ended: done
//!     L->>D: daemon events NAME --after 12
//!     D-->>L: events to 13, ended: done
//! ```
//!
//! [`state`] gives the status of the daemon of HOST as JSON
//! ([`Request::State`]).
//!
//! ```mermaid
//! sequenceDiagram
//!     participant L as lead on pangolin
//!     participant S as riff-server
//!     participant D as riff daemon on thelio
//!     D->>S: watch, status "daemon host: pid 812, build 3.0.1"
//!     L->>S: riff daemon limit --sessions 4 --host thelio
//!     S->>D: wake: the message "daemon limit --sessions 4"
//!     D->>D: judge: verified, the person or the lead of the person
//!     D->>D: the same step as riff daemon limit on thelio
//!     D->>S: a direct note to the lead: "re 41, the daemon of thelio: done"
//!     L->>S: read the direct thread after 41
//!     S-->>L: the note: riff prints it
//! ```
//!
//! Only the person and the lead of the person in the repository act on
//! the daemon (01M579Z9PZZCVWQKG7V8WZ5KRB). The daemon refuses each
//! other request with a note that says why, and changes nothing: a
//! message that is not verified, a message of another user, and a
//! message of a session that is not the lead, for example a worker.
//!
//! A host that does not serve a repository has no session of its own for
//! it. `riff host join --host HOST` for such a repository goes to the session
//! of another daemon of the same user on HOST ([`route`]), as
//! [`Request::Join`]. That daemon clones the repository with the `gh` of
//! the user, into [`CLONES`] in its folder, serves it, and runs its wave
//! ([`clone_main`], #1430, 01M5SN561BM9SK24SS0AVJ3P5J). It clones nothing
//! when it serves the repository already, so a second request changes
//! nothing. The lead of the repository of the request acts on it, also
//! when the daemon serves another repository ([`judge`],
//! 01M5SN5644YVEPF3D452ZA2JVD). First the daemon asks riff-server whether
//! the repository is a project that allows its host, and clones nothing
//! when it is not ([`crate::project::wave_allowed`],
//! 01M77FHMPV0NQ407TKC2F7J41Q).
//!
//! ```mermaid
//! sequenceDiagram
//!     participant L as lead of o/r on pangolin
//!     participant S as riff-server
//!     participant D as riff daemon on thelio (serves o/other)
//!     L->>S: riff host join --host thelio
//!     Note over L: no daemon of o/r on thelio: route to the daemon of o/other
//!     S->>D: wake: "join o/r"
//!     D->>S: the projects: o/r allows thelio
//!     D->>D: gh repo clone o/r into clones/o/r
//!     D->>D: serve o/r, get the part workers, run its wave
//!     D->>S: a direct note to the lead: "done"
//!     S-->>L: riff prints the reply
//! ```
//!
//! `riff host leave --host HOST` goes to the daemon that serves the repository.
//! It takes the part workers from the host. When the host has no other
//! part there, the daemon stops serving the repository, and removes the
//! main clone that it made ([`remove_clone`], [`super::Daemon::retire`]).
//! Its session on riff-server ends at its second look after the leave, so
//! the reply to the leave goes out first ([`serve`]).
//!
//! `riff daemon restart` asks the daemon to start again on the new riff
//! on disk ([`Again`], 01M579Z9SAN24QGN1VV5C7EHM9). It does so only when
//! it runs no session: else it says that it starts again after its last
//! session. Its session on riff-server stays the same, so the lead sees
//! the new pid and build in `riff daemon status --host HOST`.

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
use futures::StreamExt;
use riff_client::api::{Api, Checked, follow};
use riff_client::link::STREAM_RETRY;
use riff_core::name::SessionUri;
use riff_core::selector::Selector;
use riff_core::wire::{Kind, SessionInfo, Status};
use serde::{Deserialize, Serialize};

use super::facts::{News, Said, Sends, Short};
use super::sweep::Part;
use super::{Ask, Say};
use crate::room::Change;
use crate::text;
use crate::wave::Wave;

/// The file of the repositories that the daemon serves, in its folder.
pub const SERVED_FILE: &str = "served.json";

/// The folder of the main clones that the daemon makes, in its folder:
/// `clones/OWNER/REPO` (#1430, 01M5SN561BM9SK24SS0AVJ3P5J).
pub const CLONES: &str = "clones";

/// The longest time of the `gh repo clone` of the daemon.
pub const CLONE_LIMIT: Duration = Duration::from_secs(480);

/// The start of the status of the session of a daemon.
pub const PREFIX: &str = "daemon host:";

/// How often the daemon sets its status again, sends its facts
/// ([`super::facts`]), and reads the requests that it did not read. A
/// test sets [`super::facts::EVERY_VAR`].
pub const REFRESH: Duration = riff_client::daemons::EVERY;

/// The longest wait of riff for the reply of the daemon of another
/// host. A `join` can pull the session image first.
pub const REPLY_WAIT: Duration = Duration::from_secs(600);

/// How often riff reads the thread for the reply.
const READ_EVERY: Duration = Duration::from_millis(300);

/// The most lines of the events of a session in one [`Page`]. The page
/// ends after the event that reaches it.
pub const PAGE_LINES: usize = 200;

/// How long the daemon waits for one more event of a session for a
/// [`Page`], after a new event.
pub const EVENT_GAP: Duration = Duration::from_millis(500);

/// The longest hold of a request for a [`Page`] when no new event
/// comes.
pub const EVENT_HOLD: Duration = Duration::from_secs(20);

/// A repository that the daemon serves, and its session on riff-server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Served {
    /// The repository, its main clone, its riff-server and this host.
    pub wave: Wave,
    /// The session ID of the daemon for the repository.
    pub session: String,
}

/// The repositories in [`SERVED_FILE`] of the folder `dir` of the
/// daemon, by repository. With no file, none.
pub fn read_served(dir: &Path) -> Result<BTreeMap<String, Served>> {
    let path = dir.join(SERVED_FILE);
    match std::fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text)
            .with_context(|| format!("cannot read the served repositories in {}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(BTreeMap::new()),
        Err(e) => Err(e).with_context(|| format!("cannot read {}", path.display())),
    }
}

/// Adds `wave` to [`SERVED_FILE`] in the folder `dir`, and gives its
/// entry. A repository that the daemon serves keeps its session, with
/// the new facts of `wave`.
///
/// ```
/// use riff::daemon::remote::{read_served, serve_in_file};
/// use riff::wave::Wave;
///
/// let dir = tempfile::tempdir()?;
/// let wave = Wave {
///     repo: "o/r".into(),
///     main: "/src/r".into(),
///     server: "http://127.0.0.1:1".into(),
///     host: "thelio".into(),
/// };
/// let first = serve_in_file(dir.path(), &wave)?;
/// let moved = Wave { main: "/src/r2".into(), ..wave };
/// let second = serve_in_file(dir.path(), &moved)?;
/// assert_eq!(first.session, second.session);
/// assert_eq!(read_served(dir.path())?["o/r"].wave.main, std::path::Path::new("/src/r2"));
/// # Ok::<(), anyhow::Error>(())
/// ```
pub fn serve_in_file(dir: &Path, wave: &Wave) -> Result<Served> {
    let mut served = read_served(dir)?;
    let session = served
        .get(&wave.repo)
        .map_or_else(crate::identity::new_session_id, |s| s.session.clone());
    let entry = Served {
        wave: wave.clone(),
        session,
    };
    served.insert(wave.repo.clone(), entry.clone());
    write_served(dir, &served)?;
    Ok(entry)
}

/// Writes `served` to [`SERVED_FILE`] in the folder `dir`, in place of
/// the old file.
fn write_served(dir: &Path, served: &BTreeMap<String, Served>) -> Result<()> {
    let path = dir.join(SERVED_FILE);
    let tmp = path.with_extension("json.new");
    std::fs::write(&tmp, serde_json::to_vec_pretty(served)?)
        .with_context(|| format!("cannot write {}", tmp.display()))?;
    std::fs::rename(&tmp, &path).with_context(|| format!("cannot write {}", path.display()))
}

/// Removes `repo` from [`SERVED_FILE`] in the folder `dir`, and gives its
/// entry: the daemon serves it no more (#1643). The task of its session
/// on riff-server ends by itself ([`serve`]).
///
/// ```
/// use riff::daemon::remote::{read_served, serve_in_file, unserve_in_file};
/// use riff::wave::Wave;
///
/// let dir = tempfile::tempdir()?;
/// let wave = Wave {
///     repo: "o/r".into(),
///     main: "/src/r".into(),
///     server: "http://127.0.0.1:1".into(),
///     host: "thelio".into(),
/// };
/// let served = serve_in_file(dir.path(), &wave)?;
/// assert_eq!(unserve_in_file(dir.path(), "o/r")?, Some(served));
/// assert!(read_served(dir.path())?.is_empty());
/// assert_eq!(unserve_in_file(dir.path(), "o/r")?, None);
/// # Ok::<(), anyhow::Error>(())
/// ```
pub fn unserve_in_file(dir: &Path, repo: &str) -> Result<Option<Served>> {
    let mut served = read_served(dir)?;
    let gone = served.remove(repo);
    if gone.is_some() {
        write_served(dir, &served)?;
    }
    Ok(gone)
}

/// Ends the session of `served` on riff-server: the daemon serves the
/// repository no more, or a new join made a new session for it (#1643).
/// A fault changes nothing: the session goes stale by itself. The log
/// has the fault, and the end gets one more try.
pub async fn end_served(dir: PathBuf, served: Served) {
    if let Ok(session) = Session::new(&dir, &served) {
        crate::wave::end_session(&session.api, &session.me).await;
    }
}

/// True when the folder `clone` has a `.git/objects/info/alternates` that
/// names the main clone `main`: its objects live in `main`. `git clone
/// --reference` writes the real path of the main clone there. So the host
/// takes the path of the file as it is, and compares it with `main` and
/// with the real path of `main`: it follows no link that the clone names
/// (01M7FE5FYFAR92PM3EJJ211VM2).
fn links_to(clone: &Path, main: &Path) -> bool {
    // The main clone in the records of the daemon.
    let real = main.canonicalize().ok();
    crate::lead::linked_main(clone)
        .is_ok_and(|linked| linked == main || real.as_deref() == Some(linked.as_path()))
}

/// The clones that link to the main clone `main`: the clone of each session
/// folder, and the clone of each lead, in the data folder `data` of riff
/// (#1643). A clone that links to it has no objects without it.
///
/// ```
/// use riff::daemon::remote::linked_clones;
///
/// let root = tempfile::tempdir()?;
/// let main = root.path().canonicalize()?.join("daemon/clones/o/r");
/// std::fs::create_dir_all(main.join(".git/objects"))?;
/// let clone = |path: &str, objects: &std::path::Path| -> std::io::Result<()> {
///     let info = root.path().join(path).join("clone/.git/objects/info");
///     std::fs::create_dir_all(&info)?;
///     std::fs::write(info.join("alternates"), format!("{}\n", objects.display()))
/// };
/// clone("data/sessions/issue-1-1a2b3c4d", &main.join(".git/objects"))?;
/// clone("data/leads/o-r", &main.join(".git/objects"))?;
/// clone("data/sessions/issue-2-2b3c4d5e", &root.path().join("other/.git/objects"))?;
/// assert_eq!(linked_clones(&root.path().join("data"), &main), 2);
/// assert_eq!(linked_clones(&root.path().join("none"), &main), 0);
/// // A link to the main clone: git writes the real path of the main clone.
/// let by_link = root.path().join("by-link");
/// std::os::unix::fs::symlink(&main, &by_link)?;
/// assert_eq!(linked_clones(&root.path().join("data"), &by_link), 2);
/// // A clone names a link in its own folder to the main clone: the host
/// // follows no link that a clone names, so it does not count.
/// let own = root.path().join("data/sessions/issue-3-3c4d5e6f/clone/main");
/// clone("data/sessions/issue-3-3c4d5e6f", &own.join(".git/objects"))?;
/// std::os::unix::fs::symlink(&main, &own)?;
/// assert_eq!(linked_clones(&root.path().join("data"), &main), 2);
/// # Ok::<(), std::io::Error>(())
/// ```
pub fn linked_clones(data: &Path, main: &Path) -> usize {
    let folders = |root: PathBuf| -> Vec<PathBuf> {
        std::fs::read_dir(root)
            .map(|entries| entries.flatten().map(|e| e.path().join("clone")).collect())
            .unwrap_or_default()
    };
    folders(data.join("sessions"))
        .into_iter()
        .chain(folders(data.join(crate::lead::LEADS)))
        .filter(|clone| links_to(clone, main))
        .count()
}

/// Removes the main clone that the daemon made for `wave` (#1643), and
/// gives a line for what it did. It removes only a clone in [`CLONES`] of
/// its folder `dir`: the clone of a person stays. It keeps the clone while
/// a session folder or a lead in the data folder `data` of riff links to
/// it ([`linked_clones`]).
///
/// ```
/// use riff::daemon::remote::{CLONES, remove_clone};
/// use riff::wave::Wave;
///
/// let dir = tempfile::tempdir()?;
/// let data = dir.path().join("data");
/// let made = dir.path().join(CLONES).join("o/r");
/// std::fs::create_dir_all(made.join(".git"))?;
/// let wave = |main: &std::path::Path| Wave {
///     repo: "o/r".into(),
///     main: main.to_owned(),
///     server: "http://127.0.0.1:1".into(),
///     host: "thelio".into(),
/// };
/// // A clone of a person stays.
/// let mine = dir.path().join("mine");
/// std::fs::create_dir_all(mine.join(".git"))?;
/// assert!(remove_clone(dir.path(), &data, &wave(&mine)).is_empty());
/// assert!(mine.exists());
/// // A clone of a session folder links to the clone that the daemon made:
/// // it stays.
/// let info = data.join("sessions/issue-1-1a2b3c4d/clone/.git/objects/info");
/// std::fs::create_dir_all(&info)?;
/// std::fs::write(info.join("alternates"), format!("{}\n", made.join(".git/objects").display()))?;
/// assert!(remove_clone(dir.path(), &data, &wave(&made))[0].contains("keeps its main clone"));
/// assert!(made.exists());
/// // With no such clone, the clone that the daemon made goes.
/// std::fs::remove_dir_all(data.join("sessions"))?;
/// assert_eq!(remove_clone(dir.path(), &data, &wave(&made)).len(), 1);
/// assert!(!made.exists());
/// # Ok::<(), anyhow::Error>(())
/// ```
pub fn remove_clone(dir: &Path, data: &Path, wave: &Wave) -> Vec<String> {
    let main = &wave.main;
    if !main.starts_with(dir.join(CLONES)) || !main.exists() {
        return Vec::new();
    }
    let linked = linked_clones(data, main);
    if linked > 0 {
        return vec![text::retire_keeps(&wave.repo, main, linked)];
    }
    match std::fs::remove_dir_all(main) {
        Ok(()) => {
            // The folder of the owner, when it has no other clone.
            let _ = main.parent().map(std::fs::remove_dir);
            vec![text::retire_removes(&wave.repo, main)]
        }
        Err(e) => vec![text::retire_no_remove(main, &e.to_string())],
    }
}

/// A request of the lead to the daemon of a host: the body of its
/// message.
///
/// ```
/// use riff::daemon::remote::Request;
/// use riff::room::Change;
///
/// for body in [
///     "daemon status",
///     "daemon limit",
///     "daemon limit --sessions 4 --floor 8 --cpus 6 --memory 12",
///     "daemon limit --disk 40",
///     "daemon limit --effort high --effort-lead max --effort-verify low",
///     "daemon cache",
///     "daemon cache --clear",
///     "daemon state",
///     "daemon events riff-issue-12-1a2b3c4d",
///     "daemon events riff-issue-12-1a2b3c4d --after 7",
///     "daemon events riff-issue-12-1a2b3c4d --after 7 --notes 1",
///     "daemon sweep",
///     "daemon sweep --remove issue-12-1a2b3c4d",
///     "daemon sweep --remove issue-12-1a2b3c4d --force",
///     "daemon sweep --remove issue-12-1a2b3c4d --clone-only",
///     "daemon sweep --remove issue-12-1a2b3c4d --force --clone-only",
///     "daemon end riff-issue-12-1a2b3c4d",
///     "daemon restart",
///     "join o/r",
///     "join o/r --no-lead",
///     "leave o/r",
///     "leave o/r --now",
///     "release test 0123abc v3.3.0",
///     "release test 0123abc v3.3.0 --skip .mozilla --skip /srv/cache",
///     "build",
///     "lead move",
///     "lead restart",
/// ] {
///     assert_eq!(body.parse::<Request>().unwrap().to_string(), body);
/// }
/// let limit = Change { sessions: Some(4), ..Change::default() };
/// assert_eq!("daemon limit --sessions 4".parse(), Ok(Request::Limit(limit)));
/// assert!("daemon limit --sessions".parse::<Request>().is_err());
/// assert!("daemon limit --sessions x".parse::<Request>().is_err());
/// assert!("daemon limit --effort huge".parse::<Request>().is_err());
/// assert!("daemon end".parse::<Request>().is_err());
/// assert!("daemon events n --after x".parse::<Request>().is_err());
/// assert!("daemon events n --after 7 --notes x".parse::<Request>().is_err());
/// assert!("daemon cache 20G".parse::<Request>().is_err());
/// assert!("daemon cache 20G --clear".parse::<Request>().is_err());
/// // The flags of `--remove` in each order, each one time at most.
/// let remove = "daemon sweep --remove issue-12-1a2b3c4d --clone-only --force".parse::<Request>();
/// let remove = remove.unwrap().to_string();
/// assert_eq!(remove, "daemon sweep --remove issue-12-1a2b3c4d --force --clone-only");
/// for bad in ["--force --force", "--clone-only --clone-only", "--all"] {
///     let body = format!("daemon sweep --remove issue-12-1a2b3c4d {bad}");
///     assert!(body.parse::<Request>().is_err(), "{body}");
/// }
/// // `riff daemon log`: each text of `--grep` on a line of its own.
/// for body in [
///     "daemon log",
///     "daemon log --since 2026-11-14T07:12:00Z",
///     // The first and the last time of `--since`: each one has 4 digits in its year.
///     "daemon log --since 1970-01-01T00:00:00Z",
///     "daemon log --since 9999-12-31T23:59:59Z",
///     "daemon log --lines 50",
///     "daemon log --since 2026-11-14T07:12:00Z --lines 50\n--grep issue-12\n--grep  the cause: x",
/// ] {
///     assert_eq!(body.parse::<Request>().unwrap().to_string(), body);
/// }
/// let Ok(Request::Log(query)) = "daemon log --lines 50\n--grep  a b".parse() else { panic!() };
/// assert_eq!((query.lines(), query.grep()), (50, &[" a b".to_owned()][..]));
/// for bad in [
///     "daemon log --lines 0", "daemon log --lines x", "daemon log --lines", "daemon log --since 07:12",
///     "daemon log --grep x", "daemon log\nissue-12", "daemon log\n--grep ", "daemon status\n--grep x",
///     "daemon log --since +10000-01-01T00:00:00Z", "daemon log --since 1969-12-31T23:59:59Z",
///     "daemon log--lines 5", "daemon logs",
/// ] {
///     assert!(bad.parse::<Request>().is_err(), "{bad}");
/// }
/// assert_eq!("join o/r".parse(), Ok(Request::Join { repo: "o/r".into(), no_lead: false }));
/// assert_eq!("join o/r --no-lead".parse(), Ok(Request::Join { repo: "o/r".into(), no_lead: true }));
/// assert!("lead stop".parse::<Request>().is_err());
/// assert_eq!(
///     "leave o/r --now".parse(),
///     Ok(Request::Leave { repo: "o/r".into(), now: true })
/// );
/// for bad in [
///     "join", "join o", "join o/r/s", "join ../r", "join -o/r", "join o/r --now", "join o/r --lead",
///     "leave", "leave o", "leave ../r", "leave o/r --go", "leave --now",
/// ] {
///     assert!(bad.parse::<Request>().is_err(), "{bad}");
/// }
/// assert!("workers start 2".parse::<Request>().is_err());
/// assert!("release test main v3.3.0".parse::<Request>().is_err());
/// assert!("release test 0123abc".parse::<Request>().is_err());
/// assert_eq!(
///     "release test 0123abc v3.3.0 --skip .mozilla".parse(),
///     Ok(Request::ReleaseTest {
///         commit: "0123abc".into(),
///         tag: "v3.3.0".into(),
///         skips: vec![".mozilla".into()],
///     })
/// );
/// for bad in [
///     "release test 0123abc v3.3.0 --skip",
///     "release test 0123abc v3.3.0 .mozilla",
///     "release test 0123abc v3.3.0 --skip a b",
///     "release test 0123abc v3.3.0 --gate-wait 9",
/// ] {
///     assert!(bad.parse::<Request>().is_err(), "{bad}");
/// }
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    /// `riff daemon status`.
    Status,
    /// `riff daemon limit`, with its flags.
    Limit(Change),
    /// `riff daemon cache`: show the cache, or the clear.
    Cache {
        /// True empties the volume.
        clear: bool,
    },
    /// The status of the daemon, as JSON.
    State,
    /// `riff daemon events NAME`: the [`Page`] of the events of the
    /// session NAME after the event `after`, and of the lines of the
    /// daemon after the line `notes`.
    Events {
        /// The name of the container.
        name: String,
        /// The last event that the caller has: 0 for none.
        after: u64,
        /// The number of lines of the daemon that the caller has
        /// ([`Page::notes`]).
        notes: u64,
    },
    /// `riff daemon log`: the lines of the log of the daemon that the
    /// query picks, with no secret ([`super::log::read`], #2156). Its
    /// first line has `--since` and `--lines`. Each text of `--grep` is on
    /// a line of its own, after `--grep ` (the text of
    /// [`super::log::Query`]).
    Log(super::log::Query),
    /// `riff daemon sweep`.
    Sweep,
    /// `riff daemon sweep --remove NAME`, with `--force` when `force`, and
    /// with `--clone-only` for [`Part::Clone`].
    Remove {
        /// The name of the folder.
        name: String,
        /// True for `--force`.
        force: bool,
        /// What goes.
        part: Part,
    },
    /// `riff daemon end NAME`.
    End(String),
    /// `riff daemon restart`.
    Restart,
    /// `riff host join`: the host gives workers to `repo`. The daemon serves
    /// it, and clones it first when it has no main clone of it (#1430,
    /// #1643), then runs its wave.
    Join {
        /// The repository, as `OWNER/REPO`.
        repo: String,
        /// True for `--no-lead`: the host claims no lead of the project
        /// (#1793).
        no_lead: bool,
    },
    /// `riff host leave`: the host gives no more workers to `repo`, and with
    /// `now` ends its sessions (#1643).
    Leave {
        /// The repository, as `OWNER/REPO`.
        repo: String,
        /// True for `--now`.
        now: bool,
    },
    /// `riff release test` on the commit of the release `tag`: the
    /// real-session test (01M5924C8BTT6CW05Q0YZJ1GCY). The daemon writes
    /// the reason of a fail on the release issue of the tag (#1255).
    ReleaseTest {
        /// The commit to test.
        commit: String,
        /// The tag of the release, `vX.Y.Z`.
        tag: String,
        /// Each path of `--skip`, for the home check of the test
        /// (01M78TS03FK4908GVSTFH1DKYY): a path with no space, relative
        /// to the home of the host or absolute.
        skips: Vec<String>,
    },
    /// `riff build`: build the default branch in the check clone of the
    /// host (#1239).
    Build,
    /// `riff lead move`: start the lead here, and make it the lead
    /// (01M596DH8G4A5XQFHJFBX1X379).
    LeadMove,
    /// `riff lead restart` of a lead on this host: end the container of the
    /// lead of the repository here, and the host loses the part lead. A
    /// host that joined the project starts a new lead (#1793).
    LeadRestart,
}

impl FromStr for Request {
    type Err = ();

    fn from_str(body: &str) -> Result<Self, ()> {
        if let Some(flags) = body.strip_prefix("daemon log")
            && (flags.is_empty() || flags.starts_with([' ', '\n']))
        {
            return flags.parse().map(Request::Log).map_err(|_| ());
        }
        match body.split_whitespace().collect::<Vec<_>>()[..] {
            ["daemon", "status"] => Ok(Request::Status),
            ["daemon", "cache"] => Ok(Request::Cache { clear: false }),
            ["daemon", "cache", "--clear"] => Ok(Request::Cache { clear: true }),
            ["daemon", "state"] => Ok(Request::State),
            ["daemon", "events", name] => Ok(Request::Events {
                name: name.to_owned(),
                after: 0,
                notes: 0,
            }),
            ["daemon", "events", name, "--after", after] => Ok(Request::Events {
                name: name.to_owned(),
                after: after.parse().map_err(|_| ())?,
                notes: 0,
            }),
            ["daemon", "events", name, "--after", after, "--notes", notes] => Ok(Request::Events {
                name: name.to_owned(),
                after: after.parse().map_err(|_| ())?,
                notes: notes.parse().map_err(|_| ())?,
            }),
            ["daemon", "sweep"] => Ok(Request::Sweep),
            ["daemon", "sweep", "--remove", name, ref flags @ ..] => remove_of(name, flags),
            ["daemon", "end", name] => Ok(Request::End(name.to_owned())),
            ["daemon", "restart"] => Ok(Request::Restart),
            ["join", repo] if is_repo(repo) => Ok(Request::Join {
                repo: repo.to_owned(),
                no_lead: false,
            }),
            ["join", repo, "--no-lead"] if is_repo(repo) => Ok(Request::Join {
                repo: repo.to_owned(),
                no_lead: true,
            }),
            ["leave", repo] if is_repo(repo) => Ok(Request::Leave {
                repo: repo.to_owned(),
                now: false,
            }),
            ["leave", repo, "--now"] if is_repo(repo) => Ok(Request::Leave {
                repo: repo.to_owned(),
                now: true,
            }),
            ["lead", "move"] => Ok(Request::LeadMove),
            ["lead", "restart"] => Ok(Request::LeadRestart),
            ["build"] => Ok(Request::Build),
            ["release", "test", commit, tag, ref flags @ ..]
                if super::release_test::is_commit(commit)
                    && crate::cycle::tag_version(tag).is_ok() =>
            {
                Ok(Request::ReleaseTest {
                    commit: commit.to_owned(),
                    tag: tag.to_owned(),
                    skips: skips_of(flags)?,
                })
            }
            ["daemon", "limit", ref flags @ ..] => limit_of(flags).map(Request::Limit),
            _ => Err(()),
        }
    }
}

/// The paths of the flags `--skip PATH` of `riff release test`.
fn skips_of(flags: &[&str]) -> Result<Vec<String>, ()> {
    flags
        .chunks(2)
        .map(|pair| match pair {
            ["--skip", path] => Ok((*path).to_owned()),
            _ => Err(()),
        })
        .collect()
}

/// The [`Change`] of the flags of `riff daemon limit`.
fn limit_of(flags: &[&str]) -> Result<Change, ()> {
    let mut change = Change::default();
    for pair in flags.chunks(2) {
        let [flag, value] = pair else { return Err(()) };
        match *flag {
            "--sessions" => change.sessions = Some(value.parse().map_err(|_| ())?),
            "--floor" => change.floor_gb = Some(value.parse().map_err(|_| ())?),
            "--disk" => change.disk_gb = Some(value.parse().map_err(|_| ())?),
            "--cpus" => change.cpus = Some(value.parse().map_err(|_| ())?),
            "--memory" => change.memory_gb = Some(value.parse().map_err(|_| ())?),
            "--effort" => change.effort = Some(value.parse().map_err(|_| ())?),
            "--effort-lead" => change.effort_lead = Some(value.parse().map_err(|_| ())?),
            "--effort-verify" => change.effort_verify = Some(value.parse().map_err(|_| ())?),
            _ => return Err(()),
        }
    }
    Ok(change)
}

/// The [`Request::Remove`] of the folder `name` with the flags of `riff
/// daemon sweep --remove NAME`: `--force` and `--clone-only`, each one
/// time at most, in each order.
fn remove_of(name: &str, flags: &[&str]) -> Result<Request, ()> {
    let (mut force, mut part) = (false, Part::Folder);
    for flag in flags {
        match *flag {
            "--force" if !force => force = true,
            "--clone-only" if part == Part::Folder => part = Part::Clone,
            _ => return Err(()),
        }
    }
    Ok(Request::Remove {
        name: name.to_owned(),
        force,
        part,
    })
}

impl fmt::Display for Request {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Request::Status => write!(f, "daemon status"),
            Request::Limit(change) => {
                let Change {
                    sessions,
                    floor_gb,
                    disk_gb,
                    cpus,
                    memory_gb,
                    effort,
                    effort_lead,
                    effort_verify,
                } = change;
                write!(f, "daemon limit")?;
                let flags = [
                    ("--sessions", sessions.map(u64::from)),
                    ("--floor", *floor_gb),
                    ("--disk", *disk_gb),
                    ("--cpus", cpus.map(u64::from)),
                    ("--memory", *memory_gb),
                ];
                for (flag, value) in flags {
                    if let Some(value) = value {
                        write!(f, " {flag} {value}")?;
                    }
                }
                let efforts = [
                    ("--effort", effort),
                    ("--effort-lead", effort_lead),
                    ("--effort-verify", effort_verify),
                ];
                for (flag, level) in efforts {
                    if let Some(level) = level {
                        write!(f, " {flag} {level}")?;
                    }
                }
                Ok(())
            }
            Request::Cache { clear: true } => write!(f, "daemon cache --clear"),
            Request::Cache { clear: false } => write!(f, "daemon cache"),
            Request::State => write!(f, "daemon state"),
            Request::Events {
                name,
                after: 0,
                notes: 0,
            } => write!(f, "daemon events {name}"),
            Request::Events {
                name,
                after,
                notes: 0,
            } => write!(f, "daemon events {name} --after {after}"),
            Request::Events { name, after, notes } => {
                write!(f, "daemon events {name} --after {after} --notes {notes}")
            }
            Request::Log(query) => write!(f, "daemon log{query}"),
            Request::Sweep => write!(f, "daemon sweep"),
            Request::Remove { name, force, part } => {
                write!(f, "daemon sweep --remove {name}")?;
                if *force {
                    write!(f, " --force")?;
                }
                match part {
                    Part::Folder => Ok(()),
                    Part::Clone => write!(f, " --clone-only"),
                }
            }
            Request::End(name) => write!(f, "daemon end {name}"),
            Request::Restart => write!(f, "daemon restart"),
            Request::Join {
                repo,
                no_lead: false,
            } => write!(f, "join {repo}"),
            Request::Join {
                repo,
                no_lead: true,
            } => write!(f, "join {repo} --no-lead"),
            Request::Leave { repo, now: false } => write!(f, "leave {repo}"),
            Request::Leave { repo, now: true } => write!(f, "leave {repo} --now"),
            Request::LeadMove => write!(f, "lead move"),
            Request::LeadRestart => write!(f, "lead restart"),
            Request::Build => write!(f, "build"),
            Request::ReleaseTest { commit, tag, skips } => {
                write!(f, "release test {commit} {tag}")?;
                for skip in skips {
                    write!(f, " --skip {skip}")?;
                }
                Ok(())
            }
        }
    }
}

/// Decides on one message in the thread of the daemon session `me`:
/// `None` when it is no request to `me`, the request when the daemon
/// acts on it, or the refusal. The daemon acts only on a verified
/// message of the person of its user, or of the lead of its user in its
/// repository (01M579Z9PZZCVWQKG7V8WZ5KRB).
///
/// ```
/// use riff_client::api::Checked;
/// use riff::daemon::remote::{Request, judge};
/// use riff_core::selector::Selector;
/// use riff_core::wire::Message;
///
/// let daemon = "riff://mike@thelio/como-technologies/riff?session=d1".parse()?;
/// let from = |uri: &str, to: &str, body: &str, verified: bool| Checked {
///     message: Message {
///         seq: 1,
///         from: uri.parse().unwrap(),
///         to: vec![Selector::session(to)],
///         body: body.into(),
///         at_ms: 0,
///         kind: Default::default(),
///         sig: None,
///         payload: None,
///     },
///     verified,
/// };
/// let lead = "riff://mike@pangolin/como-technologies/riff?session=l1&lead=true";
/// let person = "riff://mike@pangolin/como-technologies/riff";
/// assert_eq!(judge(&from(lead, "d1", "daemon status", true), &daemon), Some(Ok(Request::Status)));
/// let leave = Request::Leave { repo: "como-technologies/riff".into(), now: false };
/// assert_eq!(judge(&from(person, "d1", "leave como-technologies/riff", true), &daemon), Some(Ok(leave)));
/// assert!(judge(&from(lead, "d1", "daemon status", false), &daemon).unwrap().is_err());
/// let worker = "riff://mike@pangolin/como-technologies/riff?session=w1";
/// assert!(judge(&from(worker, "d1", "daemon sweep", true), &daemon).unwrap().is_err());
/// let other_user = "riff://brett@kadomony/como-technologies/riff?session=b1&lead=true";
/// assert!(judge(&from(other_user, "d1", "daemon status", true), &daemon).unwrap().is_err());
/// let other_repo = "riff://mike@pangolin/como-technologies/other?session=l2&lead=true";
/// assert!(judge(&from(other_repo, "d1", "daemon status", true), &daemon).unwrap().is_err());
/// // A request to another daemon, and a message that is no request.
/// assert_eq!(judge(&from(lead, "d2", "daemon status", true), &daemon), None);
/// assert_eq!(judge(&from(lead, "d1", "hello", true), &daemon), None);
/// // The lead of another repository joins its own repository on this host.
/// let join = "join como-technologies/other";
/// let request = Request::Join { repo: "como-technologies/other".into(), no_lead: false };
/// assert_eq!(judge(&from(other_repo, "d1", join, true), &daemon), Some(Ok(request)));
/// assert!(judge(&from(lead, "d1", join, true), &daemon).unwrap().is_err());
/// assert!(judge(&from(other_repo, "d1", "join como-technologies/riff", true), &daemon).unwrap().is_err());
/// // It leaves only its own repository too.
/// assert!(judge(&from(other_repo, "d1", "leave como-technologies/riff", true), &daemon).unwrap().is_err());
/// # Ok::<(), riff_core::name::NameError>(())
/// ```
pub fn judge(checked: &Checked, me: &SessionUri) -> Option<std::result::Result<Request, String>> {
    let message = &checked.message;
    let mine = me.who().session()?;
    if !message
        .to
        .iter()
        .any(|s| s.session.as_deref() == Some(mine))
    {
        return None;
    }
    let request: Request = message.body.parse().ok()?;
    let from = &message.from;
    if !checked.verified {
        return Some(Err(text::daemon_refused_not_verified(&request)));
    }
    let user = from.who().user() == me.who().user();
    let person = from.who().session().is_none();
    // A request to join or to leave a repository comes from the lead of
    // that repository, also to a daemon that serves another one (#1430,
    // #1643).
    let lead = from.lead()
        && match &request {
            Request::Join { repo, .. } | Request::Leave { repo, .. } => {
                from.place().repo_text() == *repo
            }
            _ => from.place().repo() == me.place().repo(),
        };
    if !user || !(person || lead) {
        return Some(Err(text::daemon_refused(&request, from, me)));
    }
    Some(Ok(request))
}

/// The body of the reply to the request `seq`: the first line names it,
/// the host and the outcome, the next lines are the text.
///
/// ```
/// use riff::daemon::remote::{read_reply, reply_body};
///
/// let body = reply_body(41, "thelio", &Ok("Sessions: none.".into()));
/// assert_eq!(body, "re 41, the daemon of thelio: done\nSessions: none.");
/// assert_eq!(read_reply(&body, 41), Some(Ok("Sessions: none.".into())));
/// let refused = reply_body(42, "thelio", &Err("refused: no.".into()));
/// assert_eq!(read_reply(&refused, 42), Some(Err("refused: no.".into())));
/// assert_eq!(read_reply(&refused, 41), None);
/// ```
pub fn reply_body(seq: u64, host: &str, reply: &std::result::Result<String, String>) -> String {
    let (word, text) = match reply {
        Ok(text) => ("done", text),
        Err(text) => ("failed", text),
    };
    format!("re {seq}, the daemon of {host}: {word}\n{text}")
}

/// The outcome and the text of `body` when it is the reply to the
/// request `seq` ([`reply_body`]).
pub fn read_reply(body: &str, seq: u64) -> Option<std::result::Result<String, String>> {
    let rest = body.strip_prefix(&format!("re {seq}, the daemon of "))?;
    let (head, text) = rest.split_once('\n').unwrap_or((rest, ""));
    let text = text.to_owned();
    if head.ends_with(": done") {
        Some(Ok(text))
    } else if head.ends_with(": failed") {
        Some(Err(text))
    } else {
        None
    }
}

/// The status line of the session of a daemon.
///
/// ```
/// use riff::daemon::remote::status_line;
///
/// assert_eq!(status_line(812, "3.0.1", 2), "daemon host: pid 812, build 3.0.1, 2 sessions");
/// ```
pub fn status_line(pid: u32, build: &str, sessions: usize) -> String {
    format!("{PREFIX} pid {pid}, build {build}, {sessions} sessions")
}

/// True when `s` is the session of a daemon: its status starts with
/// [`PREFIX`] (01M589HH6HCWYJP1ZC7MRAXZ6E).
///
/// ```
/// use riff::daemon::remote::{is_daemon, status_line};
/// use riff_core::wire::{SessionInfo, Status, StatusInfo};
///
/// let mut s: SessionInfo = serde_json::from_value(serde_json::json!({
///     "uri": "riff://mike@thelio/o/r?session=d1", "live": true,
/// }))?;
/// assert!(!is_daemon(&s));
/// let status = Status { step: status_line(812, "3.0.1", 0) };
/// s.status = Some(StatusInfo { status, age_secs: 1, stale: false });
/// assert!(is_daemon(&s));
/// # Ok::<(), serde_json::Error>(())
/// ```
pub fn is_daemon(s: &SessionInfo) -> bool {
    s.status
        .as_ref()
        .is_some_and(|st| st.status.step.starts_with(PREFIX))
}

/// The session ID of the live daemon of `user` on `host` in the
/// repository `repo`, from `sessions`.
pub fn find<'a>(
    sessions: &'a [SessionInfo],
    user: &str,
    repo: &str,
    host: &str,
) -> Option<&'a str> {
    sessions
        .iter()
        .filter(|s| s.live && s.uri.who().user() == user)
        .filter(|s| s.uri.place().repo_text() == repo && s.uri.place().host() == host)
        .filter(|s| is_daemon(s))
        .find_map(|s| s.uri.who().session())
}

/// The session ID of a live daemon of `user` on `host`, whichever
/// repository it serves (#1430).
pub fn find_any<'a>(sessions: &'a [SessionInfo], user: &str, host: &str) -> Option<&'a str> {
    sessions
        .iter()
        .filter(|s| s.live && s.uri.who().user() == user && s.uri.place().host() == host)
        .filter(|s| is_daemon(s))
        .find_map(|s| s.uri.who().session())
}

/// The hosts with a live daemon of `user` that serve no `repo`, in order
/// (#1430).
///
/// ```
/// use riff::daemon::remote::{missing_hosts, status_line};
/// use riff_core::wire::{SessionInfo, Status, StatusInfo};
///
/// let daemon = |uri: &str| -> SessionInfo {
///     let mut s: SessionInfo = serde_json::from_value(serde_json::json!({
///         "uri": uri, "live": true,
///     })).unwrap();
///     let status = Status { step: status_line(1, "3.0.1", 0) };
///     s.status = Some(StatusInfo { status, age_secs: 1, stale: false });
///     s
/// };
/// let sessions = [
///     daemon("riff://mike@pangolin/o/r?session=d1"),
///     daemon("riff://mike@thelio/o/other?session=d2"),
///     daemon("riff://mike@thelio/o/r?session=d3"),
///     daemon("riff://mike@kadomony/o/other?session=d4"),
///     daemon("riff://ada@minty/o/other?session=d5"),
/// ];
/// assert_eq!(missing_hosts(&sessions, "mike", "o/r"), ["kadomony"]);
/// assert_eq!(missing_hosts(&sessions, "mike", "o/other"), ["pangolin"]);
/// assert!(missing_hosts(&sessions, "ada", "o/other").is_empty());
/// ```
pub fn missing_hosts(sessions: &[SessionInfo], user: &str, repo: &str) -> Vec<String> {
    let live = || {
        sessions
            .iter()
            .filter(|s| s.live && s.uri.who().user() == user && is_daemon(s))
    };
    let served: std::collections::BTreeSet<&str> = live()
        .filter(|s| s.uri.place().repo_text() == repo)
        .map(|s| s.uri.place().host())
        .collect();
    let all: std::collections::BTreeSet<&str> = live().map(|s| s.uri.place().host()).collect();
    all.difference(&served).map(|h| (*h).to_owned()).collect()
}

/// True when `text` is `OWNER/REPO`, with letters, digits, `-`, `_`, `.`
/// and `~` in each part. A part does not start with `-`, and is not `.`
/// or `..`: the daemon makes a folder and a `gh` call of it (#1430,
/// 01M5SN5644YVEPF3D452ZA2JVD).
///
/// ```
/// use riff::daemon::remote::is_repo;
///
/// assert!(is_repo("como-technologies/riff") && is_repo("o/.github"));
/// for bad in ["", "o", "o/", "/r", "o/r/s", "o/..", "./r", "-o/r", "o/-r", "o/r x", "o/r;x"] {
///     assert!(!is_repo(bad), "{bad}");
/// }
/// ```
pub fn is_repo(text: &str) -> bool {
    let part = |p: &str| {
        !p.is_empty()
            && !p.starts_with('-')
            && !matches!(p, "." | "..")
            && riff_core::name::sanitize(p) == p
    };
    text.split_once('/')
        .is_some_and(|(owner, name)| part(owner) && part(name))
}

/// The [`Request::Join`] for `repo`, with `--no-lead` when `no_lead`, or
/// the error when `repo` is no `OWNER/REPO` that the daemon takes.
///
/// ```
/// use riff::daemon::remote::{join_request, Request};
///
/// assert_eq!(join_request("o/r", false)?, Request::Join { repo: "o/r".into(), no_lead: false });
/// assert_eq!(join_request("o/r", true)?.to_string(), "join o/r --no-lead");
/// assert!(join_request("o/../r", false).is_err());
/// # Ok::<(), anyhow::Error>(())
/// ```
pub fn join_request(repo: &str, no_lead: bool) -> Result<Request> {
    if !is_repo(repo) {
        bail!("{}", text::daemon_bad_repo(repo));
    }
    Ok(Request::Join {
        repo: repo.to_owned(),
        no_lead,
    })
}

/// The [`Request::Leave`] for `repo`, or the error when `repo` is no
/// `OWNER/REPO` that the daemon takes.
///
/// ```
/// use riff::daemon::remote::{leave_request, Request};
///
/// assert_eq!(leave_request("o/r", true)?, Request::Leave { repo: "o/r".into(), now: true });
/// assert!(leave_request("-o/r", false).is_err());
/// # Ok::<(), anyhow::Error>(())
/// ```
pub fn leave_request(repo: &str, now: bool) -> Result<Request> {
    if !is_repo(repo) {
        bail!("{}", text::daemon_bad_repo(repo));
    }
    Ok(Request::Leave {
        repo: repo.to_owned(),
        now,
    })
}

/// The session that gets `request` on `host`, and the request to send
/// (#1430). The daemon of `user` on `host` that serves `repo` gets
/// `request` as it is. For `riff host join`, when no daemon there serves
/// `repo`, another daemon of `user` on `host` gets the same
/// [`Request::Join`]: it serves `repo` and clones it first. Else none.
///
/// ```
/// use riff::daemon::remote::{route, status_line, Request};
/// use riff_core::wire::{SessionInfo, Status, StatusInfo};
///
/// let daemon = |uri: &str| -> SessionInfo {
///     let mut s: SessionInfo = serde_json::from_value(serde_json::json!({
///         "uri": uri, "live": true,
///     })).unwrap();
///     let status = Status { step: status_line(1, "3.0.1", 0) };
///     s.status = Some(StatusInfo { status, age_secs: 1, stale: false });
///     s
/// };
/// let sessions = [daemon("riff://mike@thelio/o/other?session=d2")];
/// let join = Request::Join { repo: "o/r".into(), no_lead: false };
/// assert_eq!(route(&sessions, "mike", "o/r", "thelio", &join), Some(("d2", join.clone())));
/// // The other daemon gets the flag --no-lead too.
/// let off = Request::Join { repo: "o/r".into(), no_lead: true };
/// assert_eq!(route(&sessions, "mike", "o/r", "thelio", &off), Some(("d2", off.clone())));
/// let other = Request::Join { repo: "o/other".into(), no_lead: false };
/// assert_eq!(route(&sessions, "mike", "o/other", "thelio", &other), Some(("d2", other)));
/// // A host that does not serve the repository has nothing to leave.
/// let leave = Request::Leave { repo: "o/r".into(), now: false };
/// assert_eq!(route(&sessions, "mike", "o/r", "thelio", &leave), None);
/// // Another request, another user, another host: no daemon.
/// assert_eq!(route(&sessions, "mike", "o/r", "thelio", &Request::Status), None);
/// assert_eq!(route(&sessions, "ada", "o/r", "thelio", &join), None);
/// assert_eq!(route(&sessions, "mike", "o/r", "kadomony", &join), None);
/// ```
pub fn route<'a>(
    sessions: &'a [SessionInfo],
    user: &str,
    repo: &str,
    host: &str,
    request: &Request,
) -> Option<(&'a str, Request)> {
    if let Some(to) = find(sessions, user, repo, host) {
        return Some((to, request.clone()));
    }
    let Request::Join { no_lead, .. } = request else {
        return None;
    };
    let to = find_any(sessions, user, host)?;
    Some((to, join_request(repo, *no_lead).ok()?))
}

/// Asks the daemon of `host` for `request` as `me`, in the repository
/// of `me`, and waits at most `wait` for its reply. It gives the text
/// of the reply: an error when the daemon refused or failed.
pub async fn ask(
    api: &Api,
    me: &SessionUri,
    host: &str,
    request: &Request,
    wait: Duration,
) -> Result<String> {
    if me.default_thread().is_none() {
        bail!("{}", text::RUN_NO_REPO);
    }
    let sessions = api.who(me, false).await?;
    let repo = me.place().repo_text();
    let Some((to, request)) = route(&sessions, me.who().user(), &repo, host, request) else {
        // A host with no daemon for the repository gives it no workers.
        bail!(
            "{}",
            match request {
                Request::Leave { .. } => text::no_daemon_leave(host, &repo),
                _ => text::no_daemon_host(host, &repo),
            }
        );
    };
    let to = to.to_owned();
    let request = &request;
    // A direct message: only the two sessions read the thread
    // (01M57D4FTP2NXAE18XFRXCJ79H).
    let posted = api
        .post(
            me,
            None,
            &[Selector::session(&to)],
            &request.to_string(),
            Kind::Message,
        )
        .await?;
    let start = tokio::time::Instant::now();
    loop {
        let messages = api.read_after(me, &posted.thread, posted.seq).await?;
        let reply = messages
            .iter()
            .filter(|m| m.message.from.who().session() == Some(to.as_str()))
            .find_map(|m| read_reply(&m.message.body, posted.seq));
        match reply {
            Some(Ok(text)) => return Ok(text),
            Some(Err(text)) => bail!("{text}"),
            None if start.elapsed() >= wait => bail!("{}", text::daemon_no_reply(host, wait)),
            None => tokio::time::sleep(READ_EVERY).await,
        }
    }
}

/// [`ask`], with a proof of presence when the request is a step that can
/// lose work and riff-server asks for one (01M75WKSJTB28ZQV8ADPBQ86WE): `daemon end
/// NAME`, `leave REPO --now`, `lead restart`, and `daemon sweep --remove
/// NAME --force`. The action names the host and the repository of the
/// request, as riff-server reads them from the post ([`of_step`]).
/// `asker` asks for the proof.
///
/// [`of_step`]: riff_core::proof::of_step
pub async fn ask_with_proof(
    api: &Api,
    me: &SessionUri,
    host: &str,
    request: &Request,
    wait: Duration,
    asker: &crate::proof::Asker,
) -> Result<String> {
    let body = request.to_string();
    let Some(action) = riff_core::proof::of_step(&body, host, &me.place().repo_text()) else {
        return ask(api, me, host, request, wait).await;
    };
    crate::proof::act(api, &action, asker, |api| async move {
        ask(&api, me, host, request, wait).await
    })
    .await
}

/// The new start of a daemon on a new riff: is it old, and the ask to
/// systemd.
pub struct Again {
    /// True when the daemon runs an old riff, and is the process of its
    /// unit.
    pub old: Box<dyn Fn() -> bool + Send + Sync>,
    /// Asks systemd to start the unit again.
    pub restart: Box<dyn Fn() -> Result<()> + Send + Sync>,
}

/// What the daemon does for `riff daemon restart`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Restart {
    /// It runs the riff on disk: nothing.
    Newest,
    /// It runs this many sessions, starts that wait, jobs and tests: it starts
    /// again after the last one.
    Later(usize),
    /// It starts again now.
    Now,
}

impl Restart {
    /// The decision for a daemon that runs an old riff or not, and is
    /// busy with `busy` sessions, starts, jobs and tests.
    ///
    /// ```
    /// use riff::daemon::remote::Restart;
    ///
    /// assert_eq!(Restart::of(false, 0), Restart::Newest);
    /// assert_eq!(Restart::of(true, 2), Restart::Later(2));
    /// assert_eq!(Restart::of(true, 0), Restart::Now);
    /// ```
    pub fn of(old: bool, busy: usize) -> Restart {
        match (old, busy) {
            (false, _) => Restart::Newest,
            (true, 0) => Restart::Now,
            (true, busy) => Restart::Later(busy),
        }
    }
}

/// Does `request` of `from` with the daemon in the folder `dir`, through
/// its control socket, as the command does on this host. It gives the
/// reply text, or the error.
pub async fn answer(
    dir: &Path,
    served: &Served,
    request: &Request,
    from: &SessionUri,
) -> std::result::Result<String, String> {
    let done = match request {
        Request::Status => super::status(dir).await.map(|status| {
            let cache = crate::compile_cache::shown();
            format!("{}{cache}", text::daemon_status(&status, super::now_ms()))
        }),
        Request::Limit(change) => {
            crate::room::set(dir, *change).map(|limit| text::daemon_limit(&limit))
        }
        Request::Cache { clear } => crate::compile_cache::change(*clear),
        Request::State => super::status(dir)
            .await
            .and_then(|status| Ok(serde_json::to_string(&status)?)),
        Request::Events { name, after, notes } => page(dir, name, (*after, *notes), EVENT_HOLD)
            .await
            .map(|page| page.to_string()),
        Request::Log(query) => log_text(dir, query).await,
        Request::Sweep => lines_of(dir, Ask::Sweep).await,
        Request::Remove { name, force, part } => {
            lines_of(
                dir,
                Ask::Remove {
                    name: name.clone(),
                    force: *force,
                    part: *part,
                },
            )
            .await
        }
        Request::End(name) => lines_of(dir, Ask::End { name: name.clone() }).await,
        Request::Restart => lines_of(dir, Ask::Restart).await,
        Request::Join { repo, no_lead } => join(dir, served, repo, *no_lead).await,
        Request::Leave { repo, now } => {
            let ask = Ask::Leave {
                repo: repo.clone(),
                now: *now,
            };
            lines_of(dir, ask).await
        }
        Request::LeadMove => crate::lead::take(dir, &served.wave, from).await,
        Request::LeadRestart => {
            let ask = Ask::StopLead {
                repo: served.wave.repo.clone(),
            };
            lines_of(dir, ask).await
        }
        Request::ReleaseTest { commit, tag, skips } => {
            let (dir, served) = (dir.to_owned(), served.clone());
            let (commit, tag, skips) = (commit.clone(), tag.clone(), skips.clone());
            tokio::task::spawn_blocking(move || {
                super::release_test::start(&dir, &served, &commit, &tag, &skips)
            })
            .await
            .map_err(anyhow::Error::from)
            .and_then(|done| done)
        }
        Request::Build => {
            let main = served.wave.main.clone();
            tokio::task::spawn_blocking(move || {
                crate::release_config::require_merged(&main)?;
                let home = std::env::var_os("HOME")
                    .filter(|h| !h.is_empty())
                    .context("HOME is not set")?;
                let check =
                    crate::check::dir_from(std::env::var_os(crate::check::VAR), Path::new(&home));
                let riff = crate::check::build(&main, &check, Path::new("just"))?;
                Ok(riff.display().to_string())
            })
            .await
            .map_err(anyhow::Error::from)
            .and_then(|done| done)
        }
    };
    done.map_err(|e| format!("{e:#}"))
}

/// The join of the repository of `wave` in its main clone: the daemon
/// gets the session image, serves the repository, and runs its wave. With
/// `no_lead`, the host claims no lead of the project (#1793).
async fn wave_run(dir: &Path, wave: &Wave, no_lead: bool) -> Result<String> {
    let here = wave.place(None)?;
    let mut lines = Vec::new();
    let main = wave.main.clone();
    let repo = crate::wave::ask_with(dir, main, &here, &wave.server, Some(no_lead), |line| {
        lines.push(line.to_owned());
    })
    .await?;
    lines.push(text::wave_asked(&repo));
    Ok(lines.join("\n"))
}

/// `riff host join --host` for `repo` (#1430, #1643): the daemon in the folder
/// `dir` serves `repo` and runs its wave. A repository that it serves
/// keeps its main clone. Else the daemon makes a main clone with
/// [`clone_main`] and serves that one, with the riff-server and the host
/// name of `served`: the request came through that riff-server. With
/// `no_lead`, the host claims no lead of the project (#1793).
async fn join(dir: &Path, served: &Served, repo: &str, no_lead: bool) -> Result<String> {
    let mut lines = Vec::new();
    // No clone for a repository that may run no wave here (#1863).
    let place = crate::identity::place_from_text(&format!("{}/{repo}", served.wave.host))?;
    crate::project::wave_allowed(&place, &served.wave.server).await?;
    let known = read_served(dir)?.remove(repo);
    let wave = match known {
        Some(known) => known.wave,
        None => {
            let (gh_dir, name) = (dir.to_owned(), repo.to_owned());
            let (main, made) = tokio::task::spawn_blocking(move || {
                clone_main(
                    &crate::pr::Gh::in_daemon("clone").with_limit(CLONE_LIMIT),
                    &gh_dir,
                    &name,
                )
            })
            .await??;
            if made {
                lines.push(text::daemon_cloned(repo, &served.wave.host, &main));
            }
            Wave {
                repo: repo.to_owned(),
                main,
                server: served.wave.server.clone(),
                host: served.wave.host.clone(),
            }
        }
    };
    lines.push(wave_run(dir, &wave, no_lead).await?);
    Ok(lines.join("\n"))
}

/// The main clone of `repo` (`OWNER/REPO`) in [`CLONES`] of the daemon
/// folder `dir`, and true when this call made it (#1430). It makes the
/// clone with `gh repo clone`, with the `gh` of the user: first in a
/// folder of its own, then it moves the folder in place. A clone that is
/// there stays as it is: riff changes nothing.
///
/// ```
/// use riff::daemon::remote::clone_main;
/// use riff::pr::Gh;
///
/// let dir = tempfile::tempdir()?;
/// let gh = isolated::write_program(
///     dir.path().join("gh"),
///     "#!/bin/sh\necho \"$*\" >> \"$(dirname \"$0\")/calls\"\nmkdir -p \"$4/.git\"\n",
/// );
/// let gh = Gh::at(gh);
/// let (main, made) = clone_main(&gh, dir.path(), "o/r")?;
/// assert_eq!((made, main.as_path()), (true, dir.path().join("clones/o/r").as_path()));
/// assert!(main.join(".git").is_dir());
/// // A second call clones nothing.
/// assert_eq!(clone_main(&gh, dir.path(), "o/r")?, (main, false));
/// let calls = std::fs::read_to_string(dir.path().join("calls"))?;
/// assert_eq!(calls.lines().count(), 1, "{calls}");
/// assert!(calls.starts_with("repo clone o/r "), "{calls}");
/// // A repository that is no OWNER/REPO is no folder.
/// assert!(clone_main(&gh, dir.path(), "o/../../r").is_err());
/// # Ok::<(), anyhow::Error>(())
/// ```
pub fn clone_main(gh: &crate::pr::Gh, dir: &Path, repo: &str) -> Result<(PathBuf, bool)> {
    if !is_repo(repo) {
        bail!("{}", text::daemon_bad_repo(repo));
    }
    let clones = dir.join(CLONES);
    let main = clones.join(repo);
    if main.join(".git").exists() {
        return Ok((main, false));
    }
    // Not in `main`: a clone that stops halfway leaves no folder there.
    let part = clones.join(format!(".clone-{}", crate::identity::new_session_id()));
    let cloned = std::fs::create_dir_all(&clones)
        .with_context(|| format!("cannot make {}", clones.display()))
        .and_then(|()| {
            gh.run(&["repo", "clone", repo, &part.to_string_lossy()], None)
                .map(drop)
        });
    let moved = cloned.and_then(|()| {
        let owner = main.parent().unwrap_or(&clones);
        std::fs::create_dir_all(owner)
            .and_then(|()| std::fs::rename(&part, &main))
            .with_context(|| format!("cannot move the clone to {}", main.display()))
    });
    match moved {
        Ok(()) => Ok((main, true)),
        Err(e) => {
            let _ = std::fs::remove_dir_all(&part);
            // A request at the same time made it first.
            if main.join(".git").exists() {
                return Ok((main, false));
            }
            Err(e)
        }
    }
}

/// The text of `riff daemon log` for `query`, from the log of the daemon
/// in its folder `dir` ([`super::log::read_here`]). The read of up to
/// 20 MB holds up no task of the runtime.
pub async fn log_text(dir: &Path, query: &super::log::Query) -> Result<String> {
    let (dir, query) = (dir.to_owned(), query.clone());
    tokio::task::spawn_blocking(move || super::log::read_here(&dir, &query)).await?
}

/// Each line of the daemon in the folder `dir` for `ask`, up to its
/// end, as one text.
async fn lines_of(dir: &Path, ask: Ask) -> Result<String> {
    let mut lines = Vec::new();
    super::ask_done(dir, ask, |line| lines.push(line.to_owned())).await?;
    Ok(lines.join("\n"))
}

/// One page of the events of a session for `riff daemon events --host`
/// (01M57D4FX5VHQR150QTDS6BA1C).
///
/// ```
/// use riff::daemon::remote::Page;
///
/// let page = Page { lines: vec!["> Bash: just check".into()], last: 7, notes: 0, end: None };
/// let text = page.to_string();
/// assert_eq!(text, "events to 7\n> Bash: just check");
/// assert_eq!(text.parse::<Page>(), Ok(page));
/// let ended = Page { lines: vec![], last: 9, notes: 1, end: Some(true) };
/// assert_eq!(ended.to_string(), "events to 9, notes 1, ended: failed");
/// assert_eq!(ended.to_string().parse::<Page>(), Ok(ended));
/// assert!("Sessions: none.".parse::<Page>().is_err());
/// assert!("events to 9, notes x".parse::<Page>().is_err());
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    /// The lines of the events and of the daemon, as `riff daemon
    /// events` shows them.
    pub lines: Vec<String>,
    /// The last event of the page: the next page starts after it.
    pub last: u64,
    /// The number of lines of the daemon about the session
    /// ([`Say::Line`]) up to the end of the page: the next page starts
    /// after them. So each line shows one time
    /// (01M57GCZXZZRPGGWC5HZS49DGM).
    pub notes: u64,
    /// The end of the session: true when it failed. `None` while it
    /// runs.
    pub end: Option<bool>,
}

impl fmt::Display for Page {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "events to {}", self.last)?;
        if self.notes > 0 {
            write!(f, ", notes {}", self.notes)?;
        }
        match self.end {
            Some(true) => write!(f, ", ended: failed")?,
            Some(false) => write!(f, ", ended: done")?,
            None => {}
        }
        for line in &self.lines {
            write!(f, "\n{line}")?;
        }
        Ok(())
    }
}

impl FromStr for Page {
    type Err = ();

    fn from_str(text: &str) -> Result<Self, ()> {
        let mut lines = text.split('\n');
        let head = lines
            .next()
            .ok_or(())?
            .strip_prefix("events to ")
            .ok_or(())?;
        let (head, end) = match head.split_once(", ended: ") {
            Some((head, "failed")) => (head, Some(true)),
            Some((head, "done")) => (head, Some(false)),
            Some(_) => return Err(()),
            None => (head, None),
        };
        let (last, notes) = match head.split_once(", notes ") {
            Some((last, notes)) => (last, notes.parse().map_err(|_| ())?),
            None => (head, 0),
        };
        Ok(Page {
            lines: lines.map(str::to_owned).collect(),
            last: last.parse().map_err(|_| ())?,
            notes,
            end,
        })
    }
}

/// The [`Page`] of the events of the session `name` of the daemon in
/// the folder `dir`, after the event and the line of the daemon of
/// `after`. The daemon follows the session from its start, and draws
/// each event with one [`View`](crate::run::View), as `riff daemon
/// events` does: so each line is the same as on this host. The page ends
/// at the end of the session, after [`PAGE_LINES`] lines, after
/// [`EVENT_GAP`] with no new event, or after `hold` with no new event.
/// A session that ended after the page before gives its end: the daemon
/// keeps it ([`super::KEEP_END`]).
pub async fn page(
    dir: &Path,
    name: &str,
    (after, notes): (u64, u64),
    hold: Duration,
) -> Result<Page> {
    let mut client = super::Client::connect(dir).await?;
    client
        .ask(Ask::Follow {
            name: name.into(),
            after: 0,
        })
        .await?;
    let mut view = crate::run::View::default();
    let mut page = Page {
        lines: Vec::new(),
        last: after,
        notes,
        end: None,
    };
    let (mut said, mut new) = (0, false);
    let until = tokio::time::Instant::now() + hold;
    loop {
        let wait = if new {
            EVENT_GAP
        } else {
            until.saturating_duration_since(tokio::time::Instant::now())
        };
        let Ok(next) = tokio::time::timeout(wait, client.next()).await else {
            break;
        };
        match next? {
            Some(Say::Event { seq, line }) => {
                let shown = view.shown(&line);
                if seq > after {
                    page.lines.extend(shown);
                    page.last = seq;
                    new = true;
                    if page.lines.len() >= PAGE_LINES {
                        break;
                    }
                }
            }
            // The follow starts at the event 0, so the daemon gives each
            // line of its own from the first one, in its place: `said`
            // counts the lines of the session.
            Some(Say::Line { text }) => {
                said += 1;
                if said > notes {
                    page.lines.push(text);
                    page.notes = said;
                    new = true;
                }
            }
            Some(Say::Ended(ended)) => {
                page.lines.push(text::daemon_session_ends(name, ended.code));
                page.end = Some(ended.failed);
                break;
            }
            Some(Say::Failed { error }) => bail!("{error}"),
            Some(_) => {}
            None => bail!("{}", text::DAEMON_GONE),
        }
    }
    Ok(page)
}

/// Follows the session `name` of the daemon of `host` as `me`, and
/// gives each line of each [`Page`] to `show`, up to the end of the
/// session (01M57D4FX5VHQR150QTDS6BA1C). It gives true when the session
/// failed.
pub async fn follow_events(
    api: &Api,
    me: &SessionUri,
    host: &str,
    name: &str,
    show: impl FnMut(&str),
) -> Result<bool> {
    let get = |after, notes| async move {
        let request = Request::Events {
            name: name.to_owned(),
            after,
            notes,
        };
        page_of(&ask(api, me, host, &request, REPLY_WAIT).await?, host)
    };
    follow_pages(get, show).await
}

/// The [`Page`] in the reply `text` of the daemon of `host`. A reply that
/// is no page comes from another riff.
pub fn page_of(text: &str, host: &str) -> Result<Page> {
    text.parse()
        .map_err(|()| anyhow!("{}", text::daemon_no_page(host)))
}

/// Gets one [`Page`] after the other from `get`, which takes the last
/// event and the lines of the daemon that the caller has, and gives each
/// line of each page to `show`, up to the end of the session. It gives
/// true when the session failed. The way to the daemon is the work of
/// `get`: through riff-server ([`follow_events`]), or through the socket
/// of a session in a container ([`crate::reach::Reach::follow_events`],
/// 01M5SMP2FFEHJPZBJVGAWBXNNP).
pub async fn follow_pages<F, Fut>(mut get: F, mut show: impl FnMut(&str)) -> Result<bool>
where
    F: FnMut(u64, u64) -> Fut,
    Fut: std::future::Future<Output = Result<Page>>,
{
    let (mut after, mut notes) = (0, 0);
    loop {
        let page = get(after, notes).await?;
        for line in &page.lines {
            show(line);
        }
        if let Some(failed) = page.end {
            return Ok(failed);
        }
        (after, notes) = (page.last, page.notes);
    }
}

/// The status of the daemon of `host`, through riff-server.
pub async fn state(api: &Api, me: &SessionUri, host: &str) -> Result<super::Status> {
    let text = ask(api, me, host, &Request::State, REPLY_WAIT).await?;
    serde_json::from_str(&text).with_context(|| text::daemon_no_page(host))
}

/// A repository that the daemon serves, whose session on riff-server
/// does not run: its starts failed (#2075).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unserved {
    /// The repository, `OWNER/NAME`.
    pub repo: String,
    /// The first failed start, in milliseconds since the epoch.
    pub since_ms: i64,
    /// The cause of the last failed start, in one line.
    pub cause: String,
    /// The failed starts.
    pub count: u64,
}

/// The failed starts of the session on riff-server of each repository
/// that the daemon serves (#2075, 01M7AYXJ4VR06W2C9G3XV59FE1,
/// 01M7AYXJ7TBRHAANV6S5TV5EP1). The task of a session keeps each
/// failure ([`Starts::failed`]), and forgets them at its start
/// ([`Starts::started`]) and at its end. `riff daemon status` shows them
/// ([`super::Status::unserved`]).
///
/// The first failure gives one line for the log, with its cause. The next
/// failures give no line, and keep the newest cause. The start gives one
/// line:
///
/// ```
/// use riff::daemon::remote::Starts;
///
/// let starts = Starts::default();
/// let locked = "riff cannot find your user.\nUnlock the keyring";
/// assert_eq!(
///     starts.failed("o/r", 1_000, locked).as_deref(),
///     Some("o/r: cannot serve the lead: riff cannot find your user. Unlock the keyring. riff \
///           tries again at each look.")
/// );
/// assert_eq!(starts.failed("o/r", 31_000, "cannot read the key"), None);
/// assert_eq!(starts.failed("o/r", 61_000, "the keyring is locked"), None);
/// let shown = starts.shown();
/// assert_eq!((shown[0].since_ms, shown[0].count), (1_000, 3));
/// assert_eq!(shown[0].cause, "the keyring is locked");
///
/// assert_eq!(
///     starts.started("o/r", "thelio", 91_000),
///     "The riff daemon serves the lead of o/r, after 3 failed starts in 1m: riff daemon status \
///      --host thelio, and the other commands with --host thelio, reach it."
/// );
/// assert!(starts.shown().is_empty());
/// // A start with no failure before it.
/// assert_eq!(starts.started("o/r", "thelio", 92_000), riff::text::daemon_serves("o/r", "thelio"));
/// starts.failed("o/r", 93_000, "locked");
/// starts.forget("o/r");
/// assert!(starts.shown().is_empty());
/// ```
#[derive(Debug, Clone, Default)]
pub struct Starts(Arc<Mutex<BTreeMap<String, Unserved>>>);

impl Starts {
    /// Keeps a start of the session for `repo` that failed at the time
    /// `now_ms` with `cause`, and gives the line for the log at the first
    /// failure.
    pub fn failed(&self, repo: &str, now_ms: i64, cause: &str) -> Option<String> {
        let cause = cause.split_whitespace().collect::<Vec<_>>().join(" ");
        let mut all = self.lock();
        if let Some(unserved) = all.get_mut(repo) {
            unserved.cause = cause;
            unserved.count += 1;
            return None;
        }
        let line = text::daemon_host_failed(repo, &cause);
        let unserved = Unserved {
            repo: repo.to_owned(),
            since_ms: now_ms,
            cause,
            count: 1,
        };
        all.insert(repo.to_owned(), unserved);
        Some(line)
    }

    /// The session for `repo` on `host` started at the time `now_ms`: it
    /// forgets the failures, and gives the line for the log.
    pub fn started(&self, repo: &str, host: &str, now_ms: i64) -> String {
        match self.lock().remove(repo) {
            Some(failed) => {
                let secs = u64::try_from((now_ms - failed.since_ms) / 1000).unwrap_or(0);
                text::daemon_serves_again(repo, host, failed.count, secs)
            }
            None => text::daemon_serves(repo, host),
        }
    }

    /// Forgets the failures for `repo`: its task ended.
    pub fn forget(&self, repo: &str) {
        self.lock().remove(repo);
    }

    /// The failures of each repository, by repository.
    pub fn shown(&self) -> Vec<Unserved> {
        self.lock().values().cloned().collect()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, BTreeMap<String, Unserved>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The session of the daemon in the folder `dir` on riff-server for
/// the repository of `served`, until the task ends. It sets its status,
/// keeps the session alive, and answers each request. Each `every`
/// ([`super::facts::every`]) it sends the facts of the host, keeps the
/// outcome in `sends` ([`super::facts::Sends`], #1858), and sends the
/// notes for the lead in `news` ([`super::facts`]). A send that fails
/// holds up no next look: the next tick sends the facts again. A start
/// that fails goes in `starts` ([`Starts`]), and the task tries again
/// each `every` (#2075, 01M7AYXJ4VR06W2C9G3XV59FE1).
pub async fn serve(
    dir: PathBuf,
    served: Served,
    news: News,
    sends: Sends,
    starts: Starts,
    every: Duration,
) {
    let repo = served.wave.repo.clone();
    let _forget = Forget(&sends, &starts, &repo);
    let Some(session) = start(&dir, &served, &starts, every).await else {
        return;
    };
    let session = Arc::new(session);
    let (api, me) = (session.api.clone(), session.me.clone());
    let alive = tokio::spawn(async move {
        riff_client::api::keep_alive_of_host(&api, &me, riff_core::wire::ALIVE_EVERY).await;
    });
    let _alive = Abort(alive);
    let mut wakes = Box::pin(follow(|| session.api.watch(&session.me), STREAM_RETRY));
    let mut refresh = tokio::time::interval(every);
    let mut short = Short::default();
    // The looks in a row where the repository is not in `served.json`.
    let mut gone = 0;
    loop {
        let look = tokio::select! {
            wake = wakes.next() => {
                if wake.is_none() {
                    return;
                }
                false
            }
            _ = refresh.tick() => true,
        };
        if let Err(e) = session.set_status().await {
            eprintln!("riff daemon: {repo}: cannot set the status: {e:#}");
        }
        session.answer().await;
        if look {
            // The host has no part in the repository any more
            // (`Daemon::retire`). It waits one look, so the reply to the
            // leave goes out first.
            if is_served(&dir, &served) {
                gone = 0;
            } else {
                gone += 1;
                if gone >= 2 {
                    println!("{}", text::daemon_serves_no_more(&repo));
                    crate::wave::end_session(&session.api, &session.me).await;
                    return;
                }
            }
            let sent = session.send_facts(&mut short).await;
            let sent = sent.map_err(|e| format!("{e:#}"));
            if let Some(line) = sends.record(&repo, crate::run::now_ms(), sent) {
                eprintln!("riff daemon: {line}");
            }
            for note in news.take(&repo) {
                session.note_lead(&note).await;
            }
        }
    }
}

/// Starts the session of the daemon in the folder `dir` for `served`
/// (#2075). A start that fails, for example on a locked keyring, goes in
/// `starts`, and the next try comes after `every`, until a start works.
/// Each line for the log comes from `starts`. It gives none when the
/// daemon serves the repository no more: with no session, no reply waits
/// to go out.
async fn start(dir: &Path, served: &Served, starts: &Starts, every: Duration) -> Option<Session> {
    let (repo, host) = (&served.wave.repo, &served.wave.host);
    loop {
        // A keyring that does not answer holds a read for up to
        // `KEYRING_WAIT`: it holds up no task of the runtime.
        let (folder, entry) = (dir.to_owned(), served.clone());
        let started = tokio::task::spawn_blocking(move || Session::new(&folder, &entry)).await;
        match started.map_err(anyhow::Error::from).and_then(|s| s) {
            Ok(session) => {
                println!("{}", starts.started(repo, host, crate::run::now_ms()));
                return Some(session);
            }
            Err(e) => {
                let cause = format!("{e:#}");
                if let Some(line) = starts.failed(repo, crate::run::now_ms(), &cause) {
                    eprintln!("riff daemon: {line}");
                }
            }
        }
        tokio::time::sleep(every).await;
        if !is_served(dir, served) {
            return None;
        }
    }
}

/// False when [`SERVED_FILE`] in the folder `dir` has no entry for the
/// repository of `served` with its session. A file that cannot be read
/// counts as served.
fn is_served(dir: &Path, served: &Served) -> bool {
    read_served(dir).map_or(true, |all| {
        all.get(&served.wave.repo)
            .is_some_and(|s| s.session == served.session)
    })
}

/// Forgets the sends of the facts and the failed starts for a repository
/// when the task of the session of the daemon for it ends.
struct Forget<'a>(&'a Sends, &'a Starts, &'a str);

impl Drop for Forget<'_> {
    fn drop(&mut self) {
        self.0.forget(self.2);
        self.1.forget(self.2);
    }
}

/// Ends a task when it drops.
pub(crate) struct Abort(pub(crate) tokio::task::JoinHandle<()>);

impl Drop for Abort {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// The session of a daemon for one repository.
struct Session {
    dir: PathBuf,
    served: Served,
    api: Api,
    me: SessionUri,
}

impl Session {
    fn new(dir: &Path, served: &Served) -> Result<Session> {
        let wave = &served.wave;
        let me = crate::identity::agent(&wave.place(None)?, &served.session, &wave.server)?;
        let api = Api::new(&wave.server).signed_in(Some(&served.session))?;
        Ok(Session {
            dir: dir.to_owned(),
            served: served.clone(),
            api,
            me,
        })
    }

    /// Sends the facts of the host as the numbers of the machine of the
    /// session, and the note of a change of the sign-in of `claude` to
    /// the lead (01M57D3F50347RD8ED79KEA9V7, 01M57D3FC5PB5EQ6Y38Y5R2DBB).
    /// The error is the cause of a send that failed: a look that failed or
    /// took more than [`LOOK_WAIT`](super::facts::LOOK_WAIT), or a call to
    /// riff-server that failed (#1858).
    async fn send_facts(&self, short: &mut Short) -> Result<()> {
        let wait = super::facts::LOOK_WAIT;
        let look = super::facts::look(&self.dir, &self.served.wave, &self.api);
        let facts = tokio::time::timeout(wait, look)
            .await
            .map_err(|_| anyhow!("{}", text::daemon_look_silent(wait)))?
            .context("cannot read the facts")?;
        self.api.machine(&self.me, &facts.line()).await?;
        let host = &self.served.wave.host;
        // With a token, the sign-in of claude does not stop a start
        // (01M58B7HCXKZF39DCF6KV84JRV).
        if facts.claude_token.set() {
            return Ok(());
        }
        let note = match short.look(&facts.claude) {
            None => return Ok(()),
            Some(Said::Short(minutes)) => text::daemon_claude_short(host, minutes),
            Some(Said::Back) => text::daemon_claude_back(host),
        };
        println!("riff daemon: {note}");
        self.note_lead(&note).await;
        Ok(())
    }

    /// Posts `note` to the lead of the project, as a note in the
    /// repository thread (01M78A9FSHE9XEPGC3SJAB7PMX). It wakes nobody.
    async fn note_lead(&self, note: &str) {
        let Some(thread) = self.me.default_thread() else {
            return;
        };
        let to = [Selector::lead(&thread.to_string())];
        let post = self
            .api
            .post(&self.me, Some(&thread), &to, note, Kind::Note);
        if let Err(e) = post.await {
            eprintln!("riff daemon: cannot tell the lead: {e:#}");
        }
    }

    /// Sets the status of the session. A daemon that gives no answer in
    /// [`DAEMON_WAIT`](super::facts::DAEMON_WAIT) holds up no next step
    /// (#1858).
    async fn set_status(&self) -> Result<()> {
        let wait = super::facts::DAEMON_WAIT;
        let status = super::status_within(&self.dir, wait).await?;
        let step = status_line(status.pid, &status.build, status.sessions.len());
        self.api.status(&self.me, &Status { step }).await
    }

    /// Reads the unread messages of each thread of this session: the
    /// thread of the repository and each direct thread. It answers each
    /// request to this session in a task of its own, so a request that
    /// waits for events holds up no other.
    async fn answer(self: &Arc<Self>) {
        let inbox = match self.api.inbox(&self.me, None, false).await {
            Ok(inbox) => inbox,
            Err(e) => {
                eprintln!("riff daemon: cannot read the requests: {e:#}");
                return;
            }
        };
        for checked in inbox.into_iter().flat_map(|i| i.messages) {
            let Some(judged) = judge(&checked, &self.me) else {
                continue;
            };
            let session = self.clone();
            tokio::spawn(async move { session.reply(&checked, judged).await });
        }
    }

    /// Does the request of `checked`, or refuses it, and posts the reply
    /// as a direct note to its sender (01M57D4FTP2NXAE18XFRXCJ79H).
    async fn reply(&self, checked: &Checked, judged: std::result::Result<Request, String>) {
        let reply = match judged {
            Ok(request) => answer(&self.dir, &self.served, &request, &checked.message.from).await,
            Err(refusal) => Err(refusal),
        };
        let body = reply_body(checked.message.seq, &self.served.wave.host, &reply);
        println!("riff daemon: {}", body.lines().next().unwrap_or_default());
        let from = checked.message.from.who();
        let to = [match from.session() {
            Some(id) => Selector::session(id),
            None => Selector {
                user: Some(from.user().to_owned()),
                ..Selector::default()
            },
        }];
        let post = self.api.post(&self.me, None, &to, &body, Kind::Note);
        if let Err(e) = post.await {
            eprintln!("riff daemon: cannot reply: {e:#}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #2156: a request is `daemon log` only with a space or a line
    /// break after `log`, or nothing. `daemon log--lines 5` is no request.
    #[test]
    fn a_log_request_has_a_space_or_a_line_break_after_log() {
        for body in ["daemon log", "daemon log --lines 5", "daemon log\n--grep x"] {
            assert!(matches!(body.parse(), Ok(Request::Log(_))), "{body}");
        }
        for body in [
            "daemon log--lines 5",
            "daemon logs",
            "daemon log\t--lines 5",
        ] {
            assert!(body.parse::<Request>().is_err(), "{body}");
        }
    }
}
