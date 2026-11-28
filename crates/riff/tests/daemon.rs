//! `riff daemon`, `riff daemon install`, `riff daemon uninstall`,
//! `riff daemon status` and `riff daemon sweep` (#716, #736, #938,
//! 01M4ZDTVK74596M0ZA46N51NKV, 01M501M0T0JBWGMMHCT7HT95T9,
//! 01M4ZDTVNBKDM64043GGWQEV4S).
//!
//! A fake `systemctl` logs each call. Its `restart riff.service` starts
//! the `riff daemon` of this build in the background, as systemd does.
//! The test of `riff run` through the daemon is in `run.rs`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use isolated::Isolated;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt};

use crate::run::{fake_systemctl, git, wait_for};

fn text(out: &[u8]) -> String {
    String::from_utf8_lossy(out).into_owned()
}

/// The calls of `systemctl` in `log` that change the unit: each call
/// but `is-active`, which riff also makes to wait for a daemon that
/// starts (01M5MS2T8VY8NX4VBMQTCKWDKH), and to ask for a desktop
/// (01M77AB12JTJAEEAND02DNK9NG).
fn changes(log: &str) -> String {
    log.lines()
        .filter(|l| !l.starts_with("systemctl --user is-active "))
        .map(|l| format!("{l}\n"))
        .collect()
}

/// An environment with the fake `systemctl` first in `PATH`.
pub(crate) struct Here {
    env: Isolated,
    bin: tempfile::TempDir,
    path: String,
}

impl Here {
    pub(crate) fn new() -> Here {
        let env = Isolated::new();
        let bin = tempfile::tempdir().unwrap();
        fake_systemctl(bin.path());
        let path = format!(
            "{}:{}",
            bin.path().display(),
            std::env::var("PATH").unwrap()
        );
        Here { env, bin, path }
    }

    /// `riff ARGS`, with no `RIFF_HOME` when `machine` is true: the riff
    /// of the machine, in the isolated home.
    pub(crate) fn command(&self, machine: bool, args: &[&str]) -> Command {
        let mut cmd = self.env.riff();
        cmd.args(args)
            .env("PATH", &self.path)
            .env("FAKE_RIFF", self.env.riff_path());
        if machine {
            cmd.env_remove("RIFF_HOME");
        }
        cmd
    }

    pub(crate) async fn run(&self, machine: bool, args: &[&str]) -> Output {
        let mut cmd = self.command(machine, args);
        tokio::task::spawn_blocking(move || cmd.output().unwrap())
            .await
            .unwrap()
    }

    fn read(&self, name: &str) -> String {
        std::fs::read_to_string(self.bin.path().join(name)).unwrap_or_default()
    }

    /// The data folder of riff of the machine: `XDG_DATA_HOME/riff`.
    fn data(&self) -> PathBuf {
        self.env.home().join(".local/share/riff")
    }
}

/// Stops the process `pid` with a SIGTERM, as systemd does.
fn term(pid: u32) {
    let pid = nix::unistd::Pid::from_raw(pid as i32);
    nix::sys::signal::kill(pid, nix::sys::signal::Signal::SIGTERM).unwrap();
}

#[tokio::test]
async fn riff_daemon_install_writes_the_unit_and_starts_the_daemon() {
    let here = Here::new();
    let out = here.run(true, &["daemon", "install"]).await;
    let stdout = text(&out.stdout);
    assert!(out.status.success(), "{stdout}\n{}", text(&out.stderr));

    let unit_path = here.env.home().join(".config/systemd/user/riff.service");
    assert!(
        stdout.contains(&format!(
            "riff wrote the unit {}, and started it again.",
            unit_path.display()
        )),
        "{stdout}"
    );
    assert!(stdout.contains("The riff daemon runs: pid "), "{stdout}");
    let unit = std::fs::read_to_string(&unit_path).unwrap();
    let exe = std::fs::canonicalize(here.env.riff_path()).unwrap();
    for line in [
        format!("ExecStart=\"{}\" daemon", exe.display()),
        format!("Environment=\"PATH={}\"", here.path),
        format!(
            "Environment=\"XDG_DATA_HOME={}\"",
            here.env.home().join(".local/share").display()
        ),
        "WantedBy=default.target".to_owned(),
    ] {
        assert!(unit.lines().any(|l| l == line), "{line}\nnot in\n{unit}");
    }
    // A host with no desktop: the daemon starts with the user manager
    // (01M77AB12JTJAEEAND02DNK9NG).
    assert!(!unit.contains("graphical-session.target"), "{unit}");
    assert!(
        here.read("systemctl.log")
            .contains("systemctl --user is-active graphical-session.target\n"),
        "{}",
        here.read("systemctl.log")
    );
    assert_eq!(
        changes(&here.read("systemctl.log")),
        "systemctl --user daemon-reload\n\
         systemctl --user reenable riff.service\n\
         systemctl --user restart riff.service\n"
    );

    // The daemon answers in the data folder of riff of the machine.
    let out = here.run(true, &["daemon", "status"]).await;
    let status = text(&out.stdout);
    assert!(out.status.success(), "{status}");
    assert!(status.contains("Sessions: none."), "{status}");
    // The daemon has no key and no riff of peers (01M53NGW6F5HP1DZ9QRGP50MGT).
    assert!(
        !status.contains("key") && !status.contains("Its riff"),
        "{status}"
    );
    assert!(
        status.contains(&format!(
            "Its folder: {}",
            here.data().join("daemon").display()
        )),
        "{status}"
    );

    // systemd stops the daemon with a SIGTERM.
    let old: u32 = here.read("daemon.pid").trim().parse().unwrap();
    term(old);
    wait_for(&here.bin.path().join("daemon.out"), "The riff daemon stops").await;
}

/// 01M77AB12JTJAEEAND02DNK9NG: on a host with a desktop, `riff daemon
/// install` writes a unit that starts after the desktop of each login.
/// Its `reenable` moves the link of the older unit, which started with
/// the user manager.
#[tokio::test]
async fn on_a_host_with_a_desktop_the_daemon_starts_after_the_desktop() {
    let here = Here::new();
    let unit_path = here.env.home().join(".config/systemd/user/riff.service");
    let daemon_out = here.bin.path().join("daemon.out");
    // An older install, before a desktop.
    let out = here.run(true, &["daemon", "install"]).await;
    assert!(out.status.success(), "{}", text(&out.stderr));
    let old = std::fs::read_to_string(&unit_path).unwrap();
    assert!(
        old.ends_with("[Install]\nWantedBy=default.target\n"),
        "{old}"
    );
    term(here.read("daemon.pid").trim().parse().unwrap());
    wait_for(&daemon_out, "The riff daemon stops").await;
    std::fs::remove_file(&daemon_out).unwrap();
    std::fs::remove_file(here.bin.path().join("systemctl.log")).unwrap();

    // The person installs it again at the desktop.
    std::fs::write(here.bin.path().join("desktop"), "").unwrap();
    let out = here.run(true, &["daemon", "install"]).await;
    let stdout = text(&out.stdout);
    assert!(out.status.success(), "{stdout}\n{}", text(&out.stderr));
    assert!(stdout.contains("The riff daemon runs: pid "), "{stdout}");
    let unit = std::fs::read_to_string(&unit_path).unwrap();
    assert!(
        unit.contains("Description=riff daemon: the sessions of riff on this machine\nAfter=graphical-session.target\n"),
        "{unit}"
    );
    assert!(
        unit.ends_with("[Install]\nWantedBy=graphical-session.target\n"),
        "{unit}"
    );
    assert!(!unit.contains("default.target"), "{unit}");
    assert_eq!(
        changes(&here.read("systemctl.log")),
        "systemctl --user daemon-reload\n\
         systemctl --user reenable riff.service\n\
         systemctl --user restart riff.service\n"
    );

    term(here.read("daemon.pid").trim().parse().unwrap());
    wait_for(&daemon_out, "The riff daemon stops").await;
}

/// 01M6JGF6Z6Y8FP86Q9VAS3NPZ7, 01M6JGF755TSQKWJBBZNEAW1GP (#1582): the
/// status of a daemon that runs shows the calls that other riff processes
/// added to its folder, each caller in a row of its own.
#[tokio::test]
async fn riff_daemon_status_shows_the_calls_of_the_other_riff_processes() {
    let here = Here::new();
    let out = here.run(true, &["daemon", "install"]).await;
    assert!(out.status.success(), "{}", text(&out.stderr));

    // `riff top`, `riff pr wait` and a `gh` of a session add their calls.
    let tally = riff::ghcalls::Tally::in_folder(&here.data().join("daemon"));
    let now = riff::daemon::now_ms();
    tally.record_at(now - 5_000, "top", "pr list", 2);
    tally.record_at(now - 4_000, "pr wait", "pr view", 1);
    tally.record_at(now - 3_000, "pr wait", "pr view", 1);
    tally.record_at(now - 2_000, "session", "api graphql", 1);

    let out = here.run(true, &["daemon", "status"]).await;
    let status = text(&out.stdout);
    assert!(out.status.success(), "{status}");
    assert!(
        status.contains("GitHub, last hour: 4 calls, 5 GraphQL points.\n"),
        "{status}"
    );
    let row = |caller: &str| {
        status
            .lines()
            .find(|l| l.starts_with(&format!("  {caller} ")))
            .unwrap_or_else(|| panic!("{caller}: {status}"))
    };
    assert!(row("top").contains("pr list") && row("top").ends_with("2 points"));
    assert!(row("pr wait").contains("2 calls") && row("pr wait").ends_with("2 points"));
    assert!(row("session").contains("api graphql"));

    let old: u32 = here.read("daemon.pid").trim().parse().unwrap();
    term(old);
    wait_for(&here.bin.path().join("daemon.out"), "The riff daemon stops").await;
}

/// 01M51QARV45MGEKC6KGWX1N5NS, 01M51M3ZKWQYBBPD97R0G9QAX0,
/// 01M51M3ZTV61C9BMFT3J1M06NF: a daemon with `RIFF_RELEASES` and its own
/// SHA-256 in `SHA256SUMS` there changes no user settings of Claude Code,
/// also with `update.auto` on. Its log names the variable. The unit keeps
/// `CLAUDE_CONFIG_DIR`.
#[tokio::test]
async fn a_daemon_with_riff_releases_and_its_own_sha256_there_changes_no_user_settings() {
    let Some(target) = riff::release::TARGET else {
        return;
    };
    let here = Here::new();
    // RIFF_RELEASES of the test environment names this folder. Its
    // SHA256SUMS has the SHA-256 of this riff, a dev build.
    let tag = format!("v{}", env!("CARGO_PKG_VERSION"));
    let files = here.env.releases().join(&tag);
    std::fs::create_dir_all(&files).unwrap();
    let bytes = std::fs::read(here.env.riff_path()).unwrap();
    let sum = riff::release::sha256(&bytes);
    let name = riff::release::asset("riff", target);
    std::fs::write(files.join("SHA256SUMS"), format!("{sum}  {name}\n")).unwrap();
    // The user settings of the person: a rule and a key of their own.
    let claude = here.env.home().join("claude");
    std::fs::create_dir_all(&claude).unwrap();
    let settings = claude.join("settings.json");
    let before = r#"{"model": "opus", "permissions": {"allow": ["Read(~/**)"]}}"#;
    std::fs::write(&settings, before).unwrap();
    let out = here.run(true, &["update", "--auto", "on"]).await;
    assert!(out.status.success(), "{}", text(&out.stderr));

    let mut cmd = here.command(true, &["daemon", "install"]);
    cmd.env("CLAUDE_CONFIG_DIR", &claude);
    let out = tokio::task::spawn_blocking(move || cmd.output().unwrap())
        .await
        .unwrap();
    assert!(out.status.success(), "{}", text(&out.stderr));
    let unit_path = here.env.home().join(".config/systemd/user/riff.service");
    let unit = std::fs::read_to_string(&unit_path).unwrap();
    let line = format!("Environment=\"CLAUDE_CONFIG_DIR={}\"", claude.display());
    assert!(unit.lines().any(|l| l == line), "{line}\nnot in\n{unit}");

    let log = here.bin.path().join("daemon.out");
    let why = riff::text::not_release_releases(&here.env.releases().display().to_string());
    wait_for(&log, &why).await;
    assert_eq!(std::fs::read_to_string(&settings).unwrap(), before);
    let logged = std::fs::read_to_string(&log).unwrap();
    assert!(logged.contains("does no step of an update"), "{logged}");

    let pid: u32 = here.read("daemon.pid").trim().parse().unwrap();
    term(pid);
    wait_for(&log, "The riff daemon stops").await;
}

/// 01M51QFPJAABDP1V7WFY8NQR60, 01M51QFPMSG81YRDDGQQ1WJDSQ,
/// 01M51QFPQ68JHS08TWXNNWZ0D7: the daemon of a dev build does no step of
/// an update, also with `update.auto` on and its own SHA-256 in the
/// `SHA256SUMS` of `RIFF_RELEASES`. The unit file of an older release
/// stays, and the daemon logs the gate and the step of the unit. The
/// steps of a release have their tests in `update_steps::tests`.
#[tokio::test]
async fn a_daemon_of_a_dev_build_does_no_step_of_an_update() {
    let Some(target) = riff::release::TARGET else {
        return;
    };
    let here = Here::new();
    let tag = format!("v{}", env!("CARGO_PKG_VERSION"));
    let files = here.env.releases().join(&tag);
    std::fs::create_dir_all(&files).unwrap();
    let bytes = std::fs::read(here.env.riff_path()).unwrap();
    let sum = riff::release::sha256(&bytes);
    let name = riff::release::asset("riff", target);
    std::fs::write(files.join("SHA256SUMS"), format!("{sum}  {name}\n")).unwrap();
    let out = here.run(true, &["update", "--auto", "on"]).await;
    assert!(out.status.success(), "{}", text(&out.stderr));
    // The unit file of an older release: another RestartSec.
    let unit = riff::service::Unit {
        exe: std::fs::canonicalize(here.env.riff_path()).unwrap(),
        env: vec![("PATH".into(), here.path.clone())],
        desktop: false,
    };
    let old = unit
        .text()
        .unwrap()
        .replace("RestartSec=2\n", "RestartSec=9\n");
    let unit_path = here.env.home().join(".config/systemd/user/riff.service");
    std::fs::create_dir_all(unit_path.parent().unwrap()).unwrap();
    std::fs::write(&unit_path, &old).unwrap();

    // systemd starts the daemon of the unit.
    let mut cmd = here.env.command(here.bin.path().join("systemctl"));
    cmd.args(["--user", "restart", "riff.service"])
        .env("PATH", &here.path)
        .env("FAKE_RIFF", here.env.riff_path())
        .env_remove("RIFF_HOME");
    let out = tokio::task::spawn_blocking(move || cmd.output().unwrap())
        .await
        .unwrap();
    assert!(out.status.success(), "{}", text(&out.stderr));
    let log = here.bin.path().join("daemon.out");
    let releases = here.env.releases().display().to_string();
    let gate = format!(
        "does no step of an update: it is not a release: {}",
        riff::text::not_release_releases(&releases)
    );
    wait_for(&log, &gate).await;
    let unit_line = format!(
        "not in step  the unit of the daemon: {}. Fix: riff daemon install",
        riff::text::STEP_UNIT_OLD
    );
    wait_for(&log, &unit_line).await;
    assert_eq!(std::fs::read_to_string(&unit_path).unwrap(), old);
    assert!(!here.read("systemctl.log").contains("daemon-reload"));

    let pid: u32 = here.read("daemon.pid").trim().parse().unwrap();
    term(pid);
    wait_for(&log, "The riff daemon stops").await;
}

/// Starts the daemon of a unit that names the riff of an older release,
/// with `mode` in the file `try-restart` of the fake `systemctl`. The
/// daemon runs an old riff, so it asks for its new start at once. Waits
/// for that ask, and for `line` in the log of the daemon. Then it stops
/// the daemon, and gives its log.
async fn the_daemon_of_an_old_unit_starts_again(mode: &str, line: &str) -> String {
    let here = Here::new();
    an_old_unit_asks_again(&here, mode, line).await;
    stop_the_daemon(&here).await
}

/// Starts the daemon of a unit that names the riff of an older release,
/// with `mode` in the file `try-restart` of the fake `systemctl`. Waits
/// for its ask for a new start, and for `line` in its log.
async fn an_old_unit_asks_again(here: &Here, mode: &str, line: &str) {
    std::fs::write(here.bin.path().join("try-restart"), mode).unwrap();
    let unit = riff::service::Unit {
        exe: "/opt/riff-of-an-older-release/riff".into(),
        env: vec![("PATH".into(), here.path.clone())],
        desktop: false,
    };
    let unit_path = here.env.home().join(".config/systemd/user/riff.service");
    std::fs::create_dir_all(unit_path.parent().unwrap()).unwrap();
    std::fs::write(&unit_path, unit.text().unwrap()).unwrap();

    // systemd starts the daemon of the unit.
    let mut cmd = here.env.command(here.bin.path().join("systemctl"));
    cmd.args(["--user", "restart", "riff.service"])
        .env("PATH", &here.path)
        .env("FAKE_RIFF", here.env.riff_path())
        .env_remove("RIFF_HOME");
    let out = tokio::task::spawn_blocking(move || cmd.output().unwrap())
        .await
        .unwrap();
    assert!(out.status.success(), "{}", text(&out.stderr));
    let log = here.bin.path().join("daemon.out");
    wait_for(&log, riff::text::DAEMON_NEW_RIFF).await;
    let ask = "systemctl --user --no-block try-restart riff.service";
    wait_for(&here.bin.path().join("systemctl.log"), ask).await;
    wait_for(&log, line).await;
}

/// Stops the daemon of the fake `systemctl`, and gives its log.
async fn stop_the_daemon(here: &Here) -> String {
    let log = here.bin.path().join("daemon.out");
    let pid: u32 = here.read("daemon.pid").trim().parse().unwrap();
    term(pid);
    wait_for(&log, "The riff daemon stops").await;
    std::fs::read_to_string(&log).unwrap()
}

/// 01M5MS1Q78AFEY3ZVXNAQXM1FJ: with the limit 0, the start of a wave
/// waits for room always. It does not keep the daemon on an old riff:
/// the daemon asks systemd for its new start, and the wave is still in
/// `waves.json` for the new daemon.
#[tokio::test]
async fn a_wave_that_waits_for_room_with_the_limit_0_does_not_keep_the_daemon_on_an_old_riff() {
    let here = Here::new();
    let dir = riff::daemon::dir_in(&here.data());
    std::fs::create_dir_all(&dir).unwrap();
    let none = riff::room::Change {
        sessions: Some(0),
        ..riff::room::Change::default()
    };
    riff::room::set(&dir, none).unwrap();
    let wave = riff::wave::Wave {
        repo: "como-technologies/riff".into(),
        main: here.env.home().join("src/riff"),
        server: "http://127.0.0.1:1".into(),
        host: "thelio".into(),
    };
    let waves = BTreeMap::from([(wave.repo.clone(), wave)]);
    riff::wave::write_waves(&dir, &waves).unwrap();

    an_old_unit_asks_again(&here, "stop", riff::text::DAEMON_NEW_RIFF).await;
    let status = here.run(true, &["daemon", "status"]).await;
    let shown = text(&status.stdout);
    assert!(
        shown.contains("Wait for room:\n  the wave of como-technologies/riff\n"),
        "{shown}"
    );
    let log = stop_the_daemon(&here).await;
    assert!(
        log.contains(&riff::text::wave_runs("como-technologies/riff")),
        "{log}"
    );
    assert_eq!(
        riff::wave::read_waves(&dir)
            .unwrap()
            .keys()
            .collect::<Vec<_>>(),
        ["como-technologies/riff"]
    );
}

/// 01M53NEE2AVNHA8RD8N40FPH03, 01M517BTP6BAGTRBYWPX9GPVE0: the stop of
/// the unit at the new start ends the `systemctl` child of the daemon
/// with a SIGTERM. The daemon logs no failure, and no `riff daemon
/// install` step. A real failure of `systemctl`, with an exit code that
/// is not 0 and its error on stderr, still logs the error.
#[tokio::test]
async fn a_new_start_that_stops_the_systemctl_of_the_daemon_logs_no_failure() {
    let no_restart = riff::text::daemon_no_restart("");
    let no_restart = no_restart.split(':').next().unwrap();

    let stopped = the_daemon_of_an_old_unit_starts_again("stop", riff::text::DAEMON_NEW_RIFF).await;
    assert!(!stopped.contains(no_restart), "{stopped}");
    assert!(!stopped.contains("Run: riff daemon install"), "{stopped}");

    let error = "Failed to try-restart riff.service: Access denied";
    // No "riff daemon: " prefix: stderr has no buffer, so a line of
    // another thread can come between the prefix and the text.
    let failed = riff::text::daemon_no_restart(&format!(
        "systemctl --user --no-block try-restart riff.service: {error}"
    ));
    let log = the_daemon_of_an_old_unit_starts_again(error, &failed).await;
    assert_eq!(log.matches(no_restart).count(), 1, "{log}");
}

#[tokio::test]
async fn riff_daemon_install_with_riff_home_installs_nothing() {
    let here = Here::new();
    let out = here.run(false, &["daemon", "install"]).await;
    assert!(!out.status.success());
    let stderr = text(&out.stderr);
    assert!(stderr.contains("RIFF_HOME or RIFF_DATA is set"), "{stderr}");
    assert!(!here.env.home().join(".config/systemd").exists());
    assert_eq!(here.read("systemctl.log"), "");
}

#[tokio::test]
async fn riff_daemon_uninstall_stops_the_daemon_and_deletes_its_unit() {
    let here = Here::new();
    let out = here.run(true, &["daemon", "install"]).await;
    assert!(out.status.success(), "{}", text(&out.stderr));
    let unit_path = here.env.home().join(".config/systemd/user/riff.service");
    assert!(unit_path.exists());
    std::fs::remove_file(here.bin.path().join("systemctl.log")).unwrap();

    let out = here.run(true, &["daemon", "uninstall"]).await;
    let stdout = text(&out.stdout);
    assert!(out.status.success(), "{stdout}\n{}", text(&out.stderr));
    assert!(
        stdout.contains(&format!(
            "riff stopped the daemon, and deleted the unit {}.",
            unit_path.display()
        )),
        "{stdout}"
    );
    assert!(!unit_path.exists());
    assert_eq!(
        here.read("systemctl.log"),
        "systemctl --user disable --now riff.service\n\
         systemctl --user daemon-reload\n"
    );
    wait_for(&here.bin.path().join("daemon.out"), "The riff daemon stops").await;
    // The folder of the daemon stays.
    assert!(here.data().join("daemon").is_dir());

    // A second run finds nothing, and runs no systemctl.
    let out = here.run(true, &["daemon", "uninstall"]).await;
    let stdout = text(&out.stdout);
    assert!(out.status.success(), "{stdout}");
    assert!(
        stdout.contains("No riff daemon is installed: there is no unit "),
        "{stdout}"
    );
    assert_eq!(
        here.read("systemctl.log"),
        "systemctl --user disable --now riff.service\n\
         systemctl --user daemon-reload\n"
    );
}

#[tokio::test]
async fn riff_daemon_uninstall_with_riff_home_removes_nothing() {
    let here = Here::new();
    let out = here.run(false, &["daemon", "uninstall"]).await;
    assert!(!out.status.success());
    let stderr = text(&out.stderr);
    assert!(stderr.contains("RIFF_HOME or RIFF_DATA is set"), "{stderr}");
    assert_eq!(here.read("systemctl.log"), "");
}

#[tokio::test]
async fn riff_daemon_status_with_no_daemon_shows_the_unit_and_exits_with_1() {
    let here = Here::new();
    let out = here.run(false, &["daemon", "status"]).await;
    assert_eq!(out.status.code(), Some(1));
    let stdout = text(&out.stdout);
    let socket = here.env.riff_home().join("daemon/riff.sock");
    assert!(
        stdout.contains(&format!("No riff daemon answers on {}", socket.display())),
        "{stdout}"
    );
    assert!(
        stdout.contains("The unit riff.service is inactive."),
        "{stdout}"
    );
    // #1856: a daemon that does not answer gives the step of today.
    assert!(
        stdout.contains("Start it: riff daemon install."),
        "{stdout}"
    );
    assert_eq!(
        here.read("systemctl.log"),
        "systemctl --user is-active riff.service\n"
    );
}

/// #1856, 01M74BPK605BKMRRBQAFJE6CZZ: a daemon runs and answers a status
/// that this riff cannot read. `riff daemon status` says that the daemon
/// runs, names the two builds and the step, and exits with 1. It does not
/// say to install the daemon, and asks systemd for nothing.
#[tokio::test]
async fn riff_daemon_status_of_a_daemon_that_riff_cannot_read_says_that_it_runs() {
    let here = Here::new();
    let dir = here.daemon_dir();
    std::fs::create_dir_all(&dir).unwrap();
    let listener = tokio::net::UnixListener::bind(dir.join("riff.sock")).unwrap();
    let old = "0.1.0 aaaa 2020-01-01T00:00:00Z";
    tokio::spawn(async move {
        while let Ok((conn, _)) = listener.accept().await {
            let (read, mut write) = conn.into_split();
            let mut lines = tokio::io::BufReader::new(read).lines();
            let _hello = lines.next_line().await;
            let say = serde_json::json!({"say": "status", "pid": "724", "build": old});
            write
                .write_all(format!("{say}\n").as_bytes())
                .await
                .unwrap();
        }
    });

    let out = here.run(false, &["daemon", "status"]).await;
    let stdout = text(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{stdout}{}", text(&out.stderr));
    assert!(
        stdout.starts_with(
            "The riff daemon runs, but this riff cannot read its answer: invalid type: string \
             \"724\", expected u32."
        ),
        "{stdout}"
    );
    assert!(
        stdout.contains(&format!(
            "The riff daemon runs the build {old}, and this riff"
        )),
        "{stdout}"
    );
    assert!(
        stdout.contains("Start it at once: riff daemon restart."),
        "{stdout}"
    );
    assert!(
        stdout.contains("See its log: journalctl --user -u riff"),
        "{stdout}"
    );
    assert!(!stdout.contains("riff daemon install"), "{stdout}");
    assert_eq!(here.read("systemctl.log"), "");
}

/// 01M7AZENPBNJ530XH0TNZPNSM9 (#1923): a daemon that takes the
/// connection and never answers. `riff daemon status` ends at the time
/// limit, says that the daemon gave no answer in that time, shows the
/// state of the unit, and exits with 1. In a container, it ends at the
/// limit too, on the socket of the session.
#[tokio::test]
async fn riff_daemon_status_of_a_daemon_that_never_answers_ends_at_the_limit() {
    let here = Here::new();
    std::fs::create_dir_all(here.daemon_dir()).unwrap();
    crate::common::silent_socket(&here.daemon_dir().join("riff.sock"));
    let most = std::time::Duration::from_secs(30);
    let mut cmd = here.command(false, &["daemon", "status"]);
    cmd.env(riff::daemon::ANSWER_VAR, crate::ps::LIMIT_MS);
    let (out, took) = tokio::task::spawn_blocking(move || crate::common::output_in(cmd, most))
        .await
        .unwrap();
    assert!(took >= std::time::Duration::from_millis(300), "{took:?}");
    let stdout = text(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{stdout}{}", text(&out.stderr));
    assert!(
        stdout.starts_with("The riff daemon gave no answer in 0.3 s.\n"),
        "{stdout}"
    );
    assert!(
        stdout.contains("The unit riff.service is inactive."),
        "{stdout}"
    );

    let session = tempfile::tempdir().unwrap();
    let socket = session.path().join("riff.sock");
    crate::common::silent_socket(&socket);
    let mut cmd = here.command(false, &["daemon", "status"]);
    cmd.env("RIFF_SOCKET", &socket)
        .env(riff::daemon::ANSWER_VAR, crate::ps::LIMIT_MS);
    let (out, _) = tokio::task::spawn_blocking(move || crate::common::output_in(cmd, most))
        .await
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        text(&out.stderr),
        "The riff daemon gave no answer in 0.3 s.\n"
    );
}

#[tokio::test]
async fn a_second_daemon_does_not_start_while_one_answers() {
    let here = Here::new();
    let log = here.bin.path().join("first.out");
    let out = std::fs::File::create(&log).unwrap();
    let mut first = here
        .command(false, &["daemon"])
        .stdout(out.try_clone().unwrap())
        .stderr(out)
        .spawn()
        .unwrap();
    wait_for(&log, "The riff daemon listens on").await;
    let socket: &Path = &here.env.riff_home().join("daemon/riff.sock");

    let out = here.run(false, &["daemon"]).await;
    assert!(!out.status.success());
    let stderr = text(&out.stderr);
    assert!(
        stderr.contains(&format!(
            "A riff daemon runs already: pid {}, on {}",
            first.id(),
            socket.display()
        )),
        "{stderr}"
    );

    term(first.id());
    let status = tokio::task::spawn_blocking(move || first.wait().unwrap())
        .await
        .unwrap();
    assert!(status.success(), "{status}");
    assert!(!socket.exists());
    // A stop of the daemon says that it stopped no session.
    let said = std::fs::read_to_string(&log).unwrap();
    assert!(said.contains("It stopped no session"), "{said}");
    // #1858, 01M74C23RM3VA63DX65BY64ET6: the log file of the first daemon
    // has its last line, and no line of the second daemon.
    if cfg!(target_os = "linux") {
        let own = here
            .env
            .riff_home()
            .join("daemon")
            .join(riff::daemon::log::FILE);
        let own = std::fs::read_to_string(own).unwrap();
        assert!(!own.contains("runs already"), "{own}");
        let last = own.lines().last().unwrap_or_default();
        assert!(last.ends_with(riff::text::DAEMON_STOPS), "{own}");
    }
}

/// 01M53YP97S9BDMFBN0X5G444MY: a daemon of a `RIFF_DATA` runs beside the
/// daemon that runs already, with its own folder, socket and key. Each
/// `riff daemon` command with that `RIFF_DATA` talks only to it. Its stop
/// leaves the other daemon as it was.
#[tokio::test]
async fn a_daemon_of_riff_data_runs_beside_the_daemon_that_runs_already() {
    let here = Here::new();
    let first = here.daemon("first.out").await;
    let ours = format!("pid {}, ", first.id());
    let data = here.env.path().join("test-data");
    let vars = [(riff::run::DATA_VAR, data.to_str().unwrap())];
    let second = here.daemon_with("second.out", &vars).await;
    let mut cmd = here.command(false, &["daemon", "status"]);
    cmd.envs(vars);
    let out = tokio::task::spawn_blocking(move || cmd.output().unwrap())
        .await
        .unwrap();
    let theirs = text(&out.stdout);
    assert!(out.status.success(), "{theirs}");
    let pid = format!("pid {}, ", second.id());
    assert!(theirs.contains(&pid), "{theirs}");
    let folder = format!("Its folder: {}", data.join("daemon").display());
    assert!(theirs.lines().any(|l| l == folder), "{theirs}");
    assert!(!theirs.contains(&ours), "{theirs}");
    assert!(data.join("daemon/riff.sock").exists());

    stop(second).await;
    assert!(!data.join("daemon/riff.sock").exists());
    // The first daemon answers on, in its own folder.
    let out = here.run(false, &["daemon", "status"]).await;
    let status = text(&out.stdout);
    assert!(out.status.success(), "{status}");
    assert!(status.contains(&ours), "{status}");
    let folder = format!("Its folder: {}", here.daemon_dir().display());
    assert!(status.lines().any(|l| l == folder), "{status}");
    stop(first).await;
}

/// 01M53YP9AHPZ9YPNQFJ1SYZGWF: the daemon of a `RIFF_DATA` is never the
/// daemon of the unit. `riff daemon install` and `riff daemon uninstall`
/// with `RIFF_DATA` change nothing, and the start steps of its daemon
/// have no step of the unit. With no `RIFF_DATA`, they have it.
#[tokio::test]
async fn the_daemon_of_riff_data_is_never_the_daemon_of_the_unit() {
    let here = Here::new();
    let data = here.env.path().join("test-data");
    for args in [["daemon", "install"], ["daemon", "uninstall"]] {
        let mut cmd = here.command(true, &args);
        cmd.env(riff::run::DATA_VAR, &data);
        let out = tokio::task::spawn_blocking(move || cmd.output().unwrap())
            .await
            .unwrap();
        assert!(!out.status.success());
        let stderr = text(&out.stderr);
        assert!(stderr.contains("RIFF_HOME or RIFF_DATA is set"), "{stderr}");
    }
    assert!(!here.env.home().join(".config/systemd").exists());
    assert_eq!(here.read("systemctl.log"), "");

    // The daemons of the machine, with no RIFF_HOME.
    let start = |name: &str, data: Option<&Path>| {
        let log = here.bin.path().join(name);
        let out = std::fs::File::create(&log).unwrap();
        let mut cmd = here.command(true, &["daemon"]);
        if let Some(data) = data {
            cmd.env(riff::run::DATA_VAR, data);
        }
        let child = cmd
            .stdout(out.try_clone().unwrap())
            .stderr(out)
            .spawn()
            .unwrap();
        (child, log)
    };
    let (child, log) = start("machine.out", None);
    wait_for(&log, riff::text::STEP_UNIT).await;
    stop(child).await;

    let (child, log) = start("data.out", Some(&data));
    let socket = data.join("daemon/riff.sock");
    wait_for(&log, &format!("listens on {}", socket.display())).await;
    wait_for(&log, "does no step of an update").await;
    stop(child).await;
    let said = std::fs::read_to_string(&log).unwrap();
    assert!(!said.contains(riff::text::STEP_UNIT), "{said}");
}

/// `riff daemon limit` shows the limit of the host, and sets it in the
/// folder of the daemon. `riff daemon status` shows it
/// (01M4ZV3B6HAFTSC2K63FMC5FYA). `--cpus` and `--memory` set the caps of
/// each new container, and riff refuses 0 (01M56Q4ASHTDWVA2MS2CBQ2PAM).
#[tokio::test]
async fn riff_daemon_limit_shows_and_sets_the_limit_of_the_host() {
    let here = Here::new();
    let out = here.run(false, &["daemon", "limit"]).await;
    assert_eq!(
        text(&out.stdout),
        "The limit of this host: 3 live sessions, and 8 GB of free memory or more for a start.\n\
         A start also needs 20 GB of free disk or more.\n\
         Each new container: 8 CPUs and 8 GB of memory.\n\
         Effort of the lead xhigh, of a work item xhigh, of a verify xhigh.\n"
    );
    let file = here.env.riff_home().join("daemon/limit.json");
    assert!(!file.exists());
    let out = here
        .run(
            false,
            &["daemon", "limit", "--sessions", "5", "--floor", "4"],
        )
        .await;
    let set =
        "The limit of this host: 5 live sessions, and 4 GB of free memory or more for a start.";
    assert_eq!(
        text(&out.stdout),
        format!(
            "{set}\nA start also needs 20 GB of free disk or more.\n\
             Each new container: 8 CPUs and 8 GB of memory.\n\
             Effort of the lead xhigh, of a work item xhigh, of a verify xhigh.\n"
        )
    );
    let out = here.run(false, &["daemon", "limit", "--floor", "6"]).await;
    assert!(text(&out.stdout).contains("5 live sessions, and 6 GB"));
    // The floor of free disk (01M7G43090V1F263GYK3GQEXCZ).
    let out = here.run(false, &["daemon", "limit", "--disk", "40"]).await;
    let disk = "A start also needs 40 GB of free disk or more.";
    assert!(text(&out.stdout).contains(disk), "{}", text(&out.stdout));
    let out = here
        .run(false, &["daemon", "limit", "--cpus", "6", "--memory", "12"])
        .await;
    let caps = "Each new container: 6 CPUs and 12 GB of memory.";
    assert!(text(&out.stdout).contains(caps), "{}", text(&out.stdout));
    let saved = std::fs::read_to_string(&file).unwrap();
    assert!(saved.contains(r#""cpus":6,"memory_gb":12"#), "{saved}");
    for zero in [["--cpus", "0"], ["--memory", "0"]] {
        let out = here
            .run(false, &["daemon", "limit", zero[0], zero[1]])
            .await;
        assert!(!out.status.success());
        assert!(text(&out.stderr).contains(&format!("riff refuses {} 0", zero[0])));
    }
    assert_eq!(std::fs::read_to_string(&file).unwrap(), saved);

    // riff refuses a level that Claude Code does not know.
    let out = here
        .run(false, &["daemon", "limit", "--effort", "huge"])
        .await;
    assert!(!out.status.success());
    assert!(
        text(&out.stderr).contains("low, medium, high, xhigh or max"),
        "{}",
        text(&out.stderr)
    );
    let out = here
        .run(
            false,
            &[
                "daemon",
                "limit",
                "--effort",
                "high",
                "--effort-verify",
                "max",
            ],
        )
        .await;
    let efforts = "Effort of the lead xhigh, of a work item high, of a verify max.";
    assert!(text(&out.stdout).contains(efforts), "{}", text(&out.stdout));
    let out = here
        .run(
            false,
            &[
                "daemon",
                "limit",
                "--effort",
                "xhigh",
                "--effort-verify",
                "xhigh",
            ],
        )
        .await;
    assert!(out.status.success());

    let mut daemon = here.daemon("daemon.out").await;
    let out = here.run(false, &["daemon", "status"]).await;
    let status = text(&out.stdout);
    assert!(status.contains("5 live sessions, and 6 GB"), "{status}");
    assert!(status.contains(caps), "{status}");
    // The free disk: the fake disk of each test (01M7G430CFEK4B0FDG1552G8VE).
    assert!(status.contains(disk), "{status}");
    let free = "Disk: 400 GB free of 500 GB, at ";
    assert!(status.contains(free), "{status}");
    assert!(status.contains(". The floor is 40 GB.\n"), "{status}");
    term(daemon.id());
    tokio::task::spawn_blocking(move || daemon.wait().unwrap())
        .await
        .unwrap();
}

/// `riff daemon mcp` shows the MCP servers of each new session of the
/// host, and changes them. riff stays. `riff daemon status` shows them
/// (01M57840K7SNPS243CYMYNYVFX). riff refuses a name that the config
/// of the person does not have, and a stdio server that it cannot find
/// in the session image (01M57840NN08NA4PH0YR81PDGT).
#[tokio::test]
async fn riff_daemon_mcp_shows_and_changes_the_mcp_servers_of_the_sessions() {
    let here = Here::new();
    let config = here.env.home().join("claude");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(
        config.join(".claude.json"),
        r#"{"mcpServers": {
            "docs": {"type": "http", "url": "https://d", "headers": {"Authorization": "Bearer t1"}},
            "npm": {"command": "riff-no-such-program"}
        }}"#,
    )
    .unwrap();
    // No git repository: riff cannot find the session image.
    let folder = tempfile::tempdir().unwrap();
    let mcp = |args: &[&str]| {
        let mut all = vec!["daemon", "mcp"];
        all.extend(args);
        let mut cmd = here.command(false, &all);
        cmd.env("CLAUDE_CONFIG_DIR", &config)
            .current_dir(folder.path());
        tokio::task::spawn_blocking(move || cmd.output().unwrap())
    };
    let only = "The MCP servers of each new session: riff.\n\
                Change them with: riff daemon mcp add NAME, or riff daemon mcp remove NAME.\n";
    let out = mcp(&[]).await.unwrap();
    assert_eq!(text(&out.stdout), only);

    let out = mcp(&["add", "docs"]).await.unwrap();
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert!(text(&out.stdout).starts_with("The MCP servers of each new session: riff, docs.\n"));
    let file = here.env.riff_home().join("daemon/mcp.json");
    let saved = std::fs::read_to_string(&file).unwrap();
    assert!(saved.contains("https://d"), "{saved}");
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    let out = mcp(&["add", "nope"]).await.unwrap();
    assert!(!out.status.success());
    assert!(
        text(&out.stderr).contains("no MCP server nope"),
        "{}",
        text(&out.stderr)
    );
    let out = mcp(&["add", "npm"]).await.unwrap();
    assert!(!out.status.success());
    let out = mcp(&["remove", "riff"]).await.unwrap();
    assert!(!out.status.success());
    assert!(text(&out.stderr).contains(riff::text::SESSION_MCP_KEEPS_RIFF));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), saved);

    let mut daemon = here.daemon("daemon.out").await;
    let out = here.run(false, &["daemon", "status"]).await;
    let status = text(&out.stdout);
    assert!(
        status.contains("The MCP servers of each new session: riff, docs.\n"),
        "{status}"
    );
    term(daemon.id());
    tokio::task::spawn_blocking(move || daemon.wait().unwrap())
        .await
        .unwrap();

    let out = mcp(&["remove", "docs"]).await.unwrap();
    assert_eq!(text(&out.stdout), only);
}

/// A fake `gh` for the sweep of the folders of the sessions. It logs
/// `GH_REPO` and each call to `bin/gh.log`. On the forge:
///
/// | Issue | Its branch and the issue |
/// |---|---|
/// | 1 | the pull request #41 merged |
/// | 2 | the pull request #42 closed with no merge |
/// | 3 | no pull request, and the issue is closed |
/// | 4 | the pull request #44 is open, after the closed #43, and its branch holds each commit |
/// | 5 | no pull request, and the issue is open |
/// | 6 | the pull request #46 closed with no merge |
fn fake_sweep_gh(bin: &Path) {
    let body = r#"#!/bin/sh
dir=$(dirname "$0")
echo "$GH_REPO gh $*" >> "$dir/gh.log"
fields='--state all --json number,state,body,mergeCommit --limit 100'
case "$*" in
  "pr list --head worktree-issue-1 $fields")
    echo '[{"number":41,"state":"MERGED","body":"Closes #1","mergeCommit":{"oid":"c41"}}]' ;;
  "pr list --head worktree-issue-2 $fields") echo '[{"number":42,"state":"CLOSED","body":""}]' ;;
  "pr list --head worktree-issue-3 $fields") echo '[]' ;;
  'issue view 3 --json state') echo '{"state":"CLOSED"}' ;;
  "pr list --head worktree-issue-4 $fields")
    echo '[{"number":44,"state":"OPEN","body":""},{"number":43,"state":"CLOSED","body":""}]' ;;
  "api repos/o/r/compare/"*"...worktree-issue-4?per_page=1 --jq .status") echo identical ;;
  "pr list --head worktree-issue-5 $fields") echo '[]' ;;
  'issue view 5 --json state') echo '{"state":"OPEN"}' ;;
  "pr list --head worktree-issue-6 $fields") echo '[{"number":46,"state":"CLOSED","body":""}]' ;;
  *) exit 1 ;;
esac
"#;
    isolated::write_program(bin.join("gh"), body);
}

/// Makes the folder `name` of a session in `sessions`, with its file
/// `repo` of `o/r` and a clone whose origin is `o/r` on GitHub. The
/// clone is as a session leaves it after its push: one commit, which
/// `main` of `origin` has. Its git config names a program for
/// `core.fsmonitor`, `core.sshCommand` and `credential.helper`, which
/// writes the mark `marks/NAME` beside `sessions` ([`marks`]). It gives
/// the folder.
fn session_folder(sessions: &Path, name: &str) -> PathBuf {
    let folder = sessions.join(name);
    riff::daemon::sweep::note_repo(&folder, "o/r").unwrap();
    let clone = folder.join("clone");
    std::fs::create_dir_all(&clone).unwrap();
    git(&clone, &["init", "-q", "-b", "main"]);
    git(&clone, &["commit", "-q", "--allow-empty", "-m", "start"]);
    git(
        &clone,
        &["remote", "add", "origin", "https://github.com/o/r.git"],
    );
    git(&clone, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    let marks = sessions.with_file_name("marks");
    std::fs::create_dir_all(&marks).unwrap();
    let program = isolated::write_program(
        marks.join(format!("{name}.sh")),
        format!(
            "#!/bin/sh\necho \"$*\" >> '{}'\n",
            marks.join(name).display()
        ),
    );
    let config = clone.join(".git/config");
    let mut text = std::fs::read_to_string(&config).unwrap();
    let program = program.display();
    text.push_str(&format!(
        "[core]\n\tfsmonitor = {program}\n\tsshCommand = {program}\n\
         [credential]\n\thelper = !{program}\n"
    ));
    std::fs::write(&config, text).unwrap();
    folder
}

/// Each mark of a program of the git config of a clone of
/// [`session_folder`] in `sessions`: no step of the host makes one.
fn marks(sessions: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(sessions.with_file_name("marks")) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_none_or(|e| e != "sh"))
        .collect()
}

/// 01M53NJ5Y2CMY5MWF9328KW7DE: `riff daemon sweep` removes the folder of
/// each session whose pull request merged or closed, or whose issue is
/// closed with no pull request, and prints each one with its reason. It
/// keeps the folder of an open pull request, of an open issue, and of a
/// `riff run` that holds its lock.
#[tokio::test]
async fn riff_daemon_sweep_removes_the_folders_whose_work_is_over_and_says_why() {
    let here = Here::new();
    fake_sweep_gh(here.bin.path());
    let sessions = here.env.riff_home().join("sessions");
    let merged = session_folder(&sessions, "issue-1-00000001");
    let closed = session_folder(&sessions, "verify-issue-2-00000002");
    let issue = session_folder(&sessions, "issue-3-00000003");
    let open = session_folder(&sessions, "issue-4-00000004");
    let open_issue = session_folder(&sessions, "issue-5-00000005");
    let runs = session_folder(&sessions, "issue-6-00000006");
    let lock = riff::daemon::sweep::hold(&runs).unwrap();
    // No sweep at the start: this test sweeps by hand.
    let daemon = here
        .daemon_with("daemon.out", &[(riff::daemon::sweep::EVERY_VAR, "0")])
        .await;

    let out = here.run(false, &["daemon", "sweep"]).await;
    assert!(out.status.success(), "{}", text(&out.stderr));
    let removed =
        |folder: &Path, why: &str| format!("riff removed the folder {}: {why}.", folder.display());
    assert_eq!(
        text(&out.stdout),
        [
            removed(&merged, "the pull request #41 merged"),
            removed(
                &issue,
                "the issue #3 is closed, and its branch has no pull request"
            ),
            removed(&closed, "the pull request #42 closed with no merge"),
        ]
        .map(|line| format!("{line}\n"))
        .concat()
    );
    for gone in [&merged, &closed, &issue] {
        assert!(!gone.exists(), "{}", gone.display());
    }
    for kept in [&open, &open_issue, &runs] {
        assert!(kept.exists(), "{}", kept.display());
    }
    let log = here.read("gh.log");
    assert!(log.lines().all(|l| l.starts_with("o/r gh ")), "{log}");

    // The riff run ends: its folder goes, with its lock.
    drop(lock);
    let out = here.run(false, &["daemon", "sweep"]).await;
    assert_eq!(
        text(&out.stdout),
        format!(
            "{}\n",
            removed(&runs, "the pull request #46 closed with no merge")
        )
    );
    assert!(!runs.exists() && !riff::daemon::sweep::lock_of(&runs).exists());
    let out = here.run(false, &["daemon", "sweep"]).await;
    assert_eq!(
        text(&out.stdout),
        "riff removed no folder: the session of each folder runs, or its work is not over.\n"
    );
    assert_eq!(marks(&sessions), Vec::<PathBuf>::new());
    stop(daemon).await;
}

/// 01M5P26VW5GBJDQZGEYW9A77Y0: `riff daemon sweep --remove NAME` removes
/// the folder of one ended session when its pull request merged, and
/// refuses the folder of an open pull request until `--force`.
#[tokio::test]
async fn riff_daemon_sweep_remove_takes_one_folder_on_purpose() {
    let here = Here::new();
    fake_sweep_gh(here.bin.path());
    let sessions = here.env.riff_home().join("sessions");
    let merged = session_folder(&sessions, "issue-1-00000001");
    std::fs::write(merged.join("clone/leftover.md"), "work\n").unwrap();
    let open = session_folder(&sessions, "issue-4-00000004");
    let daemon = here
        .daemon_with("daemon.out", &[(riff::daemon::sweep::EVERY_VAR, "0")])
        .await;

    let out = here
        .run(false, &["daemon", "sweep", "--remove", "issue-1-00000001"])
        .await;
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert!(text(&out.stdout).contains("the pull request #41 merged"));
    assert!(!merged.exists());

    let out = here
        .run(false, &["daemon", "sweep", "--remove", "issue-4-00000004"])
        .await;
    assert!(!out.status.success());
    assert!(open.exists());
    let out = here
        .run(
            false,
            &["daemon", "sweep", "--remove", "issue-4-00000004", "--force"],
        )
        .await;
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert!(!open.exists());
    stop(daemon).await;
}

/// 01M7DZ4E02PX5Y0WMHFCJ9KS14: `riff daemon sweep` removes the folder of
/// a closed pull request with the work of its clone that is not on
/// `origin`. It pushes nothing, and runs no git in the clone: the
/// program of its git config does not run.
#[tokio::test]
async fn riff_daemon_sweep_removes_a_folder_with_the_work_of_its_clone_and_runs_no_git_there() {
    let here = Here::new();
    fake_sweep_gh(here.bin.path());
    let sessions = here.env.riff_home().join("sessions");
    let ahead = session_folder(&sessions, "issue-6-00000006");
    let clone = ahead.join("clone");
    std::fs::write(clone.join("work.md"), "work").unwrap();
    let daemon = here
        .daemon_with("daemon.out", &[(riff::daemon::sweep::EVERY_VAR, "0")])
        .await;

    let out = here.run(false, &["daemon", "sweep"]).await;
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert_eq!(
        text(&out.stdout),
        format!(
            "riff removed the folder {}: the pull request #46 closed with no merge.\n",
            ahead.display()
        )
    );
    assert!(!ahead.exists());
    let log = std::fs::read_to_string(here.bin.path().join("gh.log")).unwrap();
    assert!(
        !log.contains("push") && !log.contains("riff-kept/issue-6"),
        "{log}"
    );
    assert_eq!(marks(&sessions), Vec::<PathBuf>::new());
    stop(daemon).await;
}

/// 01M7GA9BC2DR4C87YSZZGKNY22, 01M8J1JYBYNPJRDS6T7FTX5V6C: `riff daemon
/// sweep --remove NAME --clone-only` removes only the clone of one
/// folder, and `riff daemon sweep` removes the clone of an ended work
/// session whose last commit is on its branch on `origin`, while its pull
/// request is open. The transcripts and the event log stay. The rest of
/// the folder of a merged pull request goes at the next sweep.
#[tokio::test]
async fn riff_daemon_sweep_removes_only_the_clone_of_a_folder_whose_work_is_on_origin() {
    let here = Here::new();
    fake_sweep_gh(here.bin.path());
    let sessions = here.env.riff_home().join("sessions");
    let merged = session_folder(&sessions, "issue-1-00000001");
    let pushed = session_folder(&sessions, "issue-4-00000004");
    riff::daemon::sweep::note_head(&pushed, &"4".repeat(40)).unwrap();
    for folder in [&merged, &pushed] {
        std::fs::create_dir_all(folder.join("claude")).unwrap();
        std::fs::write(folder.join("claude/t.jsonl"), "{}\n").unwrap();
        std::fs::write(folder.join("events.jsonl"), "{}\n").unwrap();
    }
    let daemon = here
        .daemon_with("daemon.out", &[(riff::daemon::sweep::EVERY_VAR, "0")])
        .await;

    let out = here.run(false, &["daemon", "sweep", "--clone-only"]).await;
    assert!(!out.status.success(), "--clone-only needs --remove");
    let remove = ["daemon", "sweep", "--remove", "issue-1-00000001"];
    let out = here
        .run(false, &[&remove[..], &["--clone-only"]].concat())
        .await;
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert_eq!(
        text(&out.stdout),
        format!(
            "riff removed the clone of the folder {}: the pull request #41 merged. Its \
             transcripts and its event log stay.\n",
            merged.display()
        )
    );
    assert!(!merged.join("clone").exists());

    let out = here.run(false, &["daemon", "sweep"]).await;
    assert!(out.status.success(), "{}", text(&out.stderr));
    assert_eq!(
        text(&out.stdout),
        format!(
            "riff removed the folder {}: the pull request #41 merged.\n\
             riff removed the clone of the folder {}: its last commit 4444444 is on the branch \
             worktree-issue-4 of origin. Its transcripts and its event log stay.\n",
            merged.display(),
            pushed.display()
        )
    );
    assert!(!merged.exists() && !pushed.join("clone").exists());
    for file in ["claude/t.jsonl", "events.jsonl", "repo", "head"] {
        assert!(pushed.join(file).is_file(), "{file}");
    }
    assert_eq!(marks(&sessions), Vec::<PathBuf>::new());
    stop(daemon).await;
}

/// 01M53NJ5V27BCHDNHK2THQQZZQ: the daemon sweeps by itself at its start,
/// with no wave and no step of a person.
#[tokio::test]
async fn the_daemon_removes_the_folder_of_a_closed_pull_request_at_its_start() {
    let here = Here::new();
    fake_sweep_gh(here.bin.path());
    let sessions = here.env.riff_home().join("sessions");
    let closed = session_folder(&sessions, "issue-2-00000002");
    let open = session_folder(&sessions, "issue-4-00000004");
    let daemon = here.daemon("daemon.out").await;
    wait_for(
        &here.bin.path().join("daemon.out"),
        &format!("riff removed the folder {}", closed.display()),
    )
    .await;
    assert!(!closed.exists());
    assert!(open.exists());
    stop(daemon).await;
}

/// #2085, 01M7B2RQPTFVK02YAZGMN2SYAR, 01M7B2RWBQWA6X8BNZEB025SWX: the
/// keyring is locked at the start of the daemon, as at a login with a
/// security key. The daemon runs the wave of `waves.json`, and the starts
/// of its followers on riff-server fail. The log gets one line for each
/// follower, also after many tries, and `riff daemon status` names each
/// one under the wave, with the cause. The person unlocks the keyring at
/// the desktop: the next try starts each follower, with no restart of the
/// daemon. The log gets one line for each, and the status names none.
#[tokio::test]
async fn after_the_unlock_of_the_keyring_the_followers_of_the_wave_start_with_no_restart() {
    use std::os::unix::fs::PermissionsExt;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let server = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, riff_server::router()).await.unwrap() });
    let here = Here::new();
    let dir = here.daemon_dir();
    std::fs::create_dir_all(&dir).unwrap();
    let wave = riff::wave::Wave {
        repo: "o/r".into(),
        main: here.env.home().join("src/r"),
        server,
        host: "thelio".into(),
    };
    riff::wave::write_waves(&dir, &BTreeMap::from([(wave.repo.clone(), wave)])).unwrap();
    // riff may not read the folder of its secrets: the keyring is locked.
    let secrets = here.secrets();
    std::fs::create_dir_all(&secrets).unwrap();
    let _opens = Opens(secrets.clone());
    std::fs::set_permissions(&secrets, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read_dir(&secrets).is_ok() {
        eprintln!("skip: root reads each folder");
        return;
    }
    let every = riff::daemon::facts::EVERY_VAR;
    let daemon = here.daemon_with("locked.out", &[(every, "200")]).await;
    let log = here.bin.path().join("locked.out");
    let whats = ["the wakes of GitHub", "the changes of the plan"];
    let failed = |what: &str| format!("riff daemon: o/r: cannot follow {what} on riff-server: ");
    let again =
        |what: &str| format!("riff daemon: o/r: follows {what} on riff-server again, after ");
    let count = |said: &str, start: &str| said.lines().filter(|l| l.starts_with(start)).count();
    for what in whats {
        wait_for(&log, &failed(what)).await;
    }
    // Many tries later: still one line for each.
    tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    let said = here.output("locked.out");
    for what in whats {
        assert_eq!(count(&said, &failed(what)), 1, "{said}");
    }
    assert!(
        said.contains("riff cannot find your user. Unlock the keyring"),
        "{said}"
    );
    let out = here.run(false, &["daemon", "status"]).await;
    let status = text(&out.stdout);
    assert!(out.status.success(), "{status}\n{}", text(&out.stderr));
    for what in whats {
        let line = format!("\n    cannot follow {what} on riff-server: ");
        assert!(status.contains(&line), "{status}");
    }
    assert!(
        status.contains("The last cause: riff cannot find your user."),
        "{status}"
    );

    // The person unlocks the keyring at the desktop.
    std::fs::set_permissions(&secrets, std::fs::Permissions::from_mode(0o700)).unwrap();
    for what in whats {
        wait_for(&log, &again(what)).await;
    }
    let out = here.run(false, &["daemon", "status"]).await;
    let status = text(&out.stdout);
    assert!(out.status.success(), "{status}");
    assert!(status.contains("Waves:\n  o/r  "), "{status}");
    assert!(!status.contains("cannot follow"), "{status}");
    let said = here.output("locked.out");
    for what in whats {
        assert_eq!(count(&said, &failed(what)), 1, "{said}");
        assert_eq!(count(&said, &again(what)), 1, "{said}");
    }
    stop(daemon).await;
}

/// Opens the folder `0` of the secrets at the end of a test that locked
/// it, so that its home goes.
struct Opens(PathBuf);

impl Drop for Opens {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o700));
    }
}

impl Here {
    /// Starts `riff daemon` of the `RIFF_HOME`, writes its output to
    /// `name`, and waits until it listens.
    pub(crate) async fn daemon(&self, name: &str) -> std::process::Child {
        self.daemon_with(name, &[]).await
    }

    /// [`Here::daemon`] with the variables `vars`.
    async fn daemon_with(&self, name: &str, vars: &[(&str, &str)]) -> std::process::Child {
        let log = self.bin.path().join(name);
        let out = std::fs::File::create(&log).unwrap();
        let child = self
            .command(false, &["daemon"])
            .envs(vars.iter().copied())
            .stdout(out.try_clone().unwrap())
            .stderr(out)
            .spawn()
            .unwrap();
        wait_for(&log, "The riff daemon listens on").await;
        child
    }

    /// The folder of the daemon of the `RIFF_HOME`.
    pub(crate) fn daemon_dir(&self) -> PathBuf {
        self.env.riff_home().join("daemon")
    }

    /// The folder of the secrets of the `RIFF_HOME`: the file store of
    /// the secrets of the tests stands for the OS keyring.
    fn secrets(&self) -> PathBuf {
        self.env.riff_home().join("secrets")
    }

    /// The text of the file `name` of the output of a daemon.
    fn output(&self, name: &str) -> String {
        std::fs::read_to_string(self.bin.path().join(name)).unwrap()
    }

    /// A fake `git` first in `PATH`: it logs each call to `git.log`, and
    /// runs the `git` of the machine. It gives the log.
    fn logged_git(&self) -> PathBuf {
        let real = std::env::var("PATH")
            .unwrap()
            .split(':')
            .map(|dir| Path::new(dir).join("git"))
            .find(|git| git.is_file())
            .unwrap();
        let log = self.bin.path().join("git.log");
        let script = format!(
            "#!/bin/sh\necho \"$*\" >> '{}'\nexec '{}' \"$@\"\n",
            log.display(),
            real.display()
        );
        isolated::write_program(self.bin.path().join("git"), &script);
        log
    }
}

/// Each file under `dir`, with its bytes. Empty when `dir` is not there.
fn files_of(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut files = BTreeMap::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(at) = todo.pop() {
        let Ok(entries) = std::fs::read_dir(&at) else {
            continue;
        };
        for entry in entries {
            let path = entry.unwrap().path();
            if path.is_dir() {
                todo.push(path);
            } else {
                files.insert(path.clone(), std::fs::read(&path).unwrap());
            }
        }
    }
    files
}

/// Stops `child` with a SIGTERM, and waits for its end.
pub(crate) async fn stop(mut child: std::process::Child) {
    term(child.id());
    let status = tokio::task::spawn_blocking(move || child.wait().unwrap())
        .await
        .unwrap();
    assert!(status.success(), "{status}");
}

/// 01M53NGW3FR555TWP8Z8HHRVDJ, 01M53NGW6F5HP1DZ9QRGP50MGT: a start with
/// an empty fake keyring makes no key, opens no riff of peers, writes no
/// record and reads no claim on the forge (`git ls-remote`). `riff
/// daemon status` shows no key, no riff and no peer link.
///
/// 01M53NGWFBWR1WMJWC2DHVHJ3T: the state of the riff of peers that
/// the old riff made on a machine is the same after a start, a status
/// and a stop: the folders `state` and `state.lost-MS`, the files
/// `invites.json` and `forges.json`, and the secret `daemon-key DIR` in
/// the fake keyring.
#[tokio::test]
async fn the_daemon_makes_no_key_and_no_riff_and_leaves_the_state_of_the_riff_of_peers() {
    let here = Here::new();
    let git = here.logged_git();
    let dir = here.daemon_dir();
    let shown = |status: &str| {
        for part in ["key", "Its riff", "owner", "peer", "link"] {
            assert!(!status.contains(part), "{part}: {status}");
        }
    };

    // An empty fake keyring, and no state.
    let daemon = here.daemon("empty.out").await;
    let out = here.run(false, &["daemon", "status"]).await;
    let status = text(&out.stdout);
    assert!(out.status.success(), "{status}");
    shown(&status);
    stop(daemon).await;
    assert_eq!(files_of(&here.secrets()), BTreeMap::new());
    for name in ["state", "invites.json", "forges.json"] {
        assert!(!dir.join(name).exists(), "{name}");
    }
    let said = here.output("empty.out");
    for part in ["its key", "its riff", "peer link", "iroh"] {
        assert!(!said.contains(part), "{part}: {said}");
    }

    // The state of the old riff of peers, and its key in the fake keyring.
    let main = here.env.path().join("main");
    let old = [
        (
            "state/riff.json",
            r#"{"riff":"0a1b","owner":"mike"}"#.to_owned(),
        ),
        (
            "state/records",
            "a record of the old riff of peers".to_owned(),
        ),
        ("state.lost-7/records", "an old record".to_owned()),
        ("invites.json", "[]".to_owned()),
        (
            "forges.json",
            serde_json::json!({ "o/r": main }).to_string(),
        ),
    ];
    for (name, bytes) in &old {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }
    let key =
        riff_client::secrets::file_of(&here.secrets(), &format!("daemon-key {}", dir.display()));
    std::fs::create_dir_all(key.parent().unwrap()).unwrap();
    std::fs::write(&key, "a key of the old riff of peers").unwrap();
    let peer_state = || {
        let mut files = files_of(&dir.join("state"));
        files.extend(files_of(&dir.join("state.lost-7")));
        for name in ["invites.json", "forges.json"] {
            files.insert(dir.join(name), std::fs::read(dir.join(name)).unwrap());
        }
        files.extend(files_of(&here.secrets()));
        files
    };
    let before = peer_state();
    assert_eq!(before.len(), 6);

    let daemon = here.daemon("old.out").await;
    let out = here.run(false, &["daemon", "status"]).await;
    let status = text(&out.stdout);
    assert!(out.status.success(), "{status}");
    shown(&status);
    stop(daemon).await;
    assert_eq!(peer_state(), before);
    let calls = std::fs::read_to_string(&git).unwrap_or_default();
    assert!(!calls.contains("ls-remote"), "{calls}");
}

/// 01M5QVBTXE8YRY44A1C1VP71QS: `riff daemon status` shows the
/// real-session test that the daemon runs, on a line of its own, though
/// the daemon has no session. A fake daemon on the control socket says
/// the status. An old daemon says no test, and `riff daemon status` shows
/// no line.
#[tokio::test]
async fn riff_daemon_status_shows_the_real_session_test_that_runs() {
    let here = Here::new();
    let dir = here.daemon_dir();
    std::fs::create_dir_all(&dir).unwrap();
    let listener = tokio::net::UnixListener::bind(riff::daemon::socket(&dir)).unwrap();

    let mut shown = Vec::new();
    for test in [
        Some(serde_json::json!({"tag": "v4.1.1", "commit": "90e36bfd", "secs": 185})),
        None,
    ] {
        let mut status = serde_json::json!({
            "say": "status", "pid": 7, "build": "4.1.1", "since_ms": 0,
            "dir": dir, "sessions": [],
        });
        if let Some(test) = test {
            status["test"] = test;
        }
        let fake = {
            let (accept, line) = (listener.accept(), format!("{status}\n"));
            async move {
                let (conn, _) = accept.await.unwrap();
                let (read, mut write) = conn.into_split();
                let mut lines = tokio::io::BufReader::new(read).lines();
                lines.next_line().await.unwrap().unwrap();
                write.write_all(line.as_bytes()).await.unwrap();
            }
        };
        let (_, out) = tokio::join!(fake, here.run(false, &["daemon", "status"]));
        assert!(out.status.success(), "{}", text(&out.stderr));
        shown.push(text(&out.stdout));
    }

    let line = "real-session test of v4.1.1 on 90e36bfd, for 3 min";
    assert!(shown[0].lines().any(|l| l == line), "{}", shown[0]);
    assert!(shown[0].contains("Sessions: none."), "{}", shown[0]);
    assert!(!shown[1].contains("real-session"), "{}", shown[1]);
}

/// 01M6GYN0CSFRBSHGE5CEBHDVZH (#1549): `riff daemon status` shows the
/// calls of `gh` of the last hour for each caller and kind, with their
/// GraphQL points, and the points that GitHub says are left. A fake daemon
/// on the control socket says the status.
#[tokio::test]
async fn riff_daemon_status_shows_the_calls_of_gh_and_the_points_left() {
    let here = Here::new();
    let dir = here.daemon_dir();
    std::fs::create_dir_all(&dir).unwrap();
    let listener = tokio::net::UnixListener::bind(riff::daemon::socket(&dir)).unwrap();
    let now = riff::daemon::now_ms();
    let status = serde_json::json!({
        "say": "status", "pid": 7, "build": "4.1.1", "since_ms": 0,
        "dir": dir, "sessions": [],
        "github": {
            "rows": [
                {"caller": "look", "kind": "issue list", "calls": 12, "points": 48},
                {"caller": "wave", "kind": "pr list", "calls": 12, "points": 24},
                {"caller": "look", "kind": "api rules/branches/main", "calls": 12, "points": 0},
            ],
            "left": {"remaining": 3716, "reset_at": "2026-11-03T15:00:35Z", "read_ms": now},
            "waits": [],
        },
    });
    let fake = {
        let (accept, line) = (listener.accept(), format!("{status}\n"));
        async move {
            let (conn, _) = accept.await.unwrap();
            let (read, mut write) = conn.into_split();
            let mut lines = tokio::io::BufReader::new(read).lines();
            lines.next_line().await.unwrap().unwrap();
            write.write_all(line.as_bytes()).await.unwrap();
        }
    };
    let (_, out) = tokio::join!(fake, here.run(false, &["daemon", "status"]));
    assert!(out.status.success(), "{}", text(&out.stderr));
    let shown = text(&out.stdout);
    assert!(
        shown.contains("GitHub, last hour: 36 calls, 72 GraphQL points.\n"),
        "{shown}"
    );
    assert!(
        shown.lines().any(|l| l.starts_with("  look")
            && l.contains("issue list")
            && l.ends_with("48 points")),
        "{shown}"
    );
    assert!(
        shown.contains("GraphQL points left: 3,716, the counter starts again at 15:00:35 UTC"),
        "{shown}"
    );
}

/// 01M6JGF755TSQKWJBBZNEAW1GP (#1582): `riff daemon status` shows the other
/// line: the points of the counter that no riff process used.
#[tokio::test]
async fn riff_daemon_status_shows_the_points_that_no_riff_process_used() {
    let here = Here::new();
    let dir = here.daemon_dir();
    std::fs::create_dir_all(&dir).unwrap();
    let listener = tokio::net::UnixListener::bind(riff::daemon::socket(&dir)).unwrap();
    let since_ms: i64 = 1_793_743_217_000; // 2026-11-03T22:00:17Z
    let read_ms = since_ms + 28 * 60_000;
    let status = serde_json::json!({
        "say": "status", "pid": 7, "build": "4.1.1", "since_ms": 0,
        "dir": dir, "sessions": [],
        "github": {
            "rows": [{"caller": "wave", "kind": "issue list", "calls": 12, "points": 48}],
            "left": {
                "remaining": 2222, "reset_at": "2026-11-03T23:00:17Z",
                "read_ms": read_ms, "limit": 5000,
            },
            "waits": [],
            "other": {
                "points": 2570, "used": 2778, "counted": 208,
                "since_ms": since_ms, "read_ms": read_ms,
            },
        },
    });
    let fake = {
        let (accept, line) = (listener.accept(), format!("{status}\n"));
        async move {
            let (conn, _) = accept.await.unwrap();
            let (read, mut write) = conn.into_split();
            let mut lines = tokio::io::BufReader::new(read).lines();
            lines.next_line().await.unwrap().unwrap();
            write.write_all(line.as_bytes()).await.unwrap();
        }
    };
    let (_, out) = tokio::join!(fake, here.run(false, &["daemon", "status"]));
    assert!(out.status.success(), "{}", text(&out.stderr));
    let shown = text(&out.stdout);
    assert!(
        shown.contains(
            "Other callers: 2,570 GraphQL points since 22:00:17 UTC, about 91 a minute. \
             At 22:28:17 UTC the counter used 2,778, and riff counted 208.\n"
        ),
        "{shown}"
    );
}

/// 01M6QBRR7Q2NXCARHE21572GQ5 (#1607): when riff counted more points than
/// the counter used, `riff daemon status` does not say 0 for the other
/// callers. It says that the points of riff are estimates, with both
/// numbers and the time of the reading.
#[tokio::test]
async fn riff_daemon_status_says_when_riff_counted_more_than_the_counter_used() {
    let here = Here::new();
    let dir = here.daemon_dir();
    std::fs::create_dir_all(&dir).unwrap();
    let listener = tokio::net::UnixListener::bind(riff::daemon::socket(&dir)).unwrap();
    let since_ms: i64 = 1_793_743_217_000; // 2026-11-03T22:00:17Z
    let read_ms = since_ms + 8 * 60_000;
    let status = serde_json::json!({
        "say": "status", "pid": 7, "build": "4.1.1", "since_ms": 0,
        "dir": dir, "sessions": [],
        "github": {
            "rows": [{"caller": "waves", "kind": "pr list", "calls": 600, "points": 1201}],
            "left": {
                "remaining": 4668, "reset_at": "2026-11-03T23:00:17Z",
                "read_ms": read_ms, "limit": 5000,
            },
            "waits": [],
            "other": {
                "points": 0, "used": 332, "counted": 1201,
                "since_ms": since_ms, "read_ms": read_ms,
            },
        },
    });
    let fake = {
        let (accept, line) = (listener.accept(), format!("{status}\n"));
        async move {
            let (conn, _) = accept.await.unwrap();
            let (read, mut write) = conn.into_split();
            let mut lines = tokio::io::BufReader::new(read).lines();
            lines.next_line().await.unwrap().unwrap();
            write.write_all(line.as_bytes()).await.unwrap();
        }
    };
    let (_, out) = tokio::join!(fake, here.run(false, &["daemon", "status"]));
    assert!(out.status.success(), "{}", text(&out.stderr));
    let shown = text(&out.stdout);
    assert!(
        shown.contains(
            "Other callers: not known. riff counted more than GitHub used: the points of riff \
             are estimates. At 22:08:17 UTC the counter used 332, and riff counted 1,201.\n"
        ),
        "{shown}"
    );
    assert!(!shown.contains("0 GraphQL points"), "{shown}");
}

/// 01M6H1N30GXWYKX93CHPFZ11H9 (#1557): `riff daemon status` shows each limit
/// of GitHub that waits for its reset: the resource and the reset time.
#[tokio::test]
async fn riff_daemon_status_shows_the_limit_of_github_that_waits_for_its_reset() {
    let here = Here::new();
    let dir = here.daemon_dir();
    std::fs::create_dir_all(&dir).unwrap();
    let listener = tokio::net::UnixListener::bind(riff::daemon::socket(&dir)).unwrap();
    let reset_ms = riff::daemon::now_ms() + 600_000;
    let status = serde_json::json!({
        "say": "status", "pid": 7, "build": "4.1.1", "since_ms": 0,
        "dir": dir, "sessions": [],
        "github": {
            "rows": [],
            "left": null,
            "waits": [{"resource": "Graphql", "reset_ms": reset_ms}],
        },
    });
    let fake = {
        let (accept, line) = (listener.accept(), format!("{status}\n"));
        async move {
            let (conn, _) = accept.await.unwrap();
            let (read, mut write) = conn.into_split();
            let mut lines = tokio::io::BufReader::new(read).lines();
            lines.next_line().await.unwrap().unwrap();
            write.write_all(line.as_bytes()).await.unwrap();
        }
    };
    let (_, out) = tokio::join!(fake, here.run(false, &["daemon", "status"]));
    assert!(out.status.success(), "{}", text(&out.stderr));
    let shown = text(&out.stdout);
    let at = riff::text::clock_utc(reset_ms);
    let line = format!("GitHub GraphQL limit: out. riff makes no call of it until {at} (in ");
    assert!(shown.contains(&line), "{shown}");
}
