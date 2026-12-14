use crate::brand;
use crate::consent::ConsentDraft;
use crate::llm::LlmSettingsView;
use crate::protocol::{ConsentRequestData, Scope};
use crate::status::StatusView;
use serde::Serialize;

const RED_LOGO: &[u8] = include_bytes!("../../../assets/logo.png");
const BLUE_LOGO: &[u8] = include_bytes!("../../../assets/logo_blue.png");
const GREY: [u8; 3] = [154, 154, 160];

pub fn context() -> tauri::Context {
    tauri::generate_context!()
}

#[derive(Clone, Debug, Serialize)]
pub struct IconSet {
    pub idle: String,
    pub working: String,
    pub stopped: String,
    pub offline: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct ConsentView {
    pub request: ConsentRequestData,
    pub scope: Scope,
    pub can_approve: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct ConsentList {
    pub requests: Vec<ConsentView>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ReadyPayload {
    pub status: StatusView,
    pub icons: IconSet,
    pub consents: ConsentList,
    pub stopped: bool,
    pub connected: bool,
    pub settings: LlmSettingsView,
}

pub fn icons() -> IconSet {
    IconSet {
        idle: url(RED_LOGO, None),
        working: url(BLUE_LOGO, None),
        stopped: url(RED_LOGO, Some(GREY)),
        offline: url(RED_LOGO, Some(GREY)),
    }
}

fn url(source: &[u8], tint: Option<[u8; 3]>) -> String {
    brand::tray_icon(source, 96, tint)
        .map(|png| brand::data_url(&png))
        .unwrap_or_default()
}

pub fn consent_view(draft: &ConsentDraft) -> ConsentView {
    ConsentView {
        request: draft.request().clone(),
        scope: draft.scope(),
        can_approve: draft.can_approve(),
    }
}
