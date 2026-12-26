use gilrs::{EventType, Gamepad, Gilrs, MappingSource};

use crate::bridge::gamepad::button_name;

pub fn run() -> i32 {
    let mut gilrs = match Gilrs::new() {
        Ok(gilrs) => gilrs,
        Err(e) => {
            eprintln!("Failed to read controllers: {e}");
            return 1;
        }
    };

    if gilrs.gamepads().next().is_none() {
        println!("No controller found, connect one");
    }
    for (_, pad) in gilrs.gamepads() {
        print_pad(&pad);
    }
    println!("Press any button, Ctrl+C to quit");

    loop {
        let Some(event) = gilrs.next_event_blocking(None) else {
            continue;
        };
        match event.event {
            EventType::ButtonPressed(button, code) => {
                println!("{code}  {}", button_name(button).unwrap_or("unused"));
            }
            EventType::Connected => print_pad(&gilrs.gamepad(event.id)),
            EventType::Disconnected => println!("Controller disconnected"),
            _ => {}
        }
    }
}

fn print_pad(pad: &Gamepad) {
    let guid: String = pad.uuid().iter().map(|b| format!("{b:02x}")).collect();
    let mapping = match pad.mapping_source() {
        MappingSource::SdlMappings => "mapped",
        _ => "no mapping (using defaults)",
    };
    println!("{}  {guid}  {mapping}", pad.os_name());
}
