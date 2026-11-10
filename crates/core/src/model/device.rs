/// A paired device, by its identity key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DeviceKey(pub [u8; 32]);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeviceClass {
    Phone,
    Tablet,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BatteryLevel {
    pub percent: u8,
    pub charging: bool,
}

/// The parts of a pairing this app shows or drives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Service {
    Calls,
    CallHistory,
    Contacts,
    Messages,
    Capture,
    Cast,
    AudioHandoff,
    Focus,
    LiveActivities,
    WifiSharing,
    FindMy,
}

impl Service {
    pub const ALL: [Self; 11] = [
        Self::Calls,
        Self::CallHistory,
        Self::Contacts,
        Self::Messages,
        Self::Capture,
        Self::Cast,
        Self::AudioHandoff,
        Self::Focus,
        Self::LiveActivities,
        Self::WifiSharing,
        Self::FindMy,
    ];

    /// The name CrownLink and Settings show for it.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Calls => "Calls",
            Self::CallHistory => "Call history",
            Self::Contacts => "Contacts",
            Self::Messages => "Messages",
            Self::Capture => "Insert from phone",
            Self::Cast => "Cast apps",
            Self::AudioHandoff => "Audio",
            Self::Focus => "Focus",
            Self::LiveActivities => "Live Activities",
            Self::WifiSharing => "Wi-Fi passwords",
            Self::FindMy => "Find My",
        }
    }

    const fn bit(self) -> u16 {
        1 << self as u8
    }
}

/// A set of [`Service`]s.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Services(u16);

impl Services {
    pub const NONE: Self = Self(0);

    #[must_use]
    pub const fn contains(self, service: Service) -> bool {
        self.0 & service.bit() != 0
    }

    #[must_use]
    pub const fn with(self, service: Service) -> Self {
        Self(self.0 | service.bit())
    }

    #[must_use]
    pub const fn without(self, service: Service) -> Self {
        Self(self.0 & !service.bit())
    }

    #[must_use]
    pub const fn set(self, service: Service, on: bool) -> Self {
        if on {
            self.with(service)
        } else {
            self.without(service)
        }
    }
}

impl FromIterator<Service> for Services {
    fn from_iter<I: IntoIterator<Item = Service>>(services: I) -> Self {
        services.into_iter().fold(Self::NONE, Self::with)
    }
}

/// A paired phone or tablet as the window shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Phone {
    pub key: DeviceKey,
    pub name: String,
    pub class: DeviceClass,
    pub connected: bool,
    pub battery: Option<BatteryLevel>,
    /// What this computer lets the device share.
    pub allowed: Services,
    /// What is streaming with the device right now.
    pub running: Services,
}

impl Phone {
    #[must_use]
    pub const fn allows(&self, service: Service) -> bool {
        self.allowed.contains(service)
    }

    #[must_use]
    pub const fn is_running(&self, service: Service) -> bool {
        self.running.contains(service)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn services_hold_exactly_what_was_added() {
        let set: Services = [Service::Cast, Service::FindMy].into_iter().collect();
        assert!(set.contains(Service::Cast) && set.contains(Service::FindMy));
        assert!(!set.contains(Service::Calls));
        let set = set.set(Service::Cast, false).set(Service::Calls, true);
        assert!(!set.contains(Service::Cast) && set.contains(Service::Calls));
    }
}
