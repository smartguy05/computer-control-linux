//! Streams for the peek window: frames out at about 5 fps, the user's input in,
//! and take-over pausing the background task.

use cc_core::workers::Coordinator;
use cc_desktop::backdesk::BackDesktop;
use cc_ui::{PeekControl, PeekFrame, PeekInput, PeekLink};
use std::sync::Arc;
use std::time::Duration;

const FRAME_EVERY: Duration = Duration::from_millis(200);

/// Monitor pixels for a fraction of the back desk.
pub fn pixels(x: f64, y: f64, width: u32, height: u32) -> (f64, f64) {
    let clamp = |v: f64, len: u32| (v.clamp(0.0, 1.0) * f64::from(len)).min(f64::from(len) - 1.0);
    (clamp(x, width), clamp(y, height))
}

/// Start streaming; the window ends it by closing.
pub fn start(desktop: BackDesktop, coordinator: Arc<Coordinator>) -> PeekLink {
    let (frame_tx, frame_rx) = async_channel::bounded::<PeekFrame>(2);
    let (input_tx, input_rx) = async_channel::unbounded::<PeekInput>();
    let (control_tx, control_rx) = async_channel::unbounded::<PeekControl>();

    let d = desktop.clone();
    tokio::spawn(async move {
        while !frame_tx.is_closed() {
            match d.frame().await {
                Ok(f) => {
                    if let Some(img) = f.to_rgb() {
                        let (width, height) = (img.width(), img.height());
                        let frame = PeekFrame {
                            width,
                            height,
                            rgb: img.into_raw(),
                        };
                        if frame_tx.send(frame).await.is_err() {
                            break;
                        }
                    }
                }
                Err(e) => {
                    tracing::debug!("peek: {e}");
                    tokio::time::sleep(Duration::from_secs(1)).await;
                }
            }
            tokio::time::sleep(FRAME_EVERY).await;
        }
    });

    let d = desktop;
    tokio::spawn(async move {
        let o = d.desk().options();
        while let Ok(i) = input_rx.recv().await {
            let r = match i {
                PeekInput::Motion { x, y } => {
                    let (px, py) = pixels(x, y, o.width, o.height);
                    d.move_pixels(px, py).await
                }
                PeekInput::Button { button, pressed } => d.button(button, pressed).await,
                PeekInput::Scroll { steps } => d.wheel(steps).await,
                PeekInput::Key { keysym, pressed } => d.keysym(keysym as i32, pressed).await,
            };
            if let Err(e) = r {
                tracing::debug!("peek input: {e}");
            }
        }
    });

    tokio::spawn(async move {
        while let Ok(c) = control_rx.recv().await {
            match c {
                PeekControl::TakeOver => coordinator.pause_background(true),
                PeekControl::HandBack => coordinator.pause_background(false),
                PeekControl::Closed => {
                    coordinator.pause_background(false);
                    break;
                }
            }
        }
    });

    PeekLink {
        frames: frame_rx,
        input: input_tx,
        control: control_tx,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn fractions_to_pixels_stay_on_screen() {
        assert_eq!(super::pixels(0.5, 0.5, 1920, 1080), (960.0, 540.0));
        assert_eq!(super::pixels(1.2, -1.0, 1920, 1080), (1919.0, 0.0));
    }
}
