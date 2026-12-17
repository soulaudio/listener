//! USB connector as a board fact — NOT identity.
//!
//! The USB *descriptor* (VID/PID/strings/version, in `dap_core::identity`) is
//! identical regardless of the physical connector. The connector is a board
//! fact: the NUCLEO-H7A3ZI-Q dev board exposes **micro-B**, the production device
//! will use **USB-C**. Keeping it here (not in identity) is what makes the
//! micro-B -> USB-C swap a one-line config change, guarded by `usb_identity.rs`.

/// The physical USB connector a board exposes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UsbConnector {
    /// USB 2.0 Micro-B (the NUCLEO-H7A3ZI-Q dev board's ST-LINK/user connector).
    MicroB,
    /// USB Type-C (the production device).
    TypeC,
}

/// The NUCLEO-H7A3ZI-Q dev board's USB connector.
pub const DEVBOARD_USB_CONNECTOR: UsbConnector = UsbConnector::MicroB;
/// The production device's intended USB connector.
pub const PRODUCTION_USB_CONNECTOR: UsbConnector = UsbConnector::TypeC;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn devboard_is_microb_production_is_typec() {
        assert_eq!(DEVBOARD_USB_CONNECTOR, UsbConnector::MicroB);
        assert_eq!(PRODUCTION_USB_CONNECTOR, UsbConnector::TypeC);
    }
}
