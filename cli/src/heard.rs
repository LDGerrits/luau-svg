//! usvg leaves out what it can't read and tells only a logger, so this is that logger.

use std::cell::RefCell;
use std::sync::OnceLock;

use log::{LevelFilter, Log, Metadata, Record};

thread_local! {
    static HEARD: RefCell<Option<Vec<String>>> = const { RefCell::new(None) };
}

struct Ear;

impl Log for Ear {
    fn enabled(&self, metadata: &Metadata) -> bool {
        metadata.level() <= LevelFilter::Warn
    }

    fn log(&self, record: &Record) {
        if self.enabled(record.metadata()) {
            HEARD.with_borrow_mut(|heard| {
                if let Some(heard) = heard {
                    heard.push(record.args().to_string());
                }
            });
        }
    }

    fn flush(&self) {}
}

/// What was said while `work` ran. Nothing when the program has a logger of its own, as then nobody would hear it.
pub fn listen<T>(work: impl FnOnce() -> T) -> Option<(T, Vec<String>)> {
    static IS_HEARD: OnceLock<bool> = OnceLock::new();
    if !IS_HEARD.get_or_init(|| log::set_logger(&Ear).is_ok()) {
        return None;
    }
    log::set_max_level(LevelFilter::Warn);
    HEARD.set(Some(Vec::new()));
    let done = work();
    Some((done, HEARD.take().unwrap_or_default()))
}
