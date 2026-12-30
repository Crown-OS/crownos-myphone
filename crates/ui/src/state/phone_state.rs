use crownos_myphone_core::model::{
    activity::LiveActivity,
    call::LiveCall,
    counts::{CallCounts, ContactCounts},
    device::Service,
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

impl PhoneState {
    /// Forgets what the phone published for `service`.
    pub fn withdraw(&mut self, service: Service) {
        match service {
            Service::Calls => self.call = None,
            Service::CallHistory => self.calls = None,
            Service::Contacts => self.contacts = None,
            Service::Focus => self.focus = None,
            Service::LiveActivities => self.activities.clear(),
            Service::AudioHandoff => self.headsets = None,
            Service::Messages
            | Service::Capture
            | Service::Cast
            | Service::WifiSharing
            | Service::FindMy => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use crownos_myphone_core::model::{focus::FocusMode, headset::Headset};

    use super::*;

    #[test]
    fn a_withdrawn_service_takes_only_what_it_published() {
        let mut state = PhoneState {
            focus: Some(Focus {
                mode: FocusMode::DoNotDisturb,
                until: None,
            }),
            headsets: Some(vec![Headset {
                address: "00:11:22:33:44:55".to_owned(),
                name: "Buds".to_owned(),
                connected: true,
            }]),
            ..PhoneState::default()
        };
        state.withdraw(Service::Focus);
        assert!(state.focus.is_none() && state.headsets.is_some());
        state.withdraw(Service::AudioHandoff);
        assert_eq!(state, PhoneState::default());
    }
}
