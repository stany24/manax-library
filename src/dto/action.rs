//! The user actions that need more than one permission, or a permission and one feature in particular. A server route
//! and a client button ask the same rule. Not on the wire: an action has no number.

use super::feature::FeatureType;
use super::permission::Permission;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Reading progress and continue reading (`GET api/me/progress`, `GET api/me/continue-reading`): what was read
    /// (`ReadChapterRead`) is told against the chapters of each serie (`ReadChapters`).
    ReadProgress,
    /// The client lists the problem types (`GET api/issues/chapters/reported/types`,
    /// `GET api/issues/series/reported/types`, `ReadAllIssues`), then reports (`POST api/issues/chapters/reported`,
    /// `POST api/issues/series/reported`, `WriteIssues`), all with `ReportedIssues`: automatic issues alone are not
    /// enough.
    ReportIssue,
    /// The client downloads the archive (`GET api/chapters/{id}/archive`, `ReadChapters`), then uploads the new one
    /// (`POST api/chapters/replacements`, `UploadChapter`).
    ReplaceChapter,
    /// Marking chapters read or unread: the client shows which are read (`GET api/series/{id}/reads`,
    /// `ReadChapterRead`), then changes them (`POST api/me/reads`, `POST api/me/reads/before/{id}`,
    /// `DELETE api/me/reads/{id}`, `WriteChapterRead`).
    WriteReads,
    /// The client shows the permissions of a user (`GET api/users/{id}/permissions`, `ReadPermissions`), then sets
    /// them (`PUT api/users/{id}/permissions`, `WritePermissions`).
    EditPermissions,
    /// A migration creates series (`POST api/series`, `WriteSeries`), then uploads their chapters
    /// (`POST api/chapters`, `UploadChapter`) and changes the titles of those already there
    /// (`PUT api/chapters/titles`, `UploadChapter`).
    Migrate,
}

impl Action {
    pub const ALL: &[Action] = &[
        Action::ReadProgress,
        Action::ReportIssue,
        Action::ReplaceChapter,
        Action::WriteReads,
        Action::EditPermissions,
        Action::Migrate,
    ];

    /// Every permission the action needs.
    pub fn permissions(self) -> &'static [Permission] {
        use Permission::*;
        match self {
            Action::ReadProgress => &[ReadChapterRead, ReadChapters],
            Action::ReportIssue => &[ReadAllIssues, WriteIssues],
            Action::ReplaceChapter => &[ReadChapters, UploadChapter],
            Action::WriteReads => &[ReadChapterRead, WriteChapterRead],
            Action::EditPermissions => &[ReadPermissions, WritePermissions],
            Action::Migrate => &[WriteSeries, UploadChapter],
        }
    }

    /// Features that must all be on, on top of what each permission's [`features`](Permission::features) asks.
    pub fn features(self) -> &'static [FeatureType] {
        match self {
            Action::ReportIssue => &[FeatureType::ReportedIssues],
            _ => &[],
        }
    }

    /// True when the user holds every permission, each one passes [`Permission::allowed`] and every feature of
    /// [`features`](Self::features) is on.
    pub fn allowed(self, holds: impl Fn(Permission) -> bool, enabled: impl Fn(FeatureType) -> bool) -> bool {
        self.permissions()
            .iter()
            .all(|permission| holds(*permission) && permission.allowed(&enabled))
            && self.features().iter().all(|feature| enabled(*feature))
    }
}

#[cfg(test)]
mod tests {
    use super::{Action, FeatureType, Permission};

    /// The action needs exactly these permissions and features: allowed with them, not with one of them missing.
    fn assert_action(action: Action, permissions: &[Permission], features: &[FeatureType]) {
        assert_eq!(action.permissions(), permissions, "{action:?}");
        assert_eq!(action.features(), features, "{action:?}");
        let held = |permission| permissions.contains(&permission);
        assert!(action.allowed(held, |_| true), "{action:?} with all it needs");
        for missing in permissions {
            let held = |permission| permission != *missing && permissions.contains(&permission);
            assert!(!action.allowed(held, |_| true), "{action:?} without {missing:?}");
        }
        for off in features {
            assert!(
                !action.allowed(held, |feature| feature != *off),
                "{action:?} with {off:?} off"
            );
        }
    }

    #[test]
    fn every_action_needs_all_it_names() {
        use Permission::*;
        for action in Action::ALL {
            match action {
                Action::ReadProgress => assert_action(*action, &[ReadChapterRead, ReadChapters], &[]),
                Action::ReportIssue => {
                    assert_action(*action, &[ReadAllIssues, WriteIssues], &[FeatureType::ReportedIssues])
                }
                Action::ReplaceChapter => assert_action(*action, &[ReadChapters, UploadChapter], &[]),
                Action::WriteReads => assert_action(*action, &[ReadChapterRead, WriteChapterRead], &[]),
                Action::EditPermissions => assert_action(*action, &[ReadPermissions, WritePermissions], &[]),
                Action::Migrate => assert_action(*action, &[WriteSeries, UploadChapter], &[]),
            }
        }
    }

    #[test]
    fn reporting_is_refused_with_only_automatic_issues() {
        let automatic = |feature| feature == FeatureType::AutomaticIssues;
        assert!(!Action::ReportIssue.allowed(|_| true, automatic));
    }
}
