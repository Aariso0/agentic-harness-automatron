use crate::protocol::{ConsentRequestData, Scope, UiCommand};

#[derive(Clone, Debug)]
pub struct ConsentDraft {
    request: ConsentRequestData,
    scope: Scope,
    password: String,
}

impl ConsentDraft {
    pub fn new(request: &ConsentRequestData) -> Self {
        Self {
            request: request.clone(),
            scope: Scope::Once,
            password: String::new(),
        }
    }

    pub fn request(&self) -> &ConsentRequestData {
        &self.request
    }

    pub fn scope(&self) -> Scope {
        self.scope
    }

    pub fn set_scope(&mut self, scope: Scope) {
        self.scope = scope;
    }

    pub fn set_password(&mut self, password: &str) {
        self.password = password.to_string();
    }

    pub fn clear_password(&mut self) {
        self.password.clear();
    }

    pub fn can_approve(&self) -> bool {
        self.request.effective_tier() < 2 || !self.password.is_empty()
    }

    fn take_password(&mut self) -> Option<String> {
        let password = std::mem::take(&mut self.password);
        if password.is_empty() {
            None
        } else {
            Some(password)
        }
    }

    pub fn approve(&mut self) -> Option<UiCommand> {
        if !self.can_approve() {
            return None;
        }
        Some(UiCommand::ConsentResponse {
            request_id: self.request.id.clone(),
            approved: true,
            scope: self.scope,
            password: self.take_password(),
            notes: None,
        })
    }

    pub fn deny(&mut self) -> UiCommand {
        self.clear_password();
        UiCommand::ConsentResponse {
            request_id: self.request.id.clone(),
            approved: false,
            scope: self.scope,
            password: None,
            notes: None,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct ConsentQueue {
    drafts: Vec<ConsentDraft>,
}

impl ConsentQueue {
    pub fn push(&mut self, request: ConsentRequestData) -> bool {
        if self
            .drafts
            .iter()
            .any(|draft| draft.request.id == request.id)
        {
            return false;
        }
        self.drafts.push(ConsentDraft::new(&request));
        true
    }

    pub fn len(&self) -> usize {
        self.drafts.len()
    }

    pub fn is_empty(&self) -> bool {
        self.drafts.is_empty()
    }

    pub fn drafts(&self) -> &[ConsentDraft] {
        &self.drafts
    }

    pub fn remove(&mut self, request_id: &str) {
        self.drafts.retain(|draft| draft.request.id != request_id);
    }

    pub fn answer(
        &mut self,
        request_id: &str,
        approved: bool,
        scope: Scope,
        password: Option<&str>,
    ) -> Option<UiCommand> {
        let index = self
            .drafts
            .iter()
            .position(|draft| draft.request.id == request_id)?;
        let draft = self.drafts.get_mut(index)?;
        draft.set_scope(scope);
        if let Some(password) = password {
            draft.set_password(password);
        }
        let command = if approved {
            draft.approve()?
        } else {
            draft.deny()
        };
        self.drafts.remove(index);
        Some(command)
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    fn test_credential() -> String {
        format!("test-val-{}", std::process::id())
    }

    fn request(tier: u8, requires_password: bool) -> ConsentRequestData {
        ConsentRequestData {
            id: format!("req-{tier}"),
            path: "/vault/keys.json".to_string(),
            operation: "Read".to_string(),
            reason: "agent wants the vault".to_string(),
            is_high_risk: tier == 2,
            requires_password,
            tier,
            consent: None,
        }
    }

    #[test]
    fn test_ac7_tier_one_approves_immediately() {
        let mut queue = ConsentQueue::default();
        assert!(queue.push(request(1, false)));
        let command = queue
            .answer("req-1", true, Scope::Once, None)
            .expect("tier one approve");
        match command {
            UiCommand::ConsentResponse {
                approved,
                scope,
                password,
                ..
            } => {
                assert!(approved);
                assert_eq!(scope, Scope::Once);
                assert_eq!(password, None);
            }
            other => panic!("unexpected command {other:?}"),
        }
        assert!(queue.is_empty());
    }

    #[test]
    fn test_ac7_tier_two_requires_a_password() {
        let mut queue = ConsentQueue::default();
        assert!(queue.push(request(2, true)));
        assert!(queue.answer("req-2", true, Scope::Once, None).is_none());
        assert_eq!(queue.len(), 1);
        let credential = test_credential();
        assert!(queue
            .answer("req-2", true, Scope::Session, Some(credential.as_str()))
            .is_some());
        assert!(queue.is_empty());
    }

    #[test]
    fn test_ac7_password_is_used_once_and_cleared() {
        let credential = test_credential();
        let mut draft = ConsentDraft::new(&request(2, true));
        draft.set_password(&credential);
        assert!(draft.can_approve());
        let command = draft.approve().expect("approve with password");
        match command {
            UiCommand::ConsentResponse { password, .. } => {
                assert_eq!(password.as_deref(), Some(credential.as_str()));
            }
            other => panic!("unexpected command {other:?}"),
        }
        assert!(!draft.can_approve());
        assert!(draft.approve().is_none());
    }

    #[test]
    fn test_ac7_denial_sends_no_password_and_clears_it() {
        let credential = test_credential();
        let mut queue = ConsentQueue::default();
        queue.push(request(2, true));
        let command = queue
            .answer("req-2", false, Scope::Once, Some(credential.as_str()))
            .expect("deny");
        match command {
            UiCommand::ConsentResponse {
                approved, password, ..
            } => {
                assert!(!approved);
                assert_eq!(password, None);
            }
            other => panic!("unexpected command {other:?}"),
        }
    }

    #[test]
    fn test_ac7_unknown_request_is_not_answered() {
        let mut queue = ConsentQueue::default();
        queue.push(request(1, false));
        assert!(queue.answer("missing", true, Scope::Once, None).is_none());
        assert_eq!(queue.len(), 1);
    }

    #[test]
    fn test_ac7_duplicate_request_is_ignored() {
        let mut queue = ConsentQueue::default();
        assert!(queue.push(request(1, false)));
        assert!(!queue.push(request(1, false)));
        assert_eq!(queue.len(), 1);
    }
}
