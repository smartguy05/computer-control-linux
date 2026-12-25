//! One assistant's conversation: the observe → plan → confirm → act loop.

pub mod approve;
mod ask;
mod cancel;
mod confirm;
mod consent;
mod exchange;
mod guide;
mod hide;
mod history;
mod input;
pub mod live;
mod live_words;
mod observe;
pub mod question;
mod recovery;
mod stopped;
mod timing;
mod toolbox;
mod turn;

pub use approve::{Answer, interpret, interpret_for, is_silence_artefact, step_verbs};
pub use cancel::{CancelFlag, Supersede};
pub use confirm::{Ask, AutoConfirm, Confirmer, Decision};
pub(crate) use exchange::Carried;
pub use exchange::Exchange;
pub use history::History;
pub use live_words::LiveWords;
pub use toolbox::ToolBox;
pub use turn::{Agent, AgentSettings};
