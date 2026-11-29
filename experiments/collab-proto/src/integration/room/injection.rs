//! Separate trial tools/call endpoint. The operator binds the connection's
//! bearer to an immutable room grant; the request has no actor or raw Yrs field.
use super::*;
use serde_json::json;
use std::{fs::File, path::PathBuf};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Access {
    pub room: Id,
    pub writer: Grant,
    pub token_sha256: String,
    pub edit: bool,
    pub acknowledge: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    jsonrpc: String,
    id: Value,
    method: String,
    params: Action,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "name", content = "arguments", deny_unknown_fields)]
enum Action {
    #[serde(rename = "collab_trial_splice")]
    Splice {
        operation: Id,
        block: Id,
        at: usize,
        delete: usize,
        text: String,
    },
    #[serde(rename = "collab_trial_set_cell")]
    SetCell {
        operation: Id,
        row: Id,
        column: Id,
        value: Value,
    },
    #[serde(rename = "collab_trial_delete_block")]
    DeleteBlock { operation: Id, block: Id },
    #[serde(rename = "collab_trial_delete_row")]
    DeleteRow { operation: Id, row: Id },
    #[serde(rename = "collab_trial_mark_read")]
    MarkRead {
        operation: Id,
        notice: super::super::Revival,
    },
}

impl Action {
    fn id(&self) -> Id {
        match self {
            Self::Splice { operation, .. }
            | Self::SetCell { operation, .. }
            | Self::DeleteBlock { operation, .. }
            | Self::DeleteRow { operation, .. }
            | Self::MarkRead { operation, .. } => *operation,
        }
    }

    fn target(&self) -> Id {
        match self {
            Self::Splice { block, .. } | Self::DeleteBlock { block, .. } => *block,
            Self::SetCell { row, .. } | Self::DeleteRow { row, .. } => *row,
            Self::MarkRead { notice, .. } => notice.block,
        }
    }

    fn apply(self, peer: &mut Peer) -> io::Result<()> {
        match self {
            Self::Splice {
                block,
                at,
                delete,
                text,
                ..
            } => peer.edit_jmd(&Op::Splice {
                id: block,
                at,
                delete,
                text,
            }),
            Self::SetCell {
                row, column, value, ..
            } => peer.edit_sheet(SheetEdit::Cell { row, column, value }),
            Self::DeleteBlock { block, .. } => peer.edit_jmd(&Op::Delete { id: block }),
            Self::DeleteRow { row, .. } => peer.edit_sheet(SheetEdit::DeleteRow(row)),
            Self::MarkRead { notice, .. } => peer.mark_read(notice),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Receipt {
    pub operation: Id,
    pub writer: Grant,
    pub origin: String,
    pub target: Id,
    pub edit_sequence: Option<u32>,
    pub argument_hash: String,
}

fn receipt_key(slot: u8, operation: Id) -> String {
    format!("injection/{slot}/{operation}")
}

impl Peer {
    // Fork the actor locally, then publish the full update and receipt together.
    // Failure before the rename leaves both the live peer and disk unchanged.
    fn publish<T>(
        &mut self,
        path: &Path,
        change: impl FnOnce(&mut Peer) -> io::Result<T>,
    ) -> io::Result<T> {
        let bytes = self.checkpoint_bytes()?;
        let mut staged = self.room.resume_bytes(self.writer.device, &bytes)?;
        let result = change(&mut staged)?;
        let bytes = staged.checkpoint_bytes()?;
        super::super::replace_file(path, &bytes, || *self = staged)?;
        Ok(result)
    }

    pub fn injection_receipt(&self, slot: u8, operation: Id) -> io::Result<Option<Receipt>> {
        self.doc
            .replica()
            .store
            .field(&receipt_key(slot, operation))
            .map(|s| serde_json::from_str(&s).map_err(io::Error::other))
            .transpose()
    }
}

fn denied() -> io::Error {
    io::Error::new(
        io::ErrorKind::PermissionDenied,
        "credential does not grant this operation",
    )
}

impl Access {
    fn execute(
        &self,
        token: &str,
        peer: &mut Peer,
        path: &Path,
        action: Action,
    ) -> io::Result<(Receipt, bool)> {
        let allowed = match &action {
            Action::MarkRead { notice, .. } => {
                self.acknowledge
                    && peer
                        .room
                        .assignment(notice.recipient)
                        .is_some_and(|owner| owner.device.principal == self.writer.device.principal)
            }
            _ => self.edit,
        };
        if token.is_empty()
            || digest(token.as_bytes()) != self.token_sha256
            || self.room != peer.room.id
            || self.writer != peer.writer()
            || !allowed
        {
            return Err(denied());
        }
        let operation = action.id();
        let argument_hash = digest(&serde_json::to_vec(&action).map_err(io::Error::other)?);
        if let Some(existing) = peer.injection_receipt(self.writer.slot, operation)? {
            if existing.writer != self.writer || existing.argument_hash != argument_hash {
                return Err(invalid(
                    "operation ID was already committed with different arguments",
                ));
            }
            return Ok((existing, true));
        }
        let receipt = peer.publish(path, |staged| {
            let target = action.target();
            let is_edit = !matches!(action, Action::MarkRead { .. });
            action.apply(staged)?;
            let receipt = Receipt {
                operation,
                writer: self.writer,
                target,
                argument_hash,
                origin: format!("agent:{}", self.writer.device.principal),
                edit_sequence: is_edit.then(|| staged.activity(target, self.writer.slot).last),
            };
            let frame = staged.doc.replica_mut().store.commit(Change {
                id: operation,
                fields: vec![(
                    receipt_key(self.writer.slot, operation),
                    serde_json::to_string(&receipt).map_err(io::Error::other)?,
                )],
                placement: None,
                text: None,
            });
            staged.record(&frame);
            Ok(receipt)
        })?;
        Ok((receipt, false))
    }

    fn call(&self, token: &str, peer: &mut Peer, path: &Path, bytes: &[u8]) -> Value {
        let error = |id: Value, code: i32, message: &str| json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}});
        let value: Value = match serde_json::from_slice(bytes) {
            Ok(v) => v,
            Err(_) => return error(Value::Null, -32700, "invalid JSON"),
        };
        let id = value.get("id").cloned().unwrap_or(Value::Null);
        let request: Request = match serde_json::from_value(value) {
            Ok(r) => r,
            Err(_) => return error(id, -32602, "invalid trial call or arguments"),
        };
        if request.jsonrpc != "2.0" || !(request.id.is_string() || request.id.is_number()) {
            return error(Value::Null, -32600, "invalid JSON-RPC request");
        }
        if request.method != "tools/call" {
            return error(id, -32601, "expected tools/call");
        }
        match self.execute(token, peer, path, request.params) {
            Ok((receipt, replayed)) => {
                json!({"jsonrpc":"2.0","id":id,"result":{"structuredContent":{"receipt":receipt,"replayed":replayed}}})
            }
            Err(e) => error(
                id,
                if e.kind() == io::ErrorKind::PermissionDenied {
                    -32001
                } else {
                    -32002
                },
                &e.to_string(),
            ),
        }
    }
}

/// Owns the one external writer for the entire connection. The trusted host
/// can continue to exchange deltas while the agent issues typed calls.
pub struct InjectionSession {
    access: Access,
    peer: Peer,
    path: PathBuf,
    _lock: File,
}

impl InjectionSession {
    pub fn open(room: &Room, path: &Path, access: Access) -> io::Result<Self> {
        let lock = lock_checkpoint(path)?;
        let peer = room.resume(access.writer.device, path)?;
        if access.room != room.id || peer.writer != access.writer {
            return Err(denied());
        }
        Ok(Self {
            access,
            peer,
            path: path.into(),
            _lock: lock,
        })
    }

    pub fn peer(&self) -> &Peer {
        &self.peer
    }

    /// The host may use a TCP stream here between calls on the same session.
    pub fn deliver(
        &mut self,
        route: &delivery::Route,
        reader: &mut impl io::Read,
    ) -> io::Result<Vec<Notice>> {
        self.peer
            .publish(&self.path, |staged| Ok(route.deliver(staged, reader)?.1))
    }

    pub fn call(&mut self, token: &str, json_rpc: &[u8]) -> Value {
        self.access
            .call(token, &mut self.peer, &self.path, json_rpc)
    }
}
