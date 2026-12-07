use crate::{CURRENT_VERSION, Document, LoadError, Version};

struct Migration {
    from_major: u64,
    apply: fn(&mut Document) -> Result<(), LoadError>,
}

const MIGRATIONS: &[Migration] = &[Migration {
    from_major: 0,
    apply: v0_to_v1,
}];

fn version_error(message: impl std::fmt::Display) -> LoadError {
    LoadError::new(1, 1, "/format_version", message)
}

// The two schemas share their structure. Keep IDs, extension values and sidecars in place.
fn v0_to_v1(doc: &mut Document) -> Result<(), LoadError> {
    *doc.version_mut() = "1.0".parse().map_err(version_error)?;
    Ok(())
}

// The parser accepts minor numbers of arbitrary length and rejects leading zeroes.
fn minor_key(version: &Version) -> (usize, &str) {
    let (_, minor) = version.as_str().split_once('.').expect("validated version");
    (minor.len(), minor)
}

/// Upgrade through the registered major steps and then to the current minor.
pub fn migrate(mut doc: Document, from_version: &str) -> Result<Document, LoadError> {
    let from: Version = from_version.parse().map_err(version_error)?;
    if &from != doc.version() {
        return Err(version_error("source version differs from document"));
    }
    let current: Version = CURRENT_VERSION.parse().expect("valid current version");
    if from.major() == current.major() && minor_key(&from) > minor_key(&current) {
        return Err(version_error(
            "cannot migrate a newer minor version backwards",
        ));
    }
    for major in from.major()..current.major() {
        let step = MIGRATIONS
            .iter()
            .find(|s| s.from_major == major)
            .ok_or_else(|| version_error(format!("no migration registered for major {major}")))?;
        (step.apply)(&mut doc)?;
        if doc.version().major() != major + 1 {
            return Err(version_error("migration did not advance one major"));
        }
    }
    // Compatible minor additions are already decoded by the model.
    *doc.version_mut() = current;
    Ok(doc)
}
