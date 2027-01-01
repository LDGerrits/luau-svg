//! Tells when something changed that a project is made from.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use notify::{
    Config, Event, EventKindMask, PollWatcher, RecommendedWatcher, RecursiveMode, Watcher,
};

use crate::project::Project;

/// A program may write a file in several goes.
const QUIET: Duration = Duration::from_millis(50);
const BETWEEN_LOOKS: Duration = Duration::from_millis(500);
/// Linux isn't told what another machine changes on these: a folder of Windows in WSL, a container's, or a network's.
const FAR: &[&str] = &[
    "9p",
    "drvfs",
    "nfs",
    "nfs4",
    "cifs",
    "smb3",
    "fuse",
    "virtiofs",
    "vboxsf",
    "prl_fs",
    "fakeowner",
];
/// What's drawn from, and what text is drawn with.
const INPUTS: &[&str] = &["svg", "ttf", "otf", "ttc", "otc"];
/// What's written here itself.
const OUTPUTS: &[&str] = &["luau", "lua", "ts", "tmp"];

/// Everything from before `wait` counts as well, so begin this before reading what it watches.
pub struct Watch {
    changes: Receiver<notify::Result<Event>>,
    config: Option<PathBuf>,
    _watcher: Box<dyn Watcher>,
}

impl Watch {
    /// `config` is the file the project comes from, which may be broken or gone.
    pub fn new(
        project: Option<&Project>,
        config: Option<&Path>,
        poll: bool,
    ) -> Result<Watch, String> {
        let mut places = config.map_or_else(Vec::new, |config| {
            vec![(config.parent().unwrap_or(Path::new("")).to_owned(), false)]
        });
        places.extend(project.iter().flat_map(|project| project.places()));
        let places = existing(places);

        let (to, changes) = channel();
        let is_far = poll || places.keys().any(|place| is_far(place));
        let native = (!is_far)
            .then(|| watcher::<RecommendedWatcher>(to.clone(), &places))
            .and_then(Result::ok);
        let watcher = match native {
            Some(watcher) => watcher,
            None => watcher::<PollWatcher>(to, &places).map_err(|error| error.to_string())?,
        };
        Ok(Watch {
            changes,
            config: config.and_then(Path::file_name).map(PathBuf::from),
            _watcher: watcher,
        })
    }
}

impl Watch {
    /// Until something changed, and nothing has for a moment.
    pub fn wait(&self) {
        while let Ok(event) = self.changes.recv() {
            if event.is_ok_and(|event| !self.matters(&event)) {
                continue;
            }
            while self.changes.recv_timeout(QUIET).is_ok() {}
            return;
        }
    }

    fn matters(&self, event: &Event) -> bool {
        event.need_rescan() || event.paths.iter().any(|path| self.is_input(path))
    }

    fn is_input(&self, path: &Path) -> bool {
        let end = path
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase();
        let is_config =
            self.config.is_some() && path.file_name().map(Path::new) == self.config.as_deref();
        // A folder takes all that's in it along.
        let is_folder = path.is_dir() || !path.exists() && !OUTPUTS.contains(&&*end);
        is_config || INPUTS.contains(&&*end) || is_folder
    }
}

fn watcher<W: Watcher + 'static>(
    to: Sender<notify::Result<Event>>,
    places: &BTreeMap<PathBuf, bool>,
) -> notify::Result<Box<dyn Watcher>> {
    let config = Config::default()
        .with_poll_interval(BETWEEN_LOOKS)
        .with_event_kinds(EventKindMask::CORE);
    let mut watcher = W::new(to, config)?;
    for (place, is_deep) in places {
        let mode = if *is_deep {
            RecursiveMode::Recursive
        } else {
            RecursiveMode::NonRecursive
        };
        watcher.watch(place, mode)?;
    }
    Ok(Box::new(watcher))
}

/// For a folder that isn't there yet, the nearest that is. The one above each says when it comes or goes.
fn existing(places: Vec<(PathBuf, bool)>) -> BTreeMap<PathBuf, bool> {
    let mut all = BTreeMap::new();
    for (place, is_deep) in places {
        let place = if place.as_os_str().is_empty() {
            PathBuf::from(".")
        } else {
            place
        };
        if let Some(there) = place.ancestors().find(|folder| folder.is_dir()) {
            *all.entry(there.to_owned()).or_default() |= is_deep && there == place;
        }
        if let Some(above) = place.parent().filter(|above| above.is_dir()) {
            all.entry(above.to_owned()).or_default();
        }
    }
    all
}

fn is_far(folder: &Path) -> bool {
    let (Ok(mounts), Ok(folder)) = (fs::read_to_string("/proc/mounts"), fs::canonicalize(folder))
    else {
        return false;
    };
    mounts
        .lines()
        .filter_map(|line| {
            let mut parts = line.split(' ').skip(1);
            let (at, kind) = (parts.next()?.replace("\\040", " "), parts.next()?);
            folder.starts_with(&at).then_some((at.len(), kind))
        })
        .max_by_key(|(length, _)| *length)
        .and_then(|(_, kind)| kind.split('.').next())
        .is_some_and(|kind| FAR.contains(&kind))
}
