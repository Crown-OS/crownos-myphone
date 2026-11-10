/// A Bluetooth headset one side is bonded with.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Headset {
    pub address: String,
    pub name: String,
    pub connected: bool,
}

/// Which side a headset should move to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HeadsetOwner {
    Computer,
    Phone,
}
