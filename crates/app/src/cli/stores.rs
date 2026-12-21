//! `cclinux memory …` and `cclinux schedule …`: the data files, from the terminal.

use super::{MemoryAction, ScheduleAction};
use anyhow::bail;
use cc_core::config;

pub(super) fn memory(cfg: &config::Config, action: MemoryAction) -> anyhow::Result<()> {
    let memory = cc_assistant::memory::open(cfg)?;
    match action {
        MemoryAction::List => {
            let entries = memory.entries();
            if entries.is_empty() {
                println!("Nothing is remembered yet.");
            }
            for e in &entries {
                println!("{:>3}  {:<10} {}", e.id, format!("{:?}", e.kind), e.line());
            }
            let used = memory.used();
            if !used.is_empty() {
                println!("\nMost used:");
                for u in used.iter().take(15) {
                    println!("     {:<11} {}", u.kind.word(), u.name);
                }
            }
            if let Some(p) = memory.take_problem() {
                bail!("{p}");
            }
        }
        MemoryAction::Forget { ids } => {
            let gone = memory.forget(&ids)?;
            for e in &gone {
                println!("forgot: {}", e.line());
            }
            if gone.len() < ids.len() {
                bail!("some ids were not found (see `cclinux memory list`)");
            }
        }
        MemoryAction::Path => println!("{}", memory.path().display()),
        MemoryAction::Clear { yes } => {
            if !yes {
                bail!("this forgets everything for good: add --yes to go ahead");
            }
            memory.clear()?;
            println!("forgot everything");
        }
    }
    Ok(())
}

pub(super) fn schedule(action: ScheduleAction) -> anyhow::Result<()> {
    let schedule = cc_core::schedule::Schedule::open_default()?;
    match action {
        ScheduleAction::List => {
            let now = jiff::ZonedDateTime::now();
            println!("{}", cc_tools::schedule::list(&schedule, &now));
            if let Some(p) = schedule.take_problem() {
                bail!("{p}");
            }
        }
        ScheduleAction::Cancel { id } => match schedule.cancel(id)? {
            Some(job) => println!("cancelled: {}", job.text),
            None => bail!("nothing is scheduled with id {id}"),
        },
    }
    Ok(())
}
