//! The stdio session is bound once, before accepting any tool arguments.
use office_core::snapshot::digest;
use serde::Deserialize;
use std::{collections::BTreeMap, fs, io, path::Path};

#[derive(Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DocumentAccess {
    #[default]
    None,
    Read,
    Edit,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Actor {
    pub id: String,
    #[serde(default)]
    pub admin: bool,
    #[serde(default)]
    pub document_access: DocumentAccess,
    #[serde(skip)]
    local_os_user: bool,
}

pub use office_core::auth::{actor_kind as kind, human_id};

impl Actor {
    pub fn auth_method(&self) -> &'static str {
        if self.local_os_user {
            "local_os_user"
        } else {
            "session_credential"
        }
    }
    pub fn connect(root: &Path) -> io::Result<Self> {
        let path = root.join(".office-actors.json");
        Self::from_account_file(&path).map_err(|e| crate::workspace::path_error(&path, e))
    }
    fn accounts(path: &Path) -> io::Result<BTreeMap<String, Self>> {
        let mut options = fs::OpenOptions::new();
        options.read(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.custom_flags(rustix::fs::OFlags::NOFOLLOW.bits() as i32);
        }
        let file = options.open(path)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let metadata = file.metadata()?;
            if metadata.uid() != rustix::process::geteuid().as_raw() || metadata.mode() & 0o077 != 0
            {
                return Err(io::Error::from(io::ErrorKind::PermissionDenied));
            }
        }
        serde_json::from_reader(file).map_err(|_| io::ErrorKind::PermissionDenied.into())
    }
    pub fn reviewers(&self, root: &Path) -> io::Result<std::collections::BTreeSet<String>> {
        if self.local_os_user {
            return Ok([self.id.clone()].into());
        }
        Ok(Self::accounts(&root.join(".office-actors.json"))?
            .into_values()
            .filter(|a| human_id(&a.id) && a.document_access != DocumentAccess::None)
            .map(|a| a.id)
            .collect())
    }
    fn from_account_file(path: &Path) -> io::Result<Self> {
        let token = std::env::var_os("OFFICE_MCP_TOKEN");
        let denied = || {
            io::Error::new(
                io::ErrorKind::PermissionDenied,
                "接続資格情報を確認できません。",
            )
        };
        match path.symlink_metadata() {
            Err(e) if e.kind() == io::ErrorKind::NotFound && token.is_none() => {
                #[cfg(unix)]
                let id = format!("uid:{}", rustix::process::geteuid().as_raw());
                #[cfg(not(unix))]
                let id = {
                    let output = std::process::Command::new("whoami").output()?;
                    if !output.status.success() {
                        return Err(denied());
                    }
                    format!("user:{}", String::from_utf8_lossy(&output.stdout).trim())
                };
                return Ok(Self {
                    id,
                    admin: false,
                    document_access: DocumentAccess::Edit,
                    local_os_user: true,
                });
            }
            Ok(meta) if meta.is_file() => {}
            _ => return Err(denied()),
        }
        let token = token
            .and_then(|t| t.into_string().ok())
            .filter(|t| t.len() >= 32)
            .ok_or_else(denied)?;
        let mut accounts = Self::accounts(path)?;
        let actor = accounts
            .remove(&digest(token.as_bytes()))
            .ok_or_else(denied)?;
        if !(human_id(&actor.id) || matches!(kind(&actor.id), "agent" | "service"))
            || (!human_id(&actor.id)
                && (actor.admin || actor.document_access != DocumentAccess::None))
        {
            return Err(denied());
        }
        Ok(actor)
    }
}
