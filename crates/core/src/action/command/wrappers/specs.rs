//! Each wrapper's options: which take a value, and the words before its
//! program.

/// One wrapper's options.
pub(super) struct Spec {
    pub names: &'static [&'static str],
    /// Short options without a value, and with one (`-u root`, `-uroot`).
    pub flags: &'static str,
    pub valued: &'static str,
    pub long_flags: &'static [&'static str],
    pub long_valued: &'static [&'static str],
    /// Every `--long` option is known (firejail's hundreds, all `--x=y`).
    pub any_long: bool,
    /// A number as an option (`nice -5`).
    pub numbers: bool,
    /// Words before the program that are not options (`timeout`'s duration).
    pub operands: usize,
    /// It runs the program as the administrator.
    pub admin: bool,
}

const NONE: Spec = Spec {
    names: &[],
    flags: "",
    valued: "",
    long_flags: &[],
    long_valued: &[],
    any_long: false,
    numbers: false,
    operands: 0,
    admin: false,
};

pub(super) const SPECS: &[Spec] = &[
    Spec {
        names: &["sudo"],
        flags: "AbEeHiKklnPSsVv",
        valued: "ugpCDrtUhTR",
        long_flags: &[
            "--askpass",
            "--background",
            "--bell",
            "--edit",
            "--help",
            "--set-home",
            "--login",
            "--remove-timestamp",
            "--reset-timestamp",
            "--list",
            "--non-interactive",
            "--preserve-groups",
            "--stdin",
            "--shell",
            "--version",
            "--validate",
            "--preserve-env",
        ],
        long_valued: &[
            "--close-from",
            "--chdir",
            "--group",
            "--host",
            "--prompt",
            "--chroot",
            "--role",
            "--type",
            "--command-timeout",
            "--other-user",
            "--user",
        ],
        admin: true,
        ..NONE
    },
    Spec {
        names: &["doas"],
        flags: "nsL",
        valued: "uC",
        admin: true,
        ..NONE
    },
    Spec {
        names: &["pkexec"],
        long_flags: &[
            "--disable-internal-agent",
            "--keep-cwd",
            "--help",
            "--version",
        ],
        long_valued: &["--user"],
        admin: true,
        ..NONE
    },
    Spec {
        names: &["run0"],
        valued: "ugD",
        long_flags: &["--no-ask-password", "--slice-inherit", "--via-shell"],
        long_valued: &[
            "--user",
            "--group",
            "--chdir",
            "--setenv",
            "--unit",
            "--property",
            "--description",
            "--slice",
            "--nice",
            "--machine",
            "--background",
        ],
        admin: true,
        ..NONE
    },
    Spec {
        names: &["gsudo"],
        flags: "nwksd",
        valued: "ui",
        long_flags: &[
            "--new", "--wait", "--direct", "--copyns", "--copyev", "--system",
        ],
        long_valued: &["--user", "--integrity"],
        admin: true,
        ..NONE
    },
    Spec {
        names: &["nohup", "builtin", "busybox"],
        ..NONE
    },
    Spec {
        names: &["time"],
        flags: "pvaq",
        valued: "fo",
        long_flags: &["--portability", "--verbose", "--append", "--quiet"],
        long_valued: &["--format", "--output"],
        ..NONE
    },
    Spec {
        names: &["command"],
        flags: "pvV",
        ..NONE
    },
    Spec {
        names: &["exec"],
        flags: "cl",
        valued: "a",
        ..NONE
    },
    Spec {
        names: &["stdbuf"],
        valued: "ioe",
        long_valued: &["--input", "--output", "--error"],
        ..NONE
    },
    Spec {
        names: &["nice"],
        valued: "n",
        long_valued: &["--adjustment"],
        numbers: true,
        ..NONE
    },
    Spec {
        names: &["ionice"],
        flags: "t",
        valued: "cnpPu",
        long_flags: &["--ignore"],
        long_valued: &["--class", "--classdata", "--pid", "--pgid", "--uid"],
        ..NONE
    },
    Spec {
        names: &["timeout"],
        flags: "v",
        valued: "sk",
        long_flags: &["--preserve-status", "--foreground", "--verbose"],
        long_valued: &["--signal", "--kill-after"],
        operands: 1,
        ..NONE
    },
    Spec {
        names: &["setsid"],
        flags: "cfw",
        long_flags: &["--ctty", "--fork", "--wait"],
        ..NONE
    },
    Spec {
        names: &["chrt"],
        flags: "abdefimoprRv",
        valued: "TPD",
        long_valued: &["--sched-runtime", "--sched-period", "--sched-deadline"],
        operands: 1,
        ..NONE
    },
    Spec {
        names: &["taskset"],
        flags: "acp",
        long_flags: &["--all-tasks", "--cpu-list", "--pid"],
        operands: 1,
        ..NONE
    },
    Spec {
        names: &["flock"],
        flags: "sxenouF",
        valued: "wEc",
        long_flags: &[
            "--shared",
            "--exclusive",
            "--unlock",
            "--nonblock",
            "--close",
            "--no-fork",
            "--verbose",
        ],
        long_valued: &["--timeout", "--conflict-exit-code", "--command"],
        operands: 1,
        ..NONE
    },
    Spec {
        names: &["chroot"],
        long_flags: &["--skip-chdir"],
        long_valued: &["--userspec", "--groups"],
        operands: 1,
        ..NONE
    },
    Spec {
        names: &["nsenter"],
        flags: "amuinpUCTrwFZ",
        valued: "tSG",
        long_flags: &[
            "--all",
            "--mount",
            "--uts",
            "--ipc",
            "--net",
            "--pid",
            "--user",
            "--cgroup",
            "--time",
            "--preserve-credentials",
            "--no-fork",
            "--follow-context",
            "--root",
            "--wd",
        ],
        long_valued: &["--target", "--setuid", "--setgid"],
        admin: true,
        ..NONE
    },
    Spec {
        names: &["firejail"],
        any_long: true,
        ..NONE
    },
    Spec {
        names: &["systemd-run"],
        flags: "rtPqGSd",
        valued: "upEHM",
        long_flags: &[
            "--user",
            "--system",
            "--scope",
            "--remain-after-exit",
            "--pty",
            "--pipe",
            "--quiet",
            "--collect",
            "--shell",
            "--wait",
            "--same-dir",
            "--no-block",
            "--no-ask-password",
            "--send-sighup",
            "--expand-environment",
        ],
        long_valued: &[
            "--unit",
            "--property",
            "--description",
            "--slice",
            "--setenv",
            "--uid",
            "--gid",
            "--nice",
            "--working-directory",
            "--on-active",
            "--on-boot",
            "--on-startup",
            "--on-unit-active",
            "--on-unit-inactive",
            "--on-calendar",
            "--on-clock-change",
            "--on-timezone-change",
            "--timer-property",
            "--path-property",
            "--socket-property",
            "--service-type",
            "--host",
            "--machine",
        ],
        ..NONE
    },
    Spec {
        names: &["watch"],
        flags: "bcdeghtpwrx",
        valued: "nq",
        long_flags: &[
            "--beep",
            "--color",
            "--no-color",
            "--errexit",
            "--chgexit",
            "--no-title",
            "--precise",
            "--no-wrap",
            "--no-rerun",
            "--exec",
            "--differences",
        ],
        long_valued: &["--interval", "--equexit"],
        ..NONE
    },
    Spec {
        names: &["script"],
        flags: "aefqh",
        valued: "cEoTIOBm",
        long_flags: &[
            "--append", "--return", "--flush", "--force", "--quiet", "--timing",
        ],
        long_valued: &[
            "--command",
            "--echo",
            "--output-limit",
            "--log-io",
            "--log-in",
            "--log-out",
            "--log-timing",
            "--logging-format",
        ],
        ..NONE
    },
    Spec {
        names: &["ssh"],
        flags: "46AaCfGgKkMNnqsTtVvXxYy",
        valued: "BbcDEeFIiJLlmOopQRSWw",
        operands: 1,
        ..NONE
    },
    Spec {
        names: &["env"],
        flags: "i0v",
        valued: "uCSP",
        long_flags: &[
            "--ignore-environment",
            "--null",
            "--debug",
            "--default-signal",
            "--ignore-signal",
            "--block-signal",
            "--list-signal-handling",
        ],
        long_valued: &["--unset", "--chdir", "--split-string"],
        ..NONE
    },
];
