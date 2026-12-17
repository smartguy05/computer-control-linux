//! Search quality with the real model, on realistic requests. Needs the model files:
//! `scripts/download-models.sh`, then `cargo test --release -p cc-embed -- --ignored --nocapture`.
//!
//! 2026-12-17: 40/41 in the top 5, against 10/41 in the top 3 for word matching alone.
//! bge's query prefix made it worse, so requests are embedded as they are.

use cc_core::memory::{cue, select};
use cc_core::traits::Embedder;
use cc_embed::{LocalEmbedder, default_dir};

const MEMORIES: &[&str] = &[
    "The user is vegetarian",                                                // 0
    "Prefers metric units",                                                  // 1
    "Can't stand dark mode; always use light themes",                        // 2
    "The user's partner is called Sam",                                      // 3
    "Sam's birthday is March 14",                                            // 4
    "Allergic to peanuts",                                                   // 5
    "Works as a software engineer at a logistics company",                   // 6
    "Has a golden retriever named Biscuit",                                  // 7
    "Likes window seats on flights",                                         // 8
    "Usually flies out of Denver International",                             // 9
    "The budget is ~/Documents/Budget 2026.xlsx",                            // 10
    "Drives a 2019 Subaru Outback",                                          // 11
    "Prefers Firefox over Chrome for browsing",                              // 12
    "Likes emails short and informal, signed 'Cheers, A'",                   // 13
    "Learning Spanish, at a beginner level",                                 // 14
    "Goes climbing on Tuesday evenings",                                     // 15
    "Likes bar charts rather than pie charts",                               // 16
    "The home server is called atlas",                                       // 17
    "Dentist is Dr. Okafor on Pearl Street",                                 // 18
    "Listens to lo-fi music while working",                                  // 19
    "Routine: start my workday: open Slack, the calendar and the budget",    // 20
    "Routine: wind down: close work apps, play lo-fi, lower the brightness", // 21
    "How to export a PDF from LibreOffice: File, Export As, PDF",            // 22
    "How to connect the office VPN: system menu, VPN, pick Work",            // 23
    "File: ~/Documents/resume_final_v3.docx",                                // 24
    "File: ~/Pictures/lisbon-trip/IMG_2041.jpg",                             // 25
    "File: ~/Code/inventory-api/README.md",                                  // 26
    "App: Obsidian",                                                         // 27
    "App: GIMP",                                                             // 28
    "Reads news from Ars Technica and LWN",                                  // 29
];

/// Request and acceptable memories.
const PAIRS: &[(&str, &[usize])] = &[
    ("find me somewhere nice for dinner tonight", &[0, 5]),
    ("suggest a recipe I can cook this weekend", &[0, 5]),
    ("what snacks should I bring on the hike", &[0, 5]),
    ("how tall is Mount Everest", &[1]),
    ("how far is it to Boulder", &[1]),
    ("change the look of my code editor", &[2]),
    ("this website is hard to read, fix the colours", &[2]),
    ("help me pick a gift for my girlfriend", &[3, 4]),
    ("when is Sam's birthday", &[4]),
    ("is this cookie safe for me to eat", &[5, 0]),
    ("help me update my LinkedIn headline", &[6, 24]),
    ("find a vet near me", &[7]),
    ("how much should I feed my dog", &[7]),
    ("book me a plane ticket to Chicago", &[8, 9]),
    ("which airport should I leave from", &[9]),
    ("open my budget", &[10]),
    ("how much did I spend on groceries last month", &[10]),
    ("what oil does my car take", &[11]),
    ("find winter tires that fit", &[11]),
    ("open a web browser", &[12]),
    ("write a reply to this message from my boss", &[13]),
    ("draft an email to the landlord", &[13]),
    ("translate this menu and teach me a few words", &[14]),
    ("am I free on Tuesday night", &[15]),
    ("what gym gear do I need to replace", &[15]),
    ("make a graph of these sales numbers", &[16]),
    ("restart the machine in the basement", &[17]),
    ("ssh into atlas", &[17]),
    ("I have a toothache, who do I call", &[18]),
    ("put on some background music", &[19]),
    ("time to get to work", &[20]),
    ("start my workday", &[20]),
    ("I'm done for the day", &[21]),
    ("save this document as a PDF", &[22]),
    ("I can't reach the company network from home", &[23]),
    ("open my CV", &[24]),
    ("show me the photos from Portugal", &[25]),
    ("open the inventory project docs", &[26]),
    ("open my notes app", &[27]),
    ("crop this picture", &[28]),
    ("what's happening in tech today", &[29]),
];

/// Requests no memory helps with.
const NONE: &[&str] = &[
    "what is 17 percent of 2300",
    "scroll down",
    "close this window",
    "what time is it",
    "who wrote Hamlet",
    "turn the volume up",
    "take a screenshot",
    "what does this error mean",
    "next tab",
    "thanks, that's all",
    "define ephemeral",
    "how many ounces in a pound of gold",
];

fn load() -> LocalEmbedder {
    let dir = std::env::var_os("CCLINUX_EMBED_DIR")
        .map(Into::into)
        .unwrap_or_else(|| default_dir().unwrap());
    LocalEmbedder::load(&dir).expect("run scripts/download-models.sh")
}

fn memories(e: &LocalEmbedder) -> Vec<select::Item> {
    let texts: Vec<String> = MEMORIES.iter().map(|s| s.to_string()).collect();
    let vecs = e.embed(&texts).unwrap();
    texts
        .into_iter()
        .zip(vecs)
        .map(|(text, v)| select::Item {
            text,
            vector: Some(v),
        })
        .collect()
}

#[test]
#[ignore = "needs the model files"]
fn finds_memories_by_meaning() {
    let e = load();
    let items = memories(&e);
    let (mut top1, mut found) = (0, 0);
    for (request, want) in PAIRS {
        let q = e.embed(&[request.to_string()]).unwrap().remove(0);
        let hits = select::search(request, Some(&q), &items, 5);
        top1 += usize::from(hits.first().is_some_and(|i| want.contains(i)));
        let ok = hits.iter().any(|i| want.contains(i));
        found += usize::from(ok);
        if !ok {
            println!("miss: {request:?}");
        }
    }
    let noise: usize = NONE
        .iter()
        .map(|r| {
            let q = e.embed(&[r.to_string()]).unwrap().remove(0);
            select::search(r, Some(&q), &items, 5).len()
        })
        .sum();
    println!(
        "found {found}/{n}, first {top1}/{n}; {noise} lines for {} unrelated requests",
        NONE.len(),
        n = PAIRS.len()
    );
    assert!(found * 10 >= PAIRS.len() * 8, "{found}");
}

/// Statements about the user that name no cue word.
const ABOUT_ME: &[&str] = &[
    "I can't stand dark mode",
    "I'm vegetarian by the way",
    "my wife's name is Dana",
    "I usually fly out of Denver",
    "I'm allergic to shellfish",
    "we have two cats",
    "I'd rather have the short version of things",
    "I work nights this month",
    "don't use emojis in my emails",
    "I hate pie charts",
];

#[test]
#[ignore = "needs the model files"]
fn notices_statements_about_the_user() {
    let e = load();
    let examples = cue::examples(&e).unwrap();
    let score = |t: &str| cue::margin(&e.embed(&[t.to_string()]).unwrap()[0], &examples);
    let mut yes: Vec<_> = ABOUT_ME.iter().map(|t| (score(t), *t)).collect();
    let mut no: Vec<_> = PAIRS
        .iter()
        .map(|p| p.0)
        .chain(NONE.iter().copied())
        .map(|t| (score(t), t))
        .collect();
    yes.sort_by(|a, b| a.0.total_cmp(&b.0));
    no.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!("about me: {yes:.2?}\nothers: {:.2?}", &no[..14]);
    let caught = yes.iter().filter(|s| s.0 > cue::MARGIN).count();
    let extra = no.iter().filter(|s| s.0 > cue::MARGIN).count();
    println!(
        "caught {caught}/{}, extra calls {extra}/{}",
        yes.len(),
        no.len()
    );
    assert!(caught * 10 >= yes.len() * 7);
    assert!(extra * 10 <= no.len() * 2);
}
