use monokeys_core::{
    adapters::vial::{PACKET_SIZE, Packet, Transport, VialKeyboard},
    domain::{
        caption::{HostStatus, Item, Motion, Place, Sample, padded},
        port::DeviceError,
        screen::{Bitmap, Look, Picture, Project, SCREEN_HEIGHT, SCREEN_WIDTH, Side, draw},
    },
    usecase::broadcast::{self, Broadcast, BroadcastError},
};
use std::{
    io::{Read, Write},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{Arc, LazyLock, Mutex},
};

static BRIDGE: LazyLock<PathBuf> = LazyLock::new(|| {
    let firmware = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../firmware");
    let built = Command::new(firmware.join("tests/run.sh"))
        .output()
        .unwrap();
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    firmware.join(".build/tests/bridge")
});

struct Halves {
    child: Child,
    packets: usize,
}

impl Halves {
    fn talk(&mut self, packet: &Packet, answer: &mut [u8]) {
        self.packets += 1;
        self.child
            .stdin
            .as_mut()
            .unwrap()
            .write_all(packet)
            .unwrap();
        self.child
            .stdout
            .as_mut()
            .unwrap()
            .read_exact(answer)
            .unwrap();
    }
}

impl Drop for Halves {
    fn drop(&mut self) {
        self.child.kill().ok();
        self.child.wait().ok();
    }
}

#[derive(Clone)]
struct Firmware(Arc<Mutex<Halves>>);

impl Firmware {
    fn start(lost_every: u32) -> Self {
        let child = Command::new(&*BRIDGE)
            .arg(lost_every.to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        Self(Arc::new(Mutex::new(Halves { child, packets: 0 })))
    }

    fn displays(&self, millis: u32) -> [Vec<u8>; 2] {
        let mut packet = [0; PACKET_SIZE];
        packet[1..5].copy_from_slice(&millis.to_le_bytes());
        let mut pixels = vec![0; 1024];
        self.0.lock().unwrap().talk(&packet, &mut pixels);
        let right = pixels.split_off(512);
        [pixels, right]
    }
}

impl Transport for Firmware {
    fn exchange(&mut self, request: &Packet) -> Result<Packet, DeviceError> {
        let mut answer = [0; PACKET_SIZE];
        self.0.lock().unwrap().talk(request, &mut answer);
        Ok(answer)
    }
}

struct OldFirmware;

impl Transport for OldFirmware {
    fn exchange(&mut self, request: &Packet) -> Result<Packet, DeviceError> {
        let mut answer = *request;
        answer[0] = 0xFF;
        Ok(answer)
    }
}

fn frames(count: usize, seed: usize) -> Vec<Bitmap> {
    (0..count)
        .map(|frame| {
            let luma = (0..SCREEN_WIDTH * SCREEN_HEIGHT)
                .map(|index| {
                    if (index * 7 + frame * 13 + seed) % 11 < 4 {
                        255
                    } else {
                        0
                    }
                })
                .collect();
            let picture = Picture {
                width: SCREEN_WIDTH,
                height: SCREEN_HEIGHT,
                luma,
                millis: 100,
            };
            draw(&picture, &Look::default(), SCREEN_WIDTH, SCREEN_HEIGHT)
        })
        .collect()
}

fn send(
    keyboard: &mut VialKeyboard<Firmware>,
    animations: &[Vec<Bitmap>; 2],
    rate: u8,
    project: &Project,
    progress: impl FnMut(f32),
) -> Result<(), BroadcastError> {
    let broadcast = Broadcast {
        animations,
        rate,
        settings: &Side::ALL.map(|side| project.settings(side)),
    };
    broadcast::send(keyboard, &broadcast, progress)
}

fn plays_what_was_sent(lost_every: u32, left: usize, right: usize) {
    let firmware = Firmware::start(lost_every);
    let mut keyboard = VialKeyboard::new(firmware.clone());
    let animations = [frames(left, 1), frames(right, 5)];
    let mut progress = Vec::new();
    send(
        &mut keyboard,
        &animations,
        20,
        &Project::default(),
        |done| progress.push(done),
    )
    .unwrap();
    assert_eq!(progress.len(), left + right);
    assert_eq!(progress.last(), Some(&1.));
    for tick in 0..left.max(right) {
        let shown = firmware.displays(tick as u32 * 50);
        for (shown, frames) in shown.iter().zip(&animations) {
            assert_eq!(*shown, frames[tick % frames.len()].pages());
        }
    }
}

#[test]
fn the_firmware_plays_the_longest_animation() {
    plays_what_was_sent(0, 300, 300);
}

#[test]
fn a_flaky_cable_between_the_halves_does_not_damage_the_animation() {
    for lost_every in [2, 3, 5, 7, 10, 23] {
        plays_what_was_sent(lost_every, 3, 20);
    }
}

#[test]
fn an_animation_already_on_the_keyboard_is_not_sent_again() {
    let firmware = Firmware::start(0);
    let mut keyboard = VialKeyboard::new(firmware.clone());
    let mut animations = [frames(8, 1), frames(5, 2)];
    let mut project = Project::default();
    send(&mut keyboard, &animations, 20, &project, |_| {}).unwrap();
    let packets = || firmware.0.lock().unwrap().packets;

    project.sleep_seconds = 30;
    let before = packets();
    let mut last = 0.;
    send(&mut keyboard, &animations, 20, &project, |done| last = done).unwrap();
    assert_eq!(last, 1.);
    assert!(packets() - before < 40);

    animations[1] = frames(5, 3);
    send(&mut keyboard, &animations, 20, &project, |_| {}).unwrap();
    let [left, right] = firmware.displays(0);
    assert_eq!(left, animations[0][0].pages());
    assert_eq!(right, animations[1][0].pages());
}

#[test]
fn an_empty_side_goes_back_to_text() {
    let firmware = Firmware::start(0);
    let mut keyboard = VialKeyboard::new(firmware.clone());
    let animation = frames(2, 3);
    send(
        &mut keyboard,
        &[animation.clone(), animation.clone()],
        10,
        &Project::default(),
        |_| {},
    )
    .unwrap();
    send(
        &mut keyboard,
        &[Vec::new(), animation.clone()],
        10,
        &Project::default(),
        |_| {},
    )
    .unwrap();
    let [left, right] = firmware.displays(0);
    assert!(left.iter().all(|byte| *byte == 0));
    assert_eq!(right, animation[0].pages());
}

#[test]
fn a_missing_half_is_reported_before_anything_is_erased() {
    let firmware = Firmware::start(1);
    let mut keyboard = VialKeyboard::new(firmware);
    let animation = frames(1, 3);
    let failed = send(
        &mut keyboard,
        &[animation.clone(), animation.clone()],
        10,
        &Project::default(),
        |_| {},
    );
    assert_eq!(failed, Err(BroadcastError::Unreachable("right")));
}

#[test]
fn the_original_firmware_is_recognised() {
    let mut keyboard = VialKeyboard::new(OldFirmware);
    assert_eq!(
        broadcast::check_half(&mut keyboard, Side::Left),
        Err(BroadcastError::Unsupported)
    );
}

#[test]
fn text_looks_on_the_keyboard_as_in_the_preview() {
    let firmware = Firmware::start(3);
    let mut keyboard = VialKeyboard::new(firmware.clone());
    let animations = [frames(2, 3), Vec::new()];
    let host = HostStatus {
        battery: Some(87),
        clock: "14:32".into(),
        ..HostStatus::default()
    }
    .texts();
    let mut project = Project::default();
    project.name_layer(1, "CODE");
    for (place, items) in [
        (Place::Top, vec![Item::Layer, Item::Speed]),
        (Place::Middle, Item::ALL.to_vec()),
        (Place::Bottom, vec![Item::Battery, Item::Message]),
    ] {
        for panel in &mut project.panels {
            panel.caption = Default::default();
            panel.caption.place = place;
            panel.caption.set_message("Hello, {you}~");
            items.iter().for_each(|item| panel.caption.toggle(*item));
        }
        project.panels[0].motion = Motion::Typing;
        send(&mut keyboard, &animations, 10, &project, |_| {}).unwrap();
        broadcast::send_values(&mut keyboard, &host).unwrap();
        let sample = Sample {
            layer: padded("CODE"),
            host,
            wpm: 72,
        };
        let dark = Bitmap::dark(SCREEN_WIDTH, SCREEN_HEIGHT);
        let expected = [animations[0][1].clone(), dark].map(|mut frame| {
            project.panels[0].caption.write_on(&mut frame, &sample);
            frame.pages()
        });
        assert!(firmware.displays(100) == expected);
    }
}
