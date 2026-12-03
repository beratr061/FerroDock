use std::str::FromStr;

use ferrodock_core::{AppError, Id};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyScope {
    Read,
    ReadSensitive,
    Deploy,
    Write,
    Delete,
}

impl KeyScope {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Read => "read",
            Self::ReadSensitive => "read:sensitive",
            Self::Deploy => "deploy",
            Self::Write => "write",
            Self::Delete => "delete",
        }
    }
}

impl FromStr for KeyScope {
    type Err = AppError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "read" => Ok(Self::Read),
            "read:sensitive" => Ok(Self::ReadSensitive),
            "deploy" => Ok(Self::Deploy),
            "write" => Ok(Self::Write),
            "delete" => Ok(Self::Delete),
            _ => Err(AppError::validation("API_KEY_SCOPE_INVALID").with_param("scope", value)),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectAccess {
    All,
    Only(Vec<Id>),
}

impl ProjectAccess {
    pub fn allows(&self, project_id: Option<Id>) -> bool {
        match self {
            Self::All => true,
            Self::Only(allowed) => project_id.is_some_and(|id| allowed.contains(&id)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limited_members_reach_only_their_projects() {
        let mine = Id::new();
        let limited = ProjectAccess::Only(vec![mine]);
        assert!(limited.allows(Some(mine)));
        assert!(!limited.allows(Some(Id::new())));
        assert!(!limited.allows(None));
        assert!(ProjectAccess::All.allows(None));
    }
}
