//! cc-tools: tools the model can call with `{"action":"tool","name":…,"args":{…}}`.
//!
//! | name          | does                                              |
//! |---------------|---------------------------------------------------|
//! | `calculator`  | evaluates arithmetic exactly (models are bad at it) |
//! | `chart`       | bar / line / pie chart → SVG + PNG                |
//! | `diagram`     | boxes-and-arrows flow diagram → SVG + PNG         |
//! | `open_app`    | launches an installed app by name                 |
//! | `open`        | opens a file, folder or URL with the default app  |
//! | `draft_email` | writes an unsent `.eml` draft and opens it        |
//! | `find_files`  | finds files in the home folder (read-only)        |
//! | `recall`      | looks up what is remembered about the user        |
//! | `schedule`    | reminders and background tasks for later          |
//! | `background`  | starts a background task now, when he asked for that  |
//! | `background_tasks` | lists the background tasks, stops one at his word     |
//! | `hand_off`    | ends a background task with its result (back desk only) |
//! | `wait_for`    | waits until a file or a folder's download or copy is done |

pub mod apps;
pub mod background;
pub mod background_tasks;
pub mod calculator;
pub mod chart;
pub mod diagram;
pub mod drafts;
pub mod files;
pub mod handoff;
pub mod memory;
pub mod registry;
pub mod schedule;
pub mod svg;
pub mod wait;

pub use registry::{Platform, background_tools, default_tools, output_dir};
