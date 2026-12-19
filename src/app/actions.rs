use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ActionId {
    Open,
    Init,
    Clone,
    Refresh,
    Pull,
    Fetch,
    FetchAll,
    Push,
    Commit,
    Stage,
    Unstage,
    Discard,
    SaveStash,
    ApplyStash,
    Log,
    CommitAndPush,
    CreateBranch,
    SwitchBranch,
    DeleteBranch,
    CreateTag,
    DeleteTag,
    Merge,
    Rebase,
    CherryPick,
    Revert,
    Reset,
    Continue,
    Skip,
    Abort,
}

impl ActionId {
    pub fn label(self) -> &'static str {
        match self {
            Self::Open => "Open",
            Self::Init => "Init",
            Self::Clone => "Clone",
            Self::Refresh => "Refresh",
            Self::Pull => "Pull",
            Self::Fetch => "Fetch",
            Self::FetchAll => "Fetch All",
            Self::Push => "Push",
            Self::Commit => "Commit",
            Self::Stage => "Stage",
            Self::Unstage => "Unstage",
            Self::Discard => "Discard",
            Self::SaveStash => "Save Stash",
            Self::ApplyStash => "Apply Stash",
            Self::Log => "Log",
            Self::CommitAndPush => "Commit & Push",
            Self::CreateBranch => "Create branch",
            Self::SwitchBranch => "Switch branch",
            Self::DeleteBranch => "Delete branch",
            Self::CreateTag => "Create tag",
            Self::DeleteTag => "Delete tag",
            Self::Merge => "Merge",
            Self::Rebase => "Rebase",
            Self::CherryPick => "Cherry-pick",
            Self::Revert => "Revert commit",
            Self::Reset => "Reset",
            Self::Continue => "Continue",
            Self::Skip => "Skip",
            Self::Abort => "Abort",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionScope {
    Application,
    Repository,
    Files,
    Commit,
    Remote,
}

pub struct ActionDescriptor {
    pub id: ActionId,
    pub scope: ActionScope,
    pub requires_confirmation: bool,
}
impl ActionId {
    pub fn descriptor(self) -> ActionDescriptor {
        use ActionId::*;
        ActionDescriptor {
            id: self,
            scope: match self {
                Open | Init | Clone => ActionScope::Application,
                Stage | Unstage | Discard => ActionScope::Files,
                Commit | CommitAndPush => ActionScope::Commit,
                Pull | Fetch | FetchAll | Push => ActionScope::Remote,
                _ => ActionScope::Repository,
            },
            requires_confirmation: matches!(
                self,
                Discard
                    | DeleteBranch
                    | DeleteTag
                    | Merge
                    | Rebase
                    | CherryPick
                    | Revert
                    | Reset
                    | Continue
                    | Skip
                    | Abort
            ),
        }
    }
}

impl ActionId {
    pub const ALL: &[Self] = &[
        Self::Open,
        Self::Init,
        Self::Clone,
        Self::Refresh,
        Self::Log,
        Self::Pull,
        Self::Fetch,
        Self::FetchAll,
        Self::Push,
        Self::Commit,
        Self::CommitAndPush,
        Self::Stage,
        Self::Unstage,
        Self::Discard,
        Self::SaveStash,
        Self::ApplyStash,
        Self::CreateBranch,
        Self::SwitchBranch,
        Self::DeleteBranch,
        Self::CreateTag,
        Self::DeleteTag,
        Self::Merge,
        Self::Rebase,
        Self::CherryPick,
        Self::Revert,
        Self::Reset,
        Self::Continue,
        Self::Skip,
        Self::Abort,
    ];
    pub fn advanced(self) -> Option<crate::git::advanced::AdvancedAction> {
        use crate::git::advanced::{AdvancedAction, ResetMode};
        Some(match self {
            Self::Merge => AdvancedAction::Merge {
                target: String::new(),
                ff_only: false,
            },
            Self::Rebase => AdvancedAction::Rebase {
                target: String::new(),
            },
            Self::CherryPick => AdvancedAction::CherryPick {
                targets: vec![String::new()],
                mainline: None,
            },
            Self::Revert => AdvancedAction::Revert {
                target: String::new(),
                mainline: None,
            },
            Self::Reset => AdvancedAction::Reset {
                target: String::new(),
                mode: ResetMode::Mixed,
            },
            _ => return None,
        })
    }
    pub fn reference(self) -> Option<crate::git::ref_operations::RefAction> {
        use crate::git::ref_operations::RefAction;
        Some(match self {
            Self::CreateBranch => RefAction::CreateBranch {
                name: String::new(),
                start: "HEAD".into(),
            },
            Self::SwitchBranch => RefAction::SwitchBranch {
                name: String::new(),
            },
            Self::DeleteBranch => RefAction::DeleteBranch {
                name: String::new(),
            },
            Self::CreateTag => RefAction::CreateTag {
                name: String::new(),
                start: "HEAD".into(),
            },
            Self::DeleteTag => RefAction::DeleteTag {
                name: String::new(),
            },
            _ => return None,
        })
    }
}
