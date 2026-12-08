use std::sync::mpsc::{self, Sender};
use std::sync::{Once, OnceLock};
use std::thread;

/// GTK allows `init` on one thread only. Cargo runs tests in parallel,
/// so every GTK assertion has to hop onto that same thread.
pub fn with_gtk(body: impl FnOnce() + Send + 'static) {
    static QUEUE: OnceLock<Sender<Box<dyn FnOnce() + Send>>> = OnceLock::new();
    let queue = QUEUE.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<Box<dyn FnOnce() + Send>>();
        thread::Builder::new()
            .name("lumen-gtk-tests".into())
            .spawn(move || {
                adw::init().expect("adw");
                while let Ok(job) = rx.recv() {
                    job();
                }
            })
            .expect("gtk test thread");
        tx
    });
    let (done_tx, done_rx) = mpsc::channel();
    queue
        .send(Box::new(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(body));
            let _ = done_tx.send(result);
        }))
        .expect("gtk test thread exited");
    match done_rx.recv().expect("gtk test thread dropped the result") {
        Ok(()) => {}
        Err(payload) => std::panic::resume_unwind(payload),
    }
}

pub fn ensure_resources() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        gio::resources_register_include!("lumen.gresource")
            .expect("failed to register UI resources");
    });
}
