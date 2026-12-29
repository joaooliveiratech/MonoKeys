use monokeys_core::{
    adapters::{hid::HidTransport, vial::VialKeyboard},
    domain::{
        port::Keyboard,
        screen::{ScreenRequest, Side},
    },
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut keyboard = VialKeyboard::new(HidTransport::connect()?);
    for side in Side::ALL {
        match keyboard.screen(side, ScreenRequest::Info)? {
            Some(status) => println!("{}: {status:?}", side.title()),
            None => println!("{}: this firmware has no screen commands", side.title()),
        }
    }
    Ok(())
}
