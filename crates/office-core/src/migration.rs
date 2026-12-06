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

/// Upgrade the previous major through registered forward steps. An exact
/// current version is already migrated. A newer minor cannot be migrated backwards.
pub fn migrate(mut doc: Document, from_version: &str) -> Result<Document, LoadError> {
    let from: Version = from_version.parse().map_err(version_error)?;
    if &from != doc.version() {
        return Err(version_error("source version differs from document"));
    }
    let current: Version = CURRENT_VERSION.parse().expect("valid current version");
    if from == current {
        return Ok(doc);
    }
    if current.major().checked_sub(1) != Some(from.major()) {
        return Err(version_error(
            "migration requires the previous major version",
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
    Ok(doc)
}
