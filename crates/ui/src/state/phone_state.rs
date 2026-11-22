use crownos_myphone_core::model::{
    activity::LiveActivity,
    call::LiveCall,
    counts::{CallCounts, ContactCounts},
    focus::Focus,
    headset::Headset,
};

/// What one phone publishes, kept for every phone so switching is instant.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PhoneState {
    pub call: Option<LiveCall>,
    pub calls: Option<CallCounts>,
    pub contacts: Option<ContactCounts>,
    pub focus: Option<Focus>,
    pub activities: Vec<LiveActivity>,
    pub headsets: Option<Vec<Headset>>,
}
