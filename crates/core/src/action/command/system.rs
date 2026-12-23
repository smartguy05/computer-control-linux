//! Disks, running programs, power, services, other users, and the commands
//! that only show something.

use super::paths;
use super::programs::{check_outside, operands};
use super::{Ctx, Found, Warning};

/// What `echo` says: a write into a file says what it writes instead.
pub(super) const SHOW_TEXT: &str = "show some text";

pub(super) fn found(name: &str, args: &[String], ctx: &mut Ctx) -> Option<Found> {
    let ops = operands(args, matches!(name, "taskkill" | "format" | "shutdown"));
    Some(match name {
        "dd" => {
            let to = args.iter().find_map(|a| a.strip_prefix("of="));
            match to {
                Some(t) if paths::is_disk(t) => {
                    Found::known("write a disk image to a disk").warn(Warning::ErasesDisk)
                }
                Some(t) => {
                    let mut f =
                        Found::known(format!("copy raw data to {}", paths::name(t, ctx.home)))
                            .warn(Warning::Overwrites);
                    check_outside(&[t], ctx, &mut f);
                    f
                }
                None => Found::known("copy raw data"),
            }
        }
        n if n.starts_with("mkfs")
            || matches!(
                n,
                "fdisk"
                    | "sfdisk"
                    | "cfdisk"
                    | "parted"
                    | "wipefs"
                    | "sgdisk"
                    | "gdisk"
                    | "diskpart"
                    | "format"
                    | "format-volume"
                    | "clear-disk"
                    | "blkdiscard"
            ) =>
        {
            Found::known("erase and format a disk").warn(Warning::ErasesDisk)
        }
        "kill" | "pkill" | "killall" | "taskkill" | "stop-process" | "spps" | "xkill"
        | "tskill" => Found::known("close a running program").warn(Warning::StopsPrograms),
        "shutdown" | "reboot" | "poweroff" | "halt" | "restart-computer" | "stop-computer"
        | "init" | "telinit" => {
            Found::known("turn off or restart the computer").warn(Warning::Restarts)
        }
        "systemctl" | "service" | "loginctl" => match ops.first().copied().unwrap_or("") {
            "reboot" | "poweroff" | "halt" | "kexec" | "soft-reboot" => {
                Found::known("turn off or restart the computer").warn(Warning::Restarts)
            }
            "suspend" | "hibernate" | "hybrid-sleep" | "lock-session" => {
                Found::known("put the computer to sleep")
            }
            "status" | "list-units" | "list-unit-files" | "is-active" | "is-enabled" | "show"
            | "cat" => Found::known("show the state of the computer's services"),
            "" => Found::known("show the state of the computer's services"),
            _ => Found::known("start or stop one of the computer's services"),
        },
        "su" => {
            let mut f = match args.iter().position(|a| a == "-c" || a == "--command") {
                Some(at) => Found {
                    known: true,
                    lines: args.get(at + 1).cloned().into_iter().collect(),
                    ..Found::default()
                },
                None => Found::known("become another user"),
            };
            f.warnings.insert(Warning::Admin);
            f
        }
        "runas" => {
            // `runas /user:Administrator "cmd …"`: the quoted command runs.
            let line = args.iter().rev().find(|a| !a.starts_with('/')).cloned();
            let mut f = Found {
                known: true,
                lines: line.into_iter().collect(),
                ..Found::default()
            };
            f.warnings.insert(Warning::Admin);
            f
        }
        "crontab" | "at" | "schtasks" | "register-scheduledtask" => {
            Found::known("set a program to run by itself later").warn(Warning::RunsProgram)
        }
        "df" | "du" | "lsblk" | "ncdu" | "get-psdrive" | "get-volume" => {
            Found::known("show how much disk space is used")
        }
        "free" => Found::known("show how much memory is used"),
        "ps" | "top" | "htop" | "btop" | "tasklist" | "get-process" | "gps" | "pgrep" => {
            Found::known("show the running programs")
        }
        "ping" | "traceroute" | "tracert" | "test-netconnection" | "mtr" => {
            Found::known("check the internet connection")
        }
        "ip" | "ifconfig" | "ipconfig" | "nmcli" | "hostname" | "whoami" | "id" | "uname"
        | "date" | "uptime" | "lsb_release" | "neofetch" | "fastfetch" | "which" | "whereis"
        | "where" | "get-command" | "systeminfo" | "lscpu" | "lspci" | "lsusb" | "env"
        | "printenv" | "history" | "man" | "help" | "get-help" | "file" | "stat" | "ver" | "wc" => {
            Found::known("show some information")
        }
        "echo" | "printf" | "write-host" | "write-output" => Found::known(SHOW_TEXT),
        // `alias ls='rm -rf ~'`: what it will run is looked at.
        "alias" | "set-alias" => Found {
            lines: args
                .iter()
                .filter_map(|a| a.split_once('=').map(|(_, v)| v.to_string()))
                .collect(),
            ..Found::known("change what a command does")
        }
        .warn(Warning::RunsProgram),
        "clear" | "cls" | "reset" | "clear-host" => Found::known("clear the screen"),
        "exit" | "logout" => Found::known("close the terminal"),
        "sleep" | "wait" | "start-sleep" | "true" | "false" | ":" | "read" => Found {
            known: true,
            ..Found::default()
        },
        _ => return None,
    })
}
