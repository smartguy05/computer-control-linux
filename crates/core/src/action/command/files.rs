//! Files and folders: deleting, moving, copying, making, permissions,
//! listing, showing, searching, archives and checksums.

use super::paths;
use super::programs::{check_outside, has_flag, names, operands};
use super::{Ctx, Found, Warning};

/// Files and folders.
pub(super) fn found(name: &str, args: &[String], ctx: &mut Ctx) -> Option<Found> {
    let win = matches!(
        name,
        "del"
            | "erase"
            | "rd"
            | "copy"
            | "xcopy"
            | "robocopy"
            | "move"
            | "md"
            | "ren"
            | "dir"
            | "type"
    );
    let ops = operands(args, win || name == "rmdir");
    let what = |ops: &[&str]| {
        if ops.is_empty() {
            "files".to_string()
        } else {
            names(ops, ctx)
        }
    };
    let mut f = match name {
        "rm" | "del" | "erase" | "rd" | "rmdir" | "unlink" | "shred" | "remove-item" | "ri"
        | "srm" => {
            let mut f = Found::known(format!("delete {}", what(&ops))).warn(Warning::Deletes);
            check_outside(&ops, ctx, &mut f);
            f
        }
        "trash" | "gio" if name == "trash" || args.first().is_some_and(|a| a == "trash") => {
            let ops: Vec<&str> = ops.into_iter().filter(|o| *o != "trash").collect();
            let mut f = Found::known(format!("move {} to the trash", what(&ops)));
            check_outside(&ops, ctx, &mut f);
            f
        }
        "mv" | "move" | "move-item" | "ren" | "rename" => {
            let mut f = match ops.as_slice() {
                [from @ .., to] if !from.is_empty() => Found::known(format!(
                    "move {} to {}",
                    names(from, ctx),
                    paths::name(to, ctx.home)
                )),
                _ => Found::known("move files"),
            };
            check_outside(&ops, ctx, &mut f);
            f
        }
        "cp" | "copy" | "xcopy" | "robocopy" | "copy-item" | "rsync" | "scp" | "install" => {
            let mut f = match ops.as_slice() {
                [from @ .., to] if !from.is_empty() => Found::known(format!(
                    "copy {} to {}",
                    names(from, ctx),
                    paths::name(to, ctx.home)
                )),
                _ => Found::known("copy files"),
            };
            if let Some(to) = ops.last() {
                check_outside(&[to], ctx, &mut f);
            }
            if args.iter().any(|a| a.starts_with("--delete"))
                || (name == "robocopy" && has_flag(args, 'x', "/mir"))
            {
                f.warnings.insert(Warning::Deletes);
            }
            f
        }
        "mkdir" | "md" | "new-item" | "ni" => {
            let mut f = Found::known(format!("make a folder named {}", what(&ops)));
            check_outside(&ops, ctx, &mut f);
            f
        }
        "touch" | "truncate" => {
            let mut f = Found::known(format!("create a file named {}", what(&ops)));
            check_outside(&ops, ctx, &mut f);
            if name == "truncate" {
                f.warnings.insert(Warning::Overwrites);
            }
            f
        }
        "ln" => {
            let mut f = Found::known(format!(
                "make a shortcut to {}",
                what(&ops[..ops.len().min(1)])
            ));
            check_outside(&ops[ops.len().saturating_sub(1)..], ctx, &mut f);
            f
        }
        "chmod" | "chown" | "chgrp" | "icacls" | "takeown" | "attrib" | "setfacl" => {
            // The mode or owner comes first.
            let skip = usize::from(matches!(name, "chmod" | "chown" | "chgrp" | "setfacl"));
            let targets = &ops[skip.min(ops.len())..];
            let mut f = Found::known(format!("change who may use {}", what(targets)))
                .warn(Warning::Permissions);
            check_outside(targets, ctx, &mut f);
            f
        }
        "tee" => {
            let append = has_flag(args, 'a', "--append");
            let mut f = Found::known(format!("write some text to {}", what(&ops)));
            for t in &ops {
                super::written(t, append, ctx, &mut f.warnings);
            }
            f
        }
        "ls" | "dir" | "ll" | "tree" | "get-childitem" | "gci" | "exa" | "eza" => {
            match ops.as_slice() {
                [] => Found::known("list the files here"),
                some => Found::known(format!("list the files in {}", names(some, ctx))),
            }
        }
        "cat" | "less" | "more" | "head" | "tail" | "bat" | "type" | "get-content" | "gc"
        | "nl" => Found::known(format!("show what is in {}", what(&ops))),
        "cd" | "pushd" | "popd" | "set-location" | "sl" | "chdir" => {
            let to = ops.first().copied();
            ctx.cwd = paths::cd(to, ctx.home, ctx.cwd);
            match to.map(|t| paths::name(t, ctx.home)) {
                None => Found::known("go to your home folder"),
                Some(n) if n == "your home folder" => Found::known("go to your home folder"),
                Some(n) => Found::known(format!("go to the {n} folder")),
            }
        }
        "pwd" | "get-location" => Found::known("show which folder it is in"),
        "nano" | "vi" | "vim" | "nvim" | "emacs" | "gedit" | "gnome-text-editor" | "kate"
        | "micro" | "code" | "notepad" | "mousepad" | "pico" => {
            Found::known(format!("open {} in a text editor", what(&ops)))
        }
        "find" | "locate" | "fd" | "fdfind" | "mlocate" => {
            let mut f = Found::known("look for files");
            if args.iter().any(|a| a == "-delete") {
                f.warnings.insert(Warning::Deletes);
            }
            for flag in ["-exec", "-execdir", "-ok", "-okdir"] {
                if let Some(at) = args.iter().position(|a| a == flag) {
                    let cmd: Vec<String> = args[at + 1..]
                        .iter()
                        .take_while(|a| *a != ";" && *a != "+")
                        .cloned()
                        .collect();
                    f.runs_words.push(cmd);
                }
            }
            f
        }
        "grep" | "egrep" | "fgrep" | "rg" | "findstr" | "select-string" | "ag" => {
            Found::known("search inside files")
        }
        "sed" | "awk" => {
            let mut f = Found::known("change text in files");
            if args
                .iter()
                .any(|a| a.starts_with("-i") || a.starts_with("--in-place"))
            {
                f.warnings.insert(Warning::Overwrites);
                check_outside(&ops[ops.len().min(1)..], ctx, &mut f);
            }
            f
        }
        "tar" | "unzip" | "7z" | "7za" | "unrar" | "gunzip" | "bunzip2" | "unxz" | "zip"
        | "gzip" | "xz" | "bzip2" | "expand-archive" | "compress-archive" => {
            archive(name, args, &ops, ctx)
        }
        "sha256sum" | "sha1sum" | "md5sum" | "sha512sum" | "b2sum" | "get-filehash"
        | "certutil" => Found::known(format!("check that {} is complete", what(&ops))),
        "xargs" => {
            let mut i = 0;
            while args.get(i).is_some_and(|a| a.starts_with('-')) {
                let takes = matches!(
                    args[i].as_str(),
                    "-n" | "-I" | "-P" | "-d" | "-L" | "-s" | "-E"
                );
                i += 1 + usize::from(takes);
            }
            let cmd = args.get(i..).map(<[String]>::to_vec).unwrap_or_default();
            Found {
                known: true,
                runs_words: vec![if cmd.is_empty() {
                    vec!["echo".into()]
                } else {
                    cmd
                }],
                ..Found::default()
            }
        }
        _ => return None,
    };
    f.known = true;
    Some(f)
}

/// Packing and unpacking.
fn archive(name: &str, args: &[String], ops: &[&str], ctx: &Ctx) -> Found {
    let first = |ops: &[&str]| {
        ops.first()
            .map_or("an archive".to_string(), |o| paths::name(o, ctx.home))
    };
    let unpack = match name {
        "tar" => {
            args.first()
                .is_some_and(|a| a.trim_start_matches('-').contains('x'))
                || args.iter().any(|a| a == "--extract")
        }
        "7z" | "7za" => args.first().is_some_and(|a| a == "x" || a == "e"),
        "zip" | "gzip" | "xz" | "bzip2" | "compress-archive" => {
            args.iter().any(|a| a == "-d" || a == "--decompress")
        }
        _ => true,
    };
    // `7z x a.7z`, `tar xzf a.tar`: the first word is what to do.
    let mode_word = matches!(name, "7z" | "7za")
        || (name == "tar" && args.first().is_some_and(|a| !a.starts_with('-')));
    let ops: Vec<&str> = ops.iter().skip(usize::from(mode_word)).copied().collect();
    if unpack {
        Found::known(format!("unpack {}", first(&ops)))
    } else {
        Found::known(format!("pack files into {}", first(&ops)))
    }
}
