//! The peek stream over a [`PeekSource`]: frames out, the view's fractions in
//! as the back desk's pixels.

use async_trait::async_trait;
use cc_assistant::{PeekControl, PeekFrame, PeekInput, PeekSource};
use cc_core::action::Button;
use cc_core::config::Config;
use cc_core::session::{Agent, AgentSettings, AutoConfirm, History, ToolBox};
use cc_core::testing::MockModel;
use cc_core::workers::Coordinator;
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Default)]
struct Source {
    calls: Mutex<Vec<String>>,
}

impl Source {
    fn log(&self, call: String) -> cc_core::Result<()> {
        self.calls.lock().unwrap().push(call);
        Ok(())
    }
}

#[async_trait]
impl PeekSource for Source {
    fn size(&self) -> (u32, u32) {
        (1920, 1080)
    }
    async fn frame(&self) -> cc_core::Result<Option<PeekFrame>> {
        Ok(Some(PeekFrame {
            width: 2,
            height: 1,
            rgb: vec![1, 2, 3, 4, 5, 6],
        }))
    }
    async fn move_pixels(&self, x: f64, y: f64) -> cc_core::Result<()> {
        self.log(format!("move {x} {y}"))
    }
    async fn button(&self, button: Button, pressed: bool) -> cc_core::Result<()> {
        self.log(format!("button {button:?} {pressed}"))
    }
    async fn wheel(&self, steps: i32) -> cc_core::Result<()> {
        self.log(format!("wheel {steps}"))
    }
    async fn keysym(&self, keysym: u32, pressed: bool) -> cc_core::Result<()> {
        self.log(format!("key {keysym:#x} {pressed}"))
    }
}

fn coordinator() -> Arc<Coordinator> {
    let (events, _rx) = tokio::sync::mpsc::unbounded_channel();
    let factory = Arc::new(|| Agent {
        model: Arc::new(MockModel::new([r#"{"action":"done","message":"ok"}"#])),
        desktop: None,
        tools: ToolBox::new(vec![]),
        confirmer: Arc::new(AutoConfirm),
        settings: AgentSettings::from(&Config::default()),
        history: History::default(),
        context: None,
        privacy: None,
    });
    Arc::new(Coordinator::new(factory, events))
}

#[tokio::test]
async fn frames_stream_out_and_input_lands_on_the_back_desks_pixels() {
    let source = Arc::new(Source::default());
    let link = cc_assistant::peek::stream(source.clone(), coordinator());

    let frame = tokio::time::timeout(Duration::from_secs(5), link.frames.recv())
        .await
        .expect("a frame within the timeout")
        .unwrap();
    assert_eq!((frame.width, frame.height), (2, 1));
    assert_eq!(frame.rgb, [1, 2, 3, 4, 5, 6]);

    for input in [
        PeekInput::Motion { x: 0.5, y: 0.5 },
        PeekInput::Motion { x: 1.2, y: -1.0 },
        PeekInput::Button {
            button: Button::Left,
            pressed: true,
        },
        PeekInput::Scroll { steps: 2 },
        PeekInput::Key {
            keysym: 0x61,
            pressed: false,
        },
    ] {
        link.input.send(input).await.unwrap();
    }
    let expected = [
        "move 960 540",
        "move 1919 0",
        "button Left true",
        "wheel 2",
        "key 0x61 false",
    ];
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while source.calls.lock().unwrap().len() < expected.len() {
        assert!(
            tokio::time::Instant::now() < deadline,
            "input reached the source"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(*source.calls.lock().unwrap(), expected);
    link.control.send(PeekControl::Closed).await.unwrap();
}
