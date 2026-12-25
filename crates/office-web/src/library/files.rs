use super::{Library, check_stem, is_document};
use crate::document::Error;
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileRequest {
    pub name: String,
    pub new_name: Option<String>,
}
#[derive(Serialize)]
pub struct TrashEntry {
    name: String,
    original: String,
}
fn invalid_name() -> Error {
    Error::new(400, "フォルダ内のファイル名を指定してください。")
}
fn conflict() -> Error {
    Error::new(
        409,
        "同じ名前の文書か署名の記録があります。名前を変更してください。",
    )
}
fn check_component(name: &str) -> Result<(), Error> {
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.contains(['/', '\\'])
        || name.chars().any(char::is_control)
    {
        return Err(invalid_name());
    }
    Ok(())
}
fn regular(path: &Path) -> Result<bool, Error> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() => Ok(true),
        Ok(_) => Err(Error::new(400, "通常のファイルを指定してください。")),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}
fn folder(parent: &Path, name: &str, create: bool) -> Result<PathBuf, Error> {
    let path = parent.join(name);
    if create {
        match fs::create_dir(&path) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e.into()),
        }
    }
    match fs::symlink_metadata(&path) {
        Ok(meta) if meta.is_dir() => Ok(path),
        Ok(_) => Err(invalid_name()),
        Err(e) if !create && e.kind() == io::ErrorKind::NotFound => Ok(path),
        Err(e) => Err(e.into()),
    }
}
fn original_name(name: &str) -> Option<&str> {
    let (stamp, original) = name.split_once('-')?;
    chrono::NaiveDateTime::parse_from_str(stamp, "%Y%m%dT%H%M%S%.9fZ").ok()?;
    is_document(original).then_some(original)
}
impl Library {
    pub fn lock(&self) -> Result<fs::File, Error> {
        Ok(office_core::snapshot::directory_lock(&self.directory)?)
    }
    pub fn trash_entries(&self) -> Result<Vec<TrashEntry>, Error> {
        let path = folder(&self.directory, ".trash", false)?;
        let dir = match fs::read_dir(path) {
            Ok(dir) => dir,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(vec![]),
            Err(e) => return Err(e.into()),
        };
        let mut files = Vec::new();
        for item in dir {
            let item = item?;
            let Some(name) = item.file_name().into_string().ok() else {
                continue;
            };
            if item.file_type()?.is_file()
                && let Some(original) = original_name(&name)
            {
                files.push(TrashEntry {
                    original: original.to_owned(),
                    name,
                });
            }
        }
        files.sort_by(|a, b| b.name.cmp(&a.name));
        Ok(files)
    }
    pub fn rename(&self, request: &FileRequest) -> Result<String, Error> {
        let _lock = self.lock()?;
        check_component(&request.name)?;
        let stem = request.new_name.as_deref().ok_or_else(invalid_name)?.trim();
        check_component(stem)?;
        check_stem(stem)?;
        let ext = Path::new(&request.name)
            .extension()
            .and_then(|s| s.to_str())
            .ok_or_else(invalid_name)?;
        let dest = format!("{stem}.{ext}");
        transfer(&self.directory, &request.name, &self.directory, &dest)?;
        Ok(dest)
    }
    pub fn remove(&self, name: &str) -> Result<String, Error> {
        let _lock = self.lock()?;
        check_component(name)?;
        let trash = folder(&self.directory, ".trash", true)?;
        let dest = format!("{}-{name}", chrono::Utc::now().format("%Y%m%dT%H%M%S%.9fZ"));
        transfer(&self.directory, name, &trash, &dest)?;
        Ok(dest)
    }
    pub fn restore(&self, name: &str) -> Result<String, Error> {
        let _lock = self.lock()?;
        check_component(name)?;
        let dest = original_name(name).ok_or_else(invalid_name)?;
        let trash = folder(&self.directory, ".trash", false)?;
        transfer(&trash, name, &self.directory, dest)?;
        Ok(dest.to_owned())
    }
}
fn link(from: &Path, to: &Path) -> Result<(), Error> {
    fs::hard_link(from, to).map_err(|e| {
        if e.kind() == io::ErrorKind::AlreadyExists {
            conflict()
        } else {
            e.into()
        }
    })
}
/// Reserve both destinations before unlinking either source. The directory
/// lock is shared with save/sign, and hard links never replace occupied names.
fn transfer(from: &Path, name: &str, to: &Path, new: &str) -> Result<(), Error> {
    if !is_document(name) || !is_document(new) {
        return Err(invalid_name());
    }
    let src = from.join(name);
    let dst = to.join(new);
    if !regular(&src)? {
        return Err(Error::new(
            404,
            "文書が見つかりません。入口から開き直してください。",
        ));
    }
    let old_record = folder(from, ".signing", false)?.join(format!("{name}.json"));
    let signed = regular(&old_record)?;
    let new_record = folder(to, ".signing", signed)?.join(format!("{new}.json"));
    if regular(&dst)? || regular(&new_record)? {
        return Err(conflict());
    }
    #[cfg(all(feature = "stress-hooks", debug_assertions))]
    office_core::stress_hooks::reach("transfer-checked");
    link(&src, &dst)?;
    if signed {
        if let Err(e) = link(&old_record, &new_record) {
            fs::remove_file(&dst)?;
            return Err(e);
        }
        if let Err(e) = fs::remove_file(&old_record) {
            fs::remove_file(&new_record)?;
            fs::remove_file(&dst)?;
            return Err(e.into());
        }
    }
    if let Err(e) = fs::remove_file(&src) {
        if signed {
            link(&new_record, &old_record)?;
            fs::remove_file(&new_record)?;
        }
        fs::remove_file(&dst)?;
        return Err(e.into());
    }
    Ok(())
}
