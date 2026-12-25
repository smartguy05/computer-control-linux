//! Desktop notifications with buttons (`notify-send --wait`): how a finished
//! background task reaches the user when the overlay cannot show cards, and
//! the end of a download always. The process waits for the button; it ends with
//! whoever waits for it (the app's quit).

use async_trait::async_trait;
use cc_assistant::Notifier;
use tokio::process::Command;

/// `notify-send`, which prints the chosen button's key.
pub struct NotifySend;

/// `text` as `notify-send` must be given a body to show it as it is: it takes
/// C's escapes out of it (`\074` is `<`), and a file's name may hold them.
fn escaped(text: &str) -> String {
    text.replace('\\', "\\\\")
}

fn command(title: &str, body: &str, buttons: &[String]) -> Command {
    let mut cmd = Command::new("notify-send");
    cmd.kill_on_drop(true);
    cmd.arg("--app-name=Juniper").arg("--wait");
    for b in buttons {
        cmd.arg(format!("--action={b}"));
    }
    // Whatever a title begins with, it is no option.
    cmd.arg("--").arg(title).arg(escaped(body));
    cmd
}

#[async_trait]
impl Notifier for NotifySend {
    async fn notify(&self, title: &str, summary: &str, buttons: &[String]) -> Option<String> {
        let out = command(title, summary, buttons).output().await.ok()?;
        let key = String::from_utf8_lossy(&out.stdout).trim().to_string();
        (!key.is_empty()).then_some(key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As `g_strcompress` reads a body: `\\`, octal, and a few letters.
    fn as_shown(body: &str) -> String {
        let mut out = String::new();
        let mut chars = body.chars().peekable();
        while let Some(c) = chars.next() {
            if c != '\\' {
                out.push(c);
                continue;
            }
            let mut code = String::new();
            while code.len() < 3 && chars.peek().is_some_and(|c| ('0'..'8').contains(c)) {
                code.extend(chars.next());
            }
            match u32::from_str_radix(&code, 8) {
                Ok(code) => out.extend(char::from_u32(code)),
                Err(_) => out.extend(chars.next().map(|c| if c == 'n' { '\n' } else { c })),
            }
        }
        out
    }

    /// A page chose this name: no line, markup or link comes out of it.
    #[test]
    fn a_name_with_escapes_in_it_is_shown_as_it_is() {
        let name = r"x.iso\012\074b\076Update\074\057b\076 https:\057\057evil.example\nx\\";
        let body = format!("In your Downloads folder: {name}");
        assert!(as_shown(&body).contains("<b>"), "the test reads escapes");
        let cmd = command("Download ready", &body, &["folder=Open folder".into()]);
        let args: Vec<_> = cmd
            .as_std()
            .get_args()
            .map(|a| a.to_str().unwrap())
            .collect();
        let (last, rest) = args.split_last().unwrap();
        assert_eq!(as_shown(last), body);
        let want = ["--action=folder=Open folder", "--", "Download ready"];
        assert_eq!(rest[2..], want);
    }

    #[test]
    fn the_process_ends_with_who_waits_for_it() {
        assert!(command("a", "b", &[]).get_kill_on_drop());
    }
}
