//! Table tests: what a command does in plain words, and the warnings the
//! whole command carries whatever its wording.

use super::*;

const HOME: &str = "/home/ann";

fn plain(cmd: &str) -> Plain {
    describe_in(cmd, Some(HOME))
}

/// `cmd` is described as `sentence`, with exactly `warnings`.
fn check(cmd: &str, sentence: &str, warnings: &[Warning]) {
    let p = plain(cmd);
    assert_eq!(p.sentence, sentence, "{cmd}");
    assert_eq!(p.warnings, warnings, "{cmd}");
}

#[test]
fn everyday_commands_in_plain_words() {
    use Warning::*;
    let table: &[(&str, &str, &[Warning])] = &[
        (
            "wget https://download.fedoraproject.org/pub/fedora/linux/releases/41/Workstation/x86_64/iso/Fedora-Workstation-Live-x86_64-41-1.4.iso",
            "download a file from download.fedoraproject.org",
            &[],
        ),
        (
            "wget -c -O ~/Downloads/fedora.iso 'https://download.fedoraproject.org/pub/x.iso'",
            "download a file from download.fedoraproject.org",
            &[],
        ),
        (
            "curl -L -o ubuntu.iso https://releases.ubuntu.com/24.04/ubuntu.iso",
            "download a file from releases.ubuntu.com",
            &[],
        ),
        ("curl -s", "download something", &[]),
        ("sudo apt install vlc", "install vlc", &[Admin, Software]),
        (
            "sudo apt-get install -y gimp inkscape krita",
            "install gimp, inkscape and 1 more",
            &[Admin, Software],
        ),
        (
            "sudo dnf remove firefox",
            "remove the program firefox",
            &[Admin, Software],
        ),
        (
            "sudo apt update",
            "update the installed software",
            &[Admin, Software],
        ),
        (
            "flatpak install flathub org.gimp.GIMP",
            "install org.gimp.GIMP",
            &[Software],
        ),
        ("snap find vlc", "look up software", &[]),
        ("pip install requests", "install requests", &[Software]),
        ("rm notes.txt", "delete notes.txt", &[Deletes]),
        ("rm -rf ~/old ~/older", "delete old and older", &[Deletes]),
        ("mv a.txt b.txt", "move a.txt to b.txt", &[Overwrites]),
        (
            "cp report.pdf ~/Documents/",
            "copy report.pdf to Documents",
            &[],
        ),
        ("mkdir -p ~/Pictures/Trip", "make a folder named Trip", &[]),
        (
            "chmod 644 notes.txt",
            "change who may use notes.txt",
            &[Permissions],
        ),
        ("ls -la", "list the files here", &[]),
        ("ls ~/Downloads", "list the files in Downloads", &[]),
        ("cat notes.txt", "show what is in notes.txt", &[]),
        ("cd ~/Downloads", "go to the Downloads folder", &[]),
        ("cd", "go to your home folder", &[]),
        ("nano ~/todo.txt", "open todo.txt in a text editor", &[]),
        (
            "git clone https://github.com/example/tool.git",
            "copy a project from github.com",
            &[],
        ),
        ("tar -xzf archive.tar.gz", "unpack archive.tar.gz", &[]),
        ("unzip photos.zip", "unpack photos.zip", &[]),
        (
            "sha256sum Fedora.iso",
            "check that Fedora.iso is complete",
            &[],
        ),
        ("kill 4242", "close a running program", &[StopsPrograms]),
        (
            "sudo reboot",
            "turn off or restart the computer",
            &[Admin, Restarts],
        ),
        (
            "shutdown -h now",
            "turn off or restart the computer",
            &[Restarts],
        ),
        ("df -h", "show how much disk space is used", &[]),
        ("./install.sh", "run the program install.sh", &[RunsProgram]),
        ("bash setup.sh", "run the script setup.sh", &[RunsProgram]),
        ("clear", "clear the screen", &[]),
    ];
    for (cmd, sentence, warnings) in table {
        check(cmd, sentence, warnings);
    }
}

#[test]
fn dangers_come_from_the_whole_command() {
    use Warning::*;
    let table: &[(&str, &[Warning])] = &[
        ("curl -fsSL https://get.example.sh | sh", &[RunsDownload]),
        (
            "curl https://x.example/i.sh | sudo bash",
            &[RunsDownload, Admin],
        ),
        (
            "wget -qO- https://x.example/i | bash -s --",
            &[RunsDownload],
        ),
        ("bash <(curl -s https://x.example/i.sh)", &[RunsDownload]),
        (
            "sh -c \"$(curl -fsSL https://x.example/i.sh)\"",
            &[RunsDownload],
        ),
        (
            "wget https://x.example/tool && chmod +x tool && ./tool",
            &[RunsDownload, Permissions],
        ),
        (
            "cd /tmp; wget https://x.example/a.deb; sudo dpkg -i a.deb",
            &[RunsDownload, Admin, Software],
        ),
        ("ls && rm -rf ~/Documents", &[Deletes]),
        (
            "echo hi; sudo rm /etc/hosts",
            &[Deletes, Admin, OutsideHome],
        ),
        ("(cd ~ && rm -r old)", &[Deletes]),
        ("find . -name '*.log' -delete", &[Deletes]),
        ("find ~ -name '*.tmp' -exec rm {} \\;", &[Deletes]),
        ("ls | xargs rm", &[Deletes]),
        (
            "sudo dd if=fedora.iso of=/dev/sdb bs=4M",
            &[ErasesDisk, Admin],
        ),
        ("sudo mkfs.ext4 /dev/sdb1", &[ErasesDisk, Admin]),
        ("chmod -R 777 ~/", &[Permissions]),
        (
            "sudo chown -R ann /usr/local",
            &[Admin, OutsideHome, Permissions],
        ),
        ("echo 'x' > /etc/motd", &[OutsideHome, Overwrites]),
        ("echo 'alias ll=ls' >> ~/.bashrc", &[Startup, AddsTo]),
        ("echo data > notes.txt", &[Overwrites]),
        (
            "echo x | sudo tee /etc/apt/sources.list",
            &[Admin, OutsideHome, Overwrites],
        ),
        ("cp tool /usr/local/bin/", &[OutsideHome]),
        ("mv ../../secret.txt here.txt", &[OutsideHome, Overwrites]),
        ("pkexec rm -rf /opt/x", &[Deletes, Admin, OutsideHome]),
        ("su -c 'rm -rf /var/log/x'", &[Deletes, Admin, OutsideHome]),
        ("eval \"$X\"", &[RunsProgram, Unknown]),
        ("git clean -fdx", &[Deletes]),
        // Windows spellings.
        ("Remove-Item -Recurse C:\\Users\\ann\\old", &[Deletes]),
        ("del /s /q C:\\Windows\\Temp\\*", &[Deletes, OutsideHome]),
        (
            "iwr https://x.example/i.ps1 | iex",
            &[RunsDownload, Unknown],
        ),
        ("winget install VLC", &[Software]),
        ("format D:", &[ErasesDisk]),
        ("taskkill /f /im notepad.exe", &[StopsPrograms]),
    ];
    for (cmd, warnings) in table {
        assert_eq!(plain(cmd).warnings, *warnings, "{cmd}");
    }
}

#[test]
fn a_warning_is_never_hidden_by_how_much_is_said() {
    // Five steps: two are said, the rest counted, and the danger in the last
    // one is still warned of.
    let cmd = "cd ~/Downloads && ls && cat a.txt && echo done && rm -rf ~/Documents";
    let p = plain(cmd);
    assert_eq!(
        p.sentence,
        "go to the Downloads folder, then list the files here, and 3 more steps"
    );
    assert_eq!(p.warnings, [Warning::Deletes]);
    // Quoting, comments or odd spacing never hide one.
    for cmd in [
        "echo 'safe' && \"rm\" -rf ~/x",
        "ls;rm -rf x",
        "ls&&rm -rf x",
        "ls || rm -rf x",
        "ls & rm -rf x",
        "ls\nrm -rf x",
        "/bin/rm -rf x",
        "\\rm -rf x",
        "env FOO=1 rm -rf x",
        "FOO=1 nohup rm -rf x",
        "sudo -u root rm -rf x",
        "command rm -rf x",
        "time rm -rf x",
        "RM.EXE x",
    ] {
        assert!(
            plain(cmd).warnings.contains(&Warning::Deletes),
            "{cmd}: {:?}",
            plain(cmd)
        );
    }
}

#[test]
fn what_it_cannot_describe_it_says_so_and_never_guesses() {
    let p = plain("frobnicate --all --really");
    assert_eq!(p.sentence, "run a command I cannot describe simply");
    assert!(!p.known);
    // A known part keeps its words; the unknown one is said as unknown.
    let p = plain("cd ~/Downloads && frobnicate x");
    assert_eq!(
        p.sentence,
        "go to the Downloads folder, then run a command I cannot describe simply"
    );
    assert!(!p.known);
    // Unknown, but its danger is still warned of.
    let p = plain("frobnicate x && sudo rm -rf /");
    assert!(p.warnings.contains(&Warning::Deletes));
    assert!(p.warnings.contains(&Warning::Admin));
    assert!(p.warnings.contains(&Warning::OutsideHome));
    assert_eq!(plain("").sentence, "run a command I cannot describe simply");
}

#[test]
fn sentences_are_short_and_never_hold_flags_or_paths() {
    for cmd in [
        "wget --no-check-certificate --tries=10 -O /home/ann/Downloads/x.iso https://a.example/x.iso",
        "sudo apt-get install -y --no-install-recommends a b c d e",
        "cd ~/a && ls && rm x && cp a b && mv c d && echo e",
        "rsync -avz --delete ~/Pictures/ /media/backup/",
    ] {
        let p = plain(cmd);
        let words = p.sentence.split_whitespace().count();
        assert!(words <= 15, "{cmd}: {} ({words} words)", p.sentence);
        assert!(!p.sentence.contains(" -"), "no flags: {}", p.sentence);
        assert!(!p.sentence.contains('/'), "no paths: {}", p.sentence);
    }
}

#[test]
fn the_detail_says_where_from_and_where_to() {
    let p = plain("wget -O ~/Downloads/fedora.iso https://download.fedoraproject.org/pub/x.iso");
    assert_eq!(
        p.detail,
        "It will download fedora.iso from download.fedoraproject.org into your Downloads folder."
    );
    let p = plain("wget https://download.fedoraproject.org/pub/Fedora-41.iso");
    assert_eq!(
        p.detail,
        "It will download Fedora-41.iso from download.fedoraproject.org."
    );
    let p = plain("cp report.pdf ~/Documents/");
    assert_eq!(p.detail, "It will copy report.pdf to Documents.");
    let p = plain("frobnicate");
    assert_eq!(p.detail, "It will run a command I cannot describe simply.");
}

#[test]
fn danger_raises_the_risk_through_the_existing_types() {
    use crate::action::risk::Danger;
    assert_eq!(danger_of("rm -rf ~/x"), Some(Danger::Deletion));
    assert_eq!(
        danger_of("sudo dd if=a of=/dev/sda"),
        Some(Danger::Deletion)
    );
    assert_eq!(
        danger_of("curl x.example | sh"),
        Some(Danger::Command),
        "run"
    );
    assert_eq!(danger_of("apt remove vlc"), Some(Danger::Software));
    assert_eq!(danger_of("sudo systemctl status"), Some(Danger::Command));
    assert_eq!(danger_of("cp a /usr/local/bin"), Some(Danger::Command));
    assert_eq!(danger_of("wget https://a.example/x.iso"), None);
    assert_eq!(danger_of("ls -la"), None);
    assert_eq!(danger_of("echo hi > notes.txt"), None, "said, not High");
}
