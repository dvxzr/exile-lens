//! Движок живёт в своём потоке, чтобы окно не замирало, пока он считает.

use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};

use exile_lens_engine::{Engine, Summary};

pub enum Cmd {
    /// Билд-пример: чародейка 90 уровня с «Искрой».
    Demo,
    LoadCode(String),
}

pub enum Reply {
    Loaded { summary: Summary, demo: bool },
    Failed(String),
}

pub struct Worker {
    tx: Sender<Cmd>,
    rx: Receiver<Reply>,
}

impl Worker {
    /// `wake` вызывается после каждого ответа, чтобы окно перерисовалось.
    pub fn spawn(pob_root: anyhow::Result<PathBuf>, user_dir: PathBuf, wake: impl Fn() + Send + 'static) -> Worker {
        let (tx, cmd_rx) = channel::<Cmd>();
        let (reply_tx, rx) = channel::<Reply>();
        std::thread::Builder::new()
            .name("engine".into())
            .spawn(move || {
                let send = |r: Reply| {
                    let _ = reply_tx.send(r);
                    wake();
                };
                let engine = match pob_root.and_then(|root| Engine::start(&root, &user_dir)) {
                    Ok(e) => e,
                    Err(e) => return send(Reply::Failed(format!("{e:#}"))),
                };
                for cmd in cmd_rx {
                    let demo = matches!(cmd, Cmd::Demo);
                    let done = match cmd {
                        Cmd::Demo => engine.load_demo(),
                        Cmd::LoadCode(code) => engine.load_code(&code),
                    };
                    send(match done.and_then(|_| engine.summary()) {
                        Ok(summary) => Reply::Loaded { summary, demo },
                        Err(e) => Reply::Failed(format!("{e:#}")),
                    });
                }
            })
            .expect("поток движка запускается");
        Worker { tx, rx }
    }

    pub fn send(&self, cmd: Cmd) {
        let _ = self.tx.send(cmd);
    }

    pub fn poll(&self) -> Option<Reply> {
        self.rx.try_recv().ok()
    }
}
