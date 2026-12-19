use std::time::Duration;

const VENDOR: u16 = 0x19F5;
const PRODUCTS: [u16; 4] = [0x1028, 0x1029, 0x102A, 0x2620];
const NUPHY_INTERFACE: i32 = 3;
const GET_BASE: u8 = 0xA0;
const GET_LIGHT: u8 = 0xD5;
const SET_LIGHT: u8 = 0xD6;
const SET_KEY: u8 = 0xEE;
const VIA: [(u16, u16, i32); 1] = [(0x320F, 0x5055, 9)];
const VIA_PAGE: u16 = 0xFF60;
const VIA_USAGE: u16 = 0x61;
const VIA_GET: u8 = 0x08;
const VIA_SET: u8 = 0x07;
const VIA_SAVE: u8 = 0x09;
const VIA_LIGHT: u8 = 3;
const VIA_BRIGHTNESS: u8 = 1;
const BRIGHTNESS: usize = 1;
const COLOUR: usize = 6;
const KEY: u8 = 0x5A;
const WAIT: Duration = Duration::from_millis(400);
const NUPHY_SIZE: usize = 64;
const VIA_SIZE: usize = 32;

pub const NUPHY_COMMANDS: [u8; 4] = [GET_BASE, GET_LIGHT, SET_LIGHT, SET_KEY];
pub const VIA_COMMANDS: [u8; 3] = [VIA_GET, VIA_SET, VIA_SAVE];

fn dead() -> String {
    "Клавіатуру відключено".into()
}

fn silent() -> String {
    "Клавіатура не відповідає".into()
}

fn refused() -> String {
    "Клавіатура відмовила".into()
}

fn unclear() -> String {
    "Клавіатура відповіла незрозуміло".into()
}

pub fn packet(command: u8, length: u8, offset: u16, mode: u8, data: &[u8]) -> [u8; 64] {
    let mut raw = [0u8; 64];
    let mut body = vec![length, (offset & 0xFF) as u8, (offset >> 8) as u8, mode];
    body.extend_from_slice(data);
    raw[0] = 0x55;
    raw[1] = command;
    for (i, b) in body.iter().enumerate() {
        raw[4 + i] = b ^ KEY;
    }
    raw[3] = raw[4..].iter().fold(0u8, |a, b| a.wrapping_add(*b));
    raw
}

pub fn key_packet() -> [u8; 64] {
    let mut raw = [0u8; 64];
    raw[0] = 0x55;
    raw[1] = SET_KEY;
    raw[28] = KEY;
    raw[3] = raw[4..].iter().fold(0u8, |a, b| a.wrapping_add(*b));
    raw
}

pub fn via_level(now: i32, top: i32, percent: i32) -> i32 {
    let mut step = (f64::from(percent) * f64::from(top) / 100.0).round_ties_even() as i32;
    if step == 0 {
        step = if percent > 0 { 1 } else { -1 };
    }
    (now + step).clamp(0, top)
}

pub fn changes(light: &[u8], percent: i32) -> Vec<(u16, Vec<u8>)> {
    let now = i32::from(light[BRIGHTNESS]);
    let colour = &light[COLOUR..COLOUR + 3];
    let wanted = (now + percent).clamp(0, 100);
    if wanted == now {
        return Vec::new();
    }
    let mut writes = vec![(BRIGHTNESS as u16, vec![wanted as u8])];
    let top = colour.iter().copied().max().unwrap_or(0);
    if 0 < now && now < 100 && top > 0 && (f64::from(top) - f64::from(now) * 2.55).abs() < 2.0 {
        let full = colour
            .iter()
            .map(|c| (f64::from(*c) * 255.0 / f64::from(top)).round_ties_even() as u8)
            .collect();
        writes.push((COLOUR as u16, full));
    }
    writes
}

pub trait Port {
    fn write(&mut self, data: &[u8]) -> Result<(), String>;
    fn read(&mut self, size: usize) -> Result<Option<Vec<u8>>, String>;
}

struct Hid(hidapi::HidDevice);

impl Port for Hid {
    fn write(&mut self, data: &[u8]) -> Result<(), String> {
        let mut report = vec![0u8];
        report.extend_from_slice(data);
        self.0.write(&report).map(|_| ()).map_err(|_| dead())
    }

    fn read(&mut self, size: usize) -> Result<Option<Vec<u8>>, String> {
        let mut buffer = vec![0u8; size];
        match self.0.read_timeout(&mut buffer, WAIT.as_millis() as i32) {
            Ok(0) => Ok(None),
            Ok(n) => {
                buffer.truncate(n);
                Ok(Some(buffer))
            }
            Err(_) => Err(dead()),
        }
    }
}

pub struct Nuphy<P: Port> {
    port: P,
    mode: u8,
}

impl<P: Port> Nuphy<P> {
    pub fn open(port: P) -> Result<Self, String> {
        let mut keyboard = Nuphy { port, mode: 0 };
        keyboard.ask(&key_packet(), false)?;
        keyboard.mode = keyboard.ask(&packet(GET_BASE, 8, 0, 0, &[]), true)?[0];
        if keyboard.mode > 1 {
            return Err(unclear());
        }
        Ok(keyboard)
    }

    fn ask(&mut self, request: &[u8; 64], same_header: bool) -> Result<Vec<u8>, String> {
        self.port.write(request)?;
        for _ in 0..20 {
            let Some(mut answer) = self.port.read(NUPHY_SIZE)? else {
                return Err(silent());
            };
            answer.resize(NUPHY_SIZE, 0);
            if answer[0] == 0xAA
                && answer[1] == request[1]
                && (!same_header || answer[4..8] == request[4..8])
            {
                if answer[2] == 0xFF {
                    return Err(refused());
                }
                return Ok(answer[8..].iter().map(|b| b ^ KEY).collect());
            }
        }
        Err(silent())
    }

    pub fn read(&mut self) -> Result<Vec<u8>, String> {
        let request = packet(GET_LIGHT, 17, 0, self.mode, &[]);
        let light = self.ask(&request, true)?;
        if light[BRIGHTNESS] > 100 {
            return Err(unclear());
        }
        Ok(light[..17].to_vec())
    }

    pub fn write(&mut self, offset: u16, data: &[u8]) -> Result<(), String> {
        let request = packet(SET_LIGHT, data.len() as u8, offset, self.mode, data);
        self.ask(&request, true).map(|_| ())
    }

    pub fn turn(&mut self, percent: i32) -> Result<(), String> {
        let light = self.read()?;
        for (offset, data) in changes(&light, percent) {
            self.write(offset, &data)?;
        }
        Ok(())
    }
}

pub struct Via<P: Port> {
    port: P,
}

impl<P: Port> Via<P> {
    pub fn new(port: P) -> Self {
        Via { port }
    }

    fn ask(&mut self, command: &[u8]) -> Result<Vec<u8>, String> {
        let mut report = [0u8; VIA_SIZE];
        report[..command.len()].copy_from_slice(command);
        self.port.write(&report)?;
        let echo = &command[..command.len().min(3)];
        for _ in 0..20 {
            let Some(mut answer) = self.port.read(VIA_SIZE)? else {
                return Err(silent());
            };
            answer.resize(VIA_SIZE, 0);
            if answer[0] == 0xFF {
                return Err(refused());
            }
            if &answer[..echo.len()] == echo {
                return Ok(answer);
            }
        }
        Err(silent())
    }

    pub fn brightness(&mut self) -> Result<i32, String> {
        Ok(i32::from(
            self.ask(&[VIA_GET, VIA_LIGHT, VIA_BRIGHTNESS])?[3],
        ))
    }

    pub fn set_brightness(&mut self, level: u8) -> Result<(), String> {
        self.ask(&[VIA_SET, VIA_LIGHT, VIA_BRIGHTNESS, level])?;
        self.ask(&[VIA_SAVE, VIA_LIGHT])?;
        Ok(())
    }

    pub fn turn(&mut self, top: i32, percent: i32) -> Result<(), String> {
        let now = self.brightness()?;
        let wanted = via_level(now, top, percent);
        if wanted != now {
            self.set_brightness(wanted as u8)?;
        }
        Ok(())
    }
}

pub fn turn(percent: i32) -> Result<(), String> {
    let api = hidapi::HidApi::new().map_err(|_| crate::text("no_light", &[]))?;
    let devices: Vec<_> = api.device_list().collect();

    let mut nuphy: Vec<_> = devices
        .iter()
        .filter(|d| {
            d.vendor_id() == VENDOR
                && PRODUCTS.contains(&d.product_id())
                && d.interface_number() == NUPHY_INTERFACE
        })
        .collect();
    nuphy.sort_by_key(|d| PRODUCTS.iter().position(|p| *p == d.product_id()));
    for info in nuphy {
        if let Ok(device) = info.open_device(&api)
            && let Ok(mut keyboard) = Nuphy::open(Hid(device))
            && keyboard.turn(percent).is_ok()
        {
            return Ok(());
        }
    }

    for (vendor, product, top) in VIA {
        for info in devices.iter().filter(|d| {
            d.vendor_id() == vendor
                && d.product_id() == product
                && d.usage_page() == VIA_PAGE
                && d.usage() == VIA_USAGE
        }) {
            if let Ok(device) = info.open_device(&api)
                && Via::new(Hid(device)).turn(top, percent).is_ok()
            {
                return Ok(());
            }
        }
    }
    Err(crate::text("no_light", &[]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn packets_match_python() {
        assert_eq!(
            hex(&packet(0xA0, 8, 0, 0, &[])),
            "55a00060525a5a5a0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000"
        );
        assert_eq!(
            hex(&packet(0xD5, 17, 0, 1, &[])),
            "55d5005a4b5a5a5b0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000"
        );
        assert_eq!(
            hex(&packet(0xD6, 1, 1, 1, &[55])),
            "55d600d85b5b5a5b6d00000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000"
        );
        assert_eq!(
            hex(&packet(0xD6, 3, 6, 0, &[255, 128, 0])),
            "55d60042595c5a5aa5da5a0000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000"
        );
        assert_eq!(
            hex(&key_packet()),
            "55ee005a0000000000000000000000000000000000000000000000005a0000000000000000000000000000000000000000000000000000000000000000000000"
        );
    }

    #[test]
    fn via_levels_match_python() {
        let got: Vec<i32> = [
            (5, 10),
            (5, -10),
            (9, 10),
            (0, -10),
            (3, 1),
            (3, -1),
            (4, 50),
        ]
        .iter()
        .map(|(n, p)| via_level(*n, 9, *p))
        .collect();
        assert_eq!(got, [6, 4, 9, 0, 4, 2, 8]);
    }

    #[test]
    fn changes_match_python() {
        let mut light = [0u8; 17];
        light[1] = 50;
        light[6..9].copy_from_slice(&[128, 64, 0]);
        assert_eq!(changes(&light, 10), [(1, vec![60]), (6, vec![255, 128, 0])]);
        light[1] = 100;
        assert!(changes(&light, 10).is_empty());
        light[1] = 50;
        light[6..9].copy_from_slice(&[127, 127, 127]);
        assert_eq!(changes(&light, -10), [(1, vec![40]), (6, vec![255; 3])]);
        light[1] = 5;
        assert_eq!(changes(&light, -10), [(1, vec![0])]);
    }

    struct Fake {
        sent: Vec<Vec<u8>>,
        nuphy: bool,
        brightness: u8,
        light: [u8; 17],
    }

    impl Port for Fake {
        fn write(&mut self, data: &[u8]) -> Result<(), String> {
            self.sent.push(data.to_vec());
            Ok(())
        }

        fn read(&mut self, size: usize) -> Result<Option<Vec<u8>>, String> {
            let last = self.sent.last().cloned().unwrap_or_default();
            let mut answer = vec![0u8; size];
            if self.nuphy {
                answer[0] = 0xAA;
                answer[1] = last[1];
                answer[4..8].copy_from_slice(&last[4..8]);
                match last[1] {
                    GET_LIGHT => {
                        for (i, b) in self.light.iter().enumerate() {
                            answer[8 + i] = b ^ KEY;
                        }
                    }
                    GET_BASE => answer[8] = 1 ^ KEY,
                    SET_LIGHT => {
                        let offset = usize::from(last[5] ^ KEY);
                        let length = usize::from(last[4] ^ KEY);
                        for i in 0..length {
                            self.light[offset + i] = last[8 + i] ^ KEY;
                        }
                    }
                    _ => {}
                }
            } else {
                answer[..last.len().min(3)].copy_from_slice(&last[..last.len().min(3)]);
                match last[0] {
                    VIA_GET => answer[3] = self.brightness,
                    VIA_SET => self.brightness = last[3],
                    _ => {}
                }
            }
            Ok(Some(answer))
        }
    }

    fn fake(nuphy: bool) -> Fake {
        let mut light = [0u8; 17];
        light[1] = 50;
        light[6..9].copy_from_slice(&[128, 64, 0]);
        Fake {
            sent: Vec::new(),
            nuphy,
            brightness: 5,
            light,
        }
    }

    #[test]
    fn nuphy_flow_sends_only_allowed_commands() {
        let mut keyboard = Nuphy::open(fake(true)).unwrap();
        keyboard.turn(10).unwrap();
        assert_eq!(keyboard.port.light[1], 60);
        assert_eq!(keyboard.port.light[6..9], [255, 128, 0]);
        assert!(!keyboard.port.sent.is_empty());
        for sent in &keyboard.port.sent {
            assert_eq!(sent.len(), 64);
            assert!(NUPHY_COMMANDS.contains(&sent[1]), "{:02x}", sent[1]);
        }
    }

    #[test]
    fn via_flow_sends_only_allowed_commands() {
        let mut keyboard = Via::new(fake(false));
        keyboard.turn(9, 10).unwrap();
        assert_eq!(keyboard.port.brightness, 6);
        let sent = &keyboard.port.sent;
        assert_eq!(sent.len(), 3);
        for report in sent {
            assert_eq!(report.len(), 32);
            assert!(VIA_COMMANDS.contains(&report[0]));
        }
        assert_eq!(sent[1][..4], [VIA_SET, 3, 1, 6]);
        assert_eq!(sent[2][..2], [VIA_SAVE, 3]);
    }

    #[test]
    fn via_does_nothing_at_the_limit() {
        let mut device = fake(false);
        device.brightness = 9;
        let mut keyboard = Via::new(device);
        keyboard.turn(9, 10).unwrap();
        assert_eq!(keyboard.port.sent.len(), 1);
    }
}
