//! 事件桥接：把核心库的 EventSink 适配到 UI 可消费的通道。
//!
//! 这是表现层与领域层之间的边界：核心库只调用 EventSink trait，
//! 不认识 egui；UI 通过 std::sync::mpsc 接收事件。

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Mutex;

use downloader_core::application::AppEvent;
use downloader_core::domain::TaskSnapshot;
use downloader_core::EventSink;

/// UI 侧事件
#[derive(Debug)]
pub enum UiEvent {
    Snapshot(TaskSnapshot),
    App(AppEvent),
}

/// 实现 EventSink，把事件推送进通道
pub struct ChannelSink {
    tx: Mutex<Sender<UiEvent>>,
}

impl ChannelSink {
    pub fn new() -> (Self, Receiver<UiEvent>) {
        let (tx, rx) = mpsc::channel();
        (
            Self {
                tx: Mutex::new(tx),
            },
            rx,
        )
    }
}

impl EventSink for ChannelSink {
    fn on_snapshot(&self, snapshot: TaskSnapshot) {
        if let Ok(tx) = self.tx.lock() {
            let _ = tx.send(UiEvent::Snapshot(snapshot));
        }
    }

    fn on_event(&self, event: AppEvent) {
        if let Ok(tx) = self.tx.lock() {
            let _ = tx.send(UiEvent::App(event));
        }
    }
}
