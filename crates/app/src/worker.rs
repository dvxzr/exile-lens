//! Движок живёт в своём потоке, чтобы окно не замирало, пока он считает.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};

use exile_lens_engine::{build_icon_sheets, Engine, IconRef, IconSheet, NodePreview, Summary, Tree, TreeState};

pub enum Cmd {
    /// Билд-пример: чародейка 90 уровня с «Искрой».
    Demo,
    LoadCode(String),
    /// Взять узел дерева или убрать его.
    Toggle(u32),
    /// Посчитать, что изменит клик по узлу.
    Preview(u32),
}

/// Дерево вместе с картинками узлов. Приходит после загрузки билда.
pub struct TreeBundle {
    pub tree: Tree,
    pub sheets: Vec<IconSheet>,
    pub icons: HashMap<u32, IconRef>,
}

pub enum Reply {
    /// Билд загружен или изменён. `demo` задан только для заново загруженного билда.
    Build {
        summary: Summary,
        state: TreeState,
        demo: Option<bool>,
    },
    Tree(Box<TreeBundle>),
    Preview {
        id: u32,
        preview: NodePreview,
    },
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
                let root = match pob_root {
                    Ok(r) => r,
                    Err(e) => return send(Reply::Failed(format!("{e:#}"))),
                };
                let engine = match Engine::start(&root, &user_dir) {
                    Ok(e) => e,
                    Err(e) => return send(Reply::Failed(format!("{e:#}"))),
                };
                let fail = |e: anyhow::Error| Reply::Failed(format!("{e:#}"));
                let build = |demo: Option<bool>| match engine.summary().and_then(|s| Ok((s, engine.tree_state()?))) {
                    Ok((summary, state)) => Reply::Build { summary, state, demo },
                    Err(e) => fail(e),
                };
                let mut queue: Vec<Cmd> = Vec::new();
                loop {
                    if queue.is_empty() {
                        match cmd_rx.recv() {
                            Ok(c) => queue.push(c),
                            Err(_) => return,
                        }
                    }
                    queue.extend(cmd_rx.try_iter());
                    // Мышь проходит над многими узлами. Считать нужно только тот, над которым она сейчас.
                    let last_preview = queue.iter().rposition(|c| matches!(c, Cmd::Preview(_)));
                    let mut i = 0;
                    queue.retain(|c| {
                        i += 1;
                        !matches!(c, Cmd::Preview(_)) || Some(i - 1) == last_preview
                    });
                    match queue.remove(0) {
                        cmd @ (Cmd::Demo | Cmd::LoadCode(_)) => {
                            let demo = matches!(cmd, Cmd::Demo);
                            let loaded = match cmd {
                                Cmd::LoadCode(code) => engine.load_code(&code),
                                _ => engine.load_demo(),
                            };
                            match loaded {
                                Ok(()) => {
                                    send(build(Some(demo)));
                                    send(
                                        match engine.tree().and_then(|tree| {
                                            let (sheets, icons) = build_icon_sheets(&root, &tree)?;
                                            Ok(TreeBundle { tree, sheets, icons })
                                        }) {
                                            Ok(b) => Reply::Tree(Box::new(b)),
                                            Err(e) => fail(e),
                                        },
                                    );
                                }
                                Err(e) => send(fail(e)),
                            }
                        }
                        Cmd::Toggle(id) => send(match engine.toggle_node(id) {
                            Ok(_) => build(None),
                            Err(e) => fail(e),
                        }),
                        Cmd::Preview(id) => send(match engine.node_preview(id) {
                            Ok(preview) => Reply::Preview { id, preview },
                            Err(e) => fail(e),
                        }),
                    }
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
