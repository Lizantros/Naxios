use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::{CoreError, CoreResult};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Capability {
    ReadProjectContext,
    CreateAndUpdateIssues,
    PlanSprints,
    CreateBranches,
    CommitChanges,
    PushToRemote,
    MergeBranches,
    DeleteProject,
}

impl Capability {
    pub const ALL: [Capability; 8] = [
        Capability::ReadProjectContext,
        Capability::CreateAndUpdateIssues,
        Capability::PlanSprints,
        Capability::CreateBranches,
        Capability::CommitChanges,
        Capability::PushToRemote,
        Capability::MergeBranches,
        Capability::DeleteProject,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Capability::ReadProjectContext => "Read project context",
            Capability::CreateAndUpdateIssues => "Create and update issues",
            Capability::PlanSprints => "Plan sprints",
            Capability::CreateBranches => "Create branches",
            Capability::CommitChanges => "Commit changes",
            Capability::PushToRemote => "Push to remote",
            Capability::MergeBranches => "Merge branches",
            Capability::DeleteProject => "Delete project",
        }
    }

    pub fn as_key(&self) -> &'static str {
        match self {
            Capability::ReadProjectContext => "read_project_context",
            Capability::CreateAndUpdateIssues => "create_and_update_issues",
            Capability::PlanSprints => "plan_sprints",
            Capability::CreateBranches => "create_branches",
            Capability::CommitChanges => "commit_changes",
            Capability::PushToRemote => "push_to_remote",
            Capability::MergeBranches => "merge_branches",
            Capability::DeleteProject => "delete_project",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        match key {
            "read_project_context" => Some(Capability::ReadProjectContext),
            "create_and_update_issues" => Some(Capability::CreateAndUpdateIssues),
            "plan_sprints" => Some(Capability::PlanSprints),
            "create_branches" => Some(Capability::CreateBranches),
            "commit_changes" => Some(Capability::CommitChanges),
            "push_to_remote" => Some(Capability::PushToRemote),
            "merge_branches" => Some(Capability::MergeBranches),
            "delete_project" => Some(Capability::DeleteProject),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum PermissionLevel {
    Allowed,
    Approval,
    Blocked,
}

impl PermissionLevel {
    pub fn label(&self) -> &'static str {
        match self {
            PermissionLevel::Allowed => "Allowed",
            PermissionLevel::Approval => "Approval",
            PermissionLevel::Blocked => "Blocked",
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            PermissionLevel::Allowed => "allowed",
            PermissionLevel::Approval => "approval",
            PermissionLevel::Blocked => "blocked",
        }
    }

    pub fn from_str_loose(s: &str) -> Self {
        match s {
            "allowed" => PermissionLevel::Allowed,
            "approval" => PermissionLevel::Approval,
            _ => PermissionLevel::Blocked,
        }
    }

    pub fn cycle(&self) -> Self {
        match self {
            PermissionLevel::Allowed => PermissionLevel::Approval,
            PermissionLevel::Approval => PermissionLevel::Blocked,
            PermissionLevel::Blocked => PermissionLevel::Allowed,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct McpClient {
    pub id: String,
    pub name: String,
    pub initials: String,
    pub mode_label: String,
    pub connected: bool,
    pub permissions: BTreeMap<Capability, PermissionLevel>,
}

impl McpClient {
    pub fn check(&self, capability: Capability) -> CoreResult<()> {
        match self
            .permissions
            .get(&capability)
            .copied()
            .unwrap_or(PermissionLevel::Blocked)
        {
            PermissionLevel::Allowed => Ok(()),
            PermissionLevel::Approval => Err(CoreError::ApprovalRequired(format!(
                "{} requires human approval for '{}'",
                self.name,
                capability.label()
            ))),
            PermissionLevel::Blocked => Err(CoreError::PermissionDenied(format!(
                "{} is blocked from '{}'",
                self.name,
                capability.label()
            ))),
        }
    }

    pub fn is_read_write(&self) -> bool {
        self.permissions
            .iter()
            .any(|(cap, lvl)| *cap != Capability::ReadProjectContext && *lvl == PermissionLevel::Allowed)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ApprovalRequest {
    pub id: String,
    pub client_id: String,
    pub client_name: String,
    pub action: String,
    pub target: String,
    pub reason: String,
    pub created_at: String,
    pub status: ApprovalStatus,
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub args_hash: Option<String>,
    #[serde(default)]
    pub revision: Option<String>,
    #[serde(default)]
    pub expires_at: Option<i64>,
    #[serde(default)]
    pub consumed_at: Option<i64>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum ApprovalStatus {
    Pending,
    Approved,
    Rejected,
    Expired,
    Consumed,
}

impl ApprovalStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            ApprovalStatus::Pending => "pending",
            ApprovalStatus::Approved => "approved",
            ApprovalStatus::Rejected => "rejected",
            ApprovalStatus::Expired => "expired",
            ApprovalStatus::Consumed => "consumed",
        }
    }

    pub fn from_str_loose(s: &str) -> Self {
        match s {
            "approved" => ApprovalStatus::Approved,
            "rejected" => ApprovalStatus::Rejected,
            "expired" => ApprovalStatus::Expired,
            "consumed" => ApprovalStatus::Consumed,
            _ => ApprovalStatus::Pending,
        }
    }
}

/// Normalize a repository path for cross-project identity and lock sharing.
/// On Windows, paths are case-insensitive and may mix `/` and `\`.
pub fn normalize_repo_path(path: &str) -> String {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let candidate = std::fs::canonicalize(trimmed)
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| trimmed.to_string());
    let mut normalized = candidate.replace('\\', "/");
    if let Some(stripped) = normalized.strip_prefix("//?/") {
        normalized = stripped.to_string();
    }
    while normalized.len() > 1 && normalized.ends_with('/') && !normalized.ends_with(":/") {
        normalized.pop();
    }
    if cfg!(windows) {
        normalized.to_lowercase()
    } else {
        normalized
    }
}

/// Produce a deterministic canonical SHA-256 hex digest of JSON arguments,
/// excluding transport-only fields (`approval_id`, `client_id`) so any
/// mutation to the actual operation arguments invalidates an approval token.
pub fn canonical_args_hash(value: &serde_json::Value) -> String {
    let mut buf = String::new();
    write_canonical_json(value, &mut buf, true);
    sha256_hex(buf.as_bytes())
}

fn write_canonical_json(value: &serde_json::Value, out: &mut String, strip_meta: bool) {
    match value {
        serde_json::Value::Null => out.push_str("null"),
        serde_json::Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        serde_json::Value::Number(n) => out.push_str(&n.to_string()),
        serde_json::Value::String(s) => {
            out.push_str(&serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into()));
        }
        serde_json::Value::Array(arr) => {
            out.push('[');
            for (i, item) in arr.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_canonical_json(item, out, false);
            }
            out.push(']');
        }
        serde_json::Value::Object(map) => {
            let mut keys: Vec<&String> = map
                .keys()
                .filter(|k| !(strip_meta && matches!(k.as_str(), "approval_id" | "client_id")))
                .collect();
            keys.sort();
            out.push('{');
            for (i, k) in keys.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&serde_json::to_string(k).unwrap_or_else(|_| "\"\"".into()));
                out.push(':');
                write_canonical_json(&map[*k], out, false);
            }
            out.push('}');
        }
    }
}

/// Minimal, zero-dependency FIPS 180-4 SHA-256 implementation returning lowercase hex.
pub fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64) * 8;
    let mut padded = data.to_vec();
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[4 * i],
                chunk[4 * i + 1],
                chunk[4 * i + 2],
                chunk[4 * i + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut hex = String::with_capacity(64);
    for word in h {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{word:08x}");
    }
    hex
}

/// Replace the value of sensitive JSON keys, whatever the spacing around the colon.
fn redact_json_values(input: &str) -> String {
    const KEYS: [&str; 4] = ["\"token\"", "\"secret\"", "\"password\"", "\"api_key\""];
    // ASCII lowercasing keeps byte offsets aligned with `input`.
    let lower = input.to_ascii_lowercase();
    let mut out = String::with_capacity(input.len());
    let mut pos = 0;
    while let Some(key_end) = KEYS
        .iter()
        .filter_map(|k| lower[pos..].find(k).map(|i| pos + i + k.len()))
        .min()
    {
        out.push_str(&input[pos..key_end]);
        pos = key_end;
        let Some(value) = input[pos..].trim_start().strip_prefix(':') else {
            continue;
        };
        let value = value.trim_start();
        let len = if let Some(quoted) = value.strip_prefix('"') {
            let mut escaped = false;
            quoted
                .char_indices()
                .find(|&(_, c)| {
                    let closes = c == '"' && !escaped;
                    escaped = c == '\\' && !escaped;
                    closes
                })
                .map_or(value.len(), |(i, _)| i + 2)
        } else {
            value
                .find(|c: char| c == ',' || c == '}' || c == ']' || c.is_whitespace())
                .unwrap_or(value.len())
        };
        out.push_str(":\"[REDACTED]\"");
        pos = input.len() - value.len() + len;
    }
    out.push_str(&input[pos..]);
    out
}

/// Redact credentials, tokens, PEM blocks, and secret key-value pairs before persisting to audit logs or exports.
pub fn redact_sensitive(input: &str) -> String {
    let lower = input.to_ascii_lowercase();
    if lower.contains("begin private key")
        || lower.contains("begin rsa private key")
        || lower.contains("begin openssh private key")
        || lower.contains("private key")
    {
        return "[REDACTED PRIVATE KEY]".into();
    }
    let input = redact_json_values(input);
    const SENSITIVE_MARKERS: [&str; 11] = [
        "ghp_",
        "github_pat_",
        "sk-",
        "aiza",
        "bearer ",
        "authorization:",
        "password=",
        "passwd=",
        "secret=",
        "token=",
        "api_key=",
    ];
    if SENSITIVE_MARKERS.iter().any(|m| lower.contains(m)) {
        let mut out = String::with_capacity(input.len());
        let mut redact_next = false;
        for (i, token) in input.split_whitespace().enumerate() {
            if i > 0 {
                out.push(' ');
            }
            let tlow = token.to_ascii_lowercase();
            if redact_next {
                if tlow == "bearer" || tlow == "basic" {
                    out.push_str(token);
                    continue;
                }
                out.push_str("[REDACTED]");
                redact_next = false;
                continue;
            }
            let triggers_next = tlow.ends_with("bearer") || tlow.ends_with("authorization:");
            if triggers_next {
                out.push_str(token);
                redact_next = true;
                continue;
            }
            let is_secret = SENSITIVE_MARKERS.iter().any(|m| tlow.contains(m.trim()))
                || tlow.starts_with("ghp_")
                || tlow.starts_with("github_pat_")
                || tlow.starts_with("sk-")
                || tlow.starts_with("aiza");
            if is_secret {
                if let Some((k, _)) = token.split_once('=') {
                    out.push_str(k);
                    out.push_str("=[REDACTED]");
                } else {
                    out.push_str("[REDACTED]");
                }
            } else {
                out.push_str(token);
            }
        }
        return out.chars().take(240).collect();
    }
    input.chars().take(240).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_json_and_header_secrets_in_every_spacing() {
        for input in [
            r#"{"token":"hunter2"}"#,
            r#"{"a":1, "token":"hunter2"}"#,
            r#"{"secret": "hunter2", "b": 2}"#,
            r#"{"password" : "x hunter2"}"#,
            r#"{"api_key":"a\"hunter2"}"#,
            r#"{"token":hunter2}"#,
            r#"{"token":"hunter2"#,
            r#"curl -H "Authorization: Basic hunter2""#,
            "Authorization:Bearer hunter2",
        ] {
            let out = redact_sensitive(input);
            assert!(!out.contains("hunter2"), "{input} -> {out}");
        }
        assert_eq!(
            redact_sensitive(r#"{"token":"é", "b": 2}"#),
            r#"{"token":"[REDACTED]", "b": 2}"#
        );
        assert_eq!(redact_sensitive("plain \"token\" word"), "plain \"token\" word");
    }

    #[test]
    fn permission_check_enforces_levels() {
        let mut perms = BTreeMap::new();
        perms.insert(Capability::ReadProjectContext, PermissionLevel::Allowed);
        perms.insert(Capability::PushToRemote, PermissionLevel::Approval);
        perms.insert(Capability::DeleteProject, PermissionLevel::Blocked);

        let client = McpClient {
            id: "claude-code".into(),
            name: "Claude Code".into(),
            initials: "C".into(),
            mode_label: "Read / write".into(),
            connected: true,
            permissions: perms,
        };

        assert!(client.check(Capability::ReadProjectContext).is_ok());
        assert!(matches!(
            client.check(Capability::PushToRemote),
            Err(CoreError::ApprovalRequired(_))
        ));
        assert!(matches!(
            client.check(Capability::DeleteProject),
            Err(CoreError::PermissionDenied(_))
        ));
    }
}
