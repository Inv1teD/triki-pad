use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use btleplug::api::{
    Central, CentralEvent, CharPropFlags, Characteristic, Manager as _, Peripheral as _,
    ScanFilter, WriteType,
};
use btleplug::platform::{Adapter, Manager, Peripheral, PeripheralId};
use crossbeam_channel::Sender;
use futures::{Stream, StreamExt};
use tokio::time::{Instant, sleep, timeout};
use triki_core::app::{Inbox, LinkControl, PHONE};
use triki_core::gestures::{Frame, FrameParser};
use triki_core::trackpad::Touch;
use triki_core::trust::{Broken, Computer, Handshake, Phone, Session, Step, Verdict};
use uuid::Uuid;

const RX: Uuid = Uuid::from_u128(0x6e400002_b5a3_f393_e0a9_e50e24dcca9e);
const TX: Uuid = Uuid::from_u128(0x6e400003_b5a3_f393_e0a9_e50e24dcca9e);
const BATTERY: Uuid = Uuid::from_u128(0x00002a19_0000_1000_8000_00805f9b34fb);
const PHONE_SERVICE: Uuid = Uuid::from_u128(0x7b1d0001_5452_494b_4950_484f4e450001);
const PHONE_BATTERY: Uuid = Uuid::from_u128(0x7b1d0002_5452_494b_4950_484f4e450001);
const START: [u8; 8] = [0x20, 0x10, 0x00, 0xD0, 0x07, 0x34, 0x00, 0x03];
const STOP: [u8; 7] = [0x20, 0, 0, 0, 0, 0, 0];
const TRACKPAD: u8 = 0x21;
const ALLOWED: u8 = 0x26;
const DECISION: u8 = 0x27;
const PHONE_START: [u8; 2] = [0x20, 0x10];
const PHONE_STOP: [u8; 2] = [0x20, 0];
const HANDSHAKE: Duration = Duration::from_secs(4);
const SILENCE: Duration = Duration::from_secs(5);
const SCAN: Duration = Duration::from_secs(5);
const BACK_OFF: Duration = Duration::from_secs(3);
const BATTERY_EVERY: Duration = Duration::from_secs(60);
const BATTERY_READ: Duration = Duration::from_secs(1);
const CONNECT: Duration = Duration::from_secs(15);
const ADAPTER: Duration = Duration::from_secs(10);
const TICK: Duration = Duration::from_millis(250);

#[derive(Default)]
pub struct Shared {
    paused: AtomicBool,
    stop: AtomicBool,
    trackpad: AtomicBool,
    verdict: Mutex<(String, Verdict)>,
    name: Mutex<String>,
}

impl Shared {
    fn idle(&self) -> bool {
        self.stop.load(Ordering::Relaxed) || self.paused.load(Ordering::Relaxed)
    }

    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    fn verdict(&self, key: &str) -> Verdict {
        self.verdict
            .lock()
            .ok()
            .filter(|v| v.0 == key)
            .map(|v| v.1)
            .unwrap_or_default()
    }

    fn judge(&self, key: &str, verdict: Verdict) {
        if let Ok(mut guard) = self.verdict.lock() {
            *guard = (key.to_string(), verdict);
        }
    }

    fn set_name(&self, name: &str) {
        if let Ok(mut guard) = self.name.lock() {
            *guard = name.to_string();
        }
    }
}

#[derive(Clone, Default)]
pub struct LinkHandle(Arc<Shared>);

impl LinkControl for LinkHandle {
    fn paused(&self) -> bool {
        self.0.paused.load(Ordering::Relaxed)
    }

    fn set_paused(&self, paused: bool) {
        self.0.paused.store(paused, Ordering::Relaxed);
    }

    fn name(&self) -> String {
        self.0.name.lock().map(|n| n.clone()).unwrap_or_default()
    }

    fn set_trackpad(&self, on: bool) {
        self.0.trackpad.store(on, Ordering::Relaxed);
    }

    fn judge(&self, key: &str, verdict: Verdict) {
        self.0.judge(key, verdict);
    }

    fn close(&self) {
        self.0.stop.store(true, Ordering::Relaxed);
    }
}

pub trait Out {
    fn frame(&self, frame: Frame);
    fn touch(&self, touch: Touch);
    fn phone(&self, phone: Phone);
    fn missed(&self);
    fn status(&self, state: &str, details: &str);
}

pub struct InboxOut(pub Sender<Inbox>);

impl Out for InboxOut {
    fn frame(&self, frame: Frame) {
        let _ = self.0.send(Inbox::Frame(frame));
    }

    fn touch(&self, touch: Touch) {
        let _ = self.0.send(Inbox::Touch(touch));
    }

    fn phone(&self, phone: Phone) {
        let _ = self.0.send(Inbox::Phone(phone));
    }

    fn missed(&self) {
        let _ = self.0.send(Inbox::Missed);
    }

    fn status(&self, state: &str, details: &str) {
        let _ = self
            .0
            .send(Inbox::Status(state.to_string(), details.to_string()));
    }
}

pub enum Event {
    Data(Vec<u8>),
    Gone,
}

pub trait Gatt {
    async fn write(&mut self, data: &[u8]) -> Result<(), String>;
    async fn battery(&mut self) -> Option<u8>;
    fn is_phone(&self) -> bool {
        false
    }
}

pub trait Connector {
    type Gatt: Gatt;
    type Events: Stream<Item = Event> + Unpin;
    async fn find(&mut self, shared: &Shared) -> Result<Option<String>, String>;
    async fn open(&mut self, name: &str) -> Result<(Self::Gatt, Self::Events), String>;
    async fn close(&mut self, gatt: Self::Gatt);
    fn avoid(&mut self, _gatt: &Self::Gatt) {}
    fn forgive(&mut self) {}
}

#[derive(Debug, PartialEq)]
pub enum SessionError {
    Silent,
    OldPhone,
    Broken,
    Refused,
    Gatt(String),
}

impl From<Broken> for SessionError {
    fn from(_: Broken) -> Self {
        SessionError::Broken
    }
}

async fn percent<G: Gatt>(gatt: &mut G) -> String {
    let battery = timeout(BATTERY_READ, gatt.battery()).await.ok().flatten();
    battery.map(|b| format!("{b}%")).unwrap_or_default()
}

pub async fn session<G: Gatt, S: Stream<Item = Event> + Unpin>(
    gatt: &mut G,
    events: &mut S,
    shared: &Shared,
    out: &dyn Out,
) -> Result<(), SessionError> {
    let mut parser = FrameParser::new();
    let mut last = Instant::now();
    gatt.write(&START).await.map_err(SessionError::Gatt)?;
    let mut next_battery = last;
    while !shared.idle() {
        let now = Instant::now();
        if now - last > SILENCE {
            return Err(SessionError::Silent);
        }
        if now >= next_battery {
            next_battery = now + BATTERY_EVERY;
            out.status("connected", &percent(gatt).await);
        }
        tokio::select! {
            event = events.next() => match event {
                Some(Event::Data(data)) => {
                    last = Instant::now();
                    for frame in parser.feed(&data) {
                        out.frame(frame);
                    }
                }
                Some(Event::Gone) | None => return Ok(()),
            },
            _ = sleep(TICK) => {}
        }
    }
    let _ = gatt.write(&STOP).await;
    Ok(())
}

async fn handshake<G: Gatt, S: Stream<Item = Event> + Unpin>(
    gatt: &mut G,
    events: &mut S,
    computer: &Computer,
) -> Result<Option<(Phone, Session)>, SessionError> {
    let (mut handshake, hello) = Handshake::start(computer)?;
    gatt.write(&hello).await.map_err(SessionError::Gatt)?;
    let mut answered = false;
    loop {
        let data = match timeout(HANDSHAKE, events.next()).await {
            Ok(Some(Event::Data(data))) => data,
            Ok(_) => return Ok(None),
            Err(_) if answered => return Err(SessionError::Broken),
            Err(_) => return Err(SessionError::OldPhone),
        };
        answered = true;
        match handshake.receive(&data)? {
            Step::Send(reply) => gatt.write(&reply).await.map_err(SessionError::Gatt)?,
            Step::Done(confirm, phone, session) => {
                gatt.write(&confirm).await.map_err(SessionError::Gatt)?;
                return Ok(Some((phone, session)));
            }
        }
    }
}

async fn send<G: Gatt>(
    gatt: &mut G,
    session: &mut Session,
    payload: &[u8],
) -> Result<(), SessionError> {
    let sealed = session.seal(payload)?;
    gatt.write(&sealed).await.map_err(SessionError::Gatt)
}

pub async fn phone_session<G: Gatt, S: Stream<Item = Event> + Unpin>(
    gatt: &mut G,
    events: &mut S,
    shared: &Shared,
    out: &dyn Out,
    computer: &Computer,
) -> Result<(), SessionError> {
    let Some((phone, mut session)) = handshake(gatt, events, computer).await? else {
        return Ok(());
    };
    let key = phone.key.clone();
    shared.judge(&key, Verdict::Unknown);
    out.phone(phone);
    let mut parser = FrameParser::for_phone();
    let mut told = None;
    let mut agreed = false;
    let mut started = false;
    let mut trackpad = None;
    let mut last = Instant::now();
    let mut next_battery = last;
    while !shared.idle() {
        let now = Instant::now();
        let allowed = match shared.verdict(&key) {
            Verdict::Refused => return Err(SessionError::Refused),
            verdict => verdict == Verdict::Allowed,
        };
        if told != Some(allowed) && (allowed || now - last >= TICK) {
            told = Some(allowed);
            send(gatt, &mut session, &[ALLOWED, allowed as u8]).await?;
        }
        if allowed && agreed && !started {
            started = true;
            last = now;
            next_battery = now;
            send(gatt, &mut session, &PHONE_START).await?;
        }
        if started {
            if now - last > SILENCE {
                return Err(SessionError::Silent);
            }
            let wanted = shared.trackpad.load(Ordering::Relaxed);
            if trackpad != Some(wanted) {
                trackpad = Some(wanted);
                send(gatt, &mut session, &[TRACKPAD, wanted as u8]).await?;
            }
            if now >= next_battery {
                next_battery = now + BATTERY_EVERY;
                out.status("connected", &percent(gatt).await);
            }
        }
        tokio::select! {
            event = events.next() => match event {
                Some(Event::Data(data)) => {
                    let payload = session.open(&data)?;
                    if session.take_missed() {
                        out.missed();
                    }
                    if let [DECISION, yes] = payload[..] {
                        if yes == 0 {
                            return Err(SessionError::Refused);
                        }
                        agreed = true;
                    } else if started {
                        last = Instant::now();
                        for frame in parser.feed(&payload) {
                            out.frame(frame);
                        }
                        for touch in parser.take_touches() {
                            out.touch(touch);
                        }
                    }
                }
                Some(Event::Gone) | None => return Ok(()),
            },
            _ = sleep(TICK) => {}
        }
    }
    if started {
        let _ = send(gatt, &mut session, &PHONE_STOP).await;
    }
    Ok(())
}

async fn nap(shared: &Shared, total: Duration) {
    let end = Instant::now() + total;
    while !shared.stopped() && Instant::now() < end {
        sleep(TICK.min(end - Instant::now())).await;
    }
}

pub async fn run<C: Connector>(
    connector: &mut C,
    shared: &Shared,
    out: &dyn Out,
    computer: &Computer,
    say: &dyn Fn(&str) -> String,
) {
    while !shared.stopped() {
        if shared.paused.load(Ordering::Relaxed) {
            out.status("paused", "");
            connector.forgive();
            while shared.paused.load(Ordering::Relaxed) && !shared.stopped() {
                sleep(TICK).await;
            }
            continue;
        }
        out.status("searching", "");
        let failure = match connector.find(shared).await {
            Ok(Some(name)) if !shared.idle() => {
                out.status("connecting", "");
                shared.set_name(&name);
                match connector.open(&name).await {
                    Ok((mut gatt, mut events)) => {
                        let phone = gatt.is_phone();
                        if phone {
                            shared.set_name(PHONE);
                        }
                        let result = if phone {
                            phone_session(&mut gatt, &mut events, shared, out, computer).await
                        } else {
                            session(&mut gatt, &mut events, shared, out).await
                        };
                        if result == Err(SessionError::Refused) {
                            connector.avoid(&gatt);
                        }
                        connector.close(gatt).await;
                        match result {
                            Ok(()) => None,
                            Err(SessionError::Silent) if phone => Some(say("silent_phone")),
                            Err(SessionError::Silent) => Some(say("silent")),
                            Err(SessionError::OldPhone) => Some(say("old_phone")),
                            Err(SessionError::Broken) => Some(say("phone_broken")),
                            Err(SessionError::Refused) => Some(say("phone_refused")),
                            Err(SessionError::Gatt(text)) => Some(text),
                        }
                    }
                    Err(text) => Some(text),
                }
            }
            Ok(_) => None,
            Err(text) => Some(text),
        };
        if let Some(text) = failure {
            out.status("error", &text);
            nap(shared, BACK_OFF).await;
        }
    }
}

pub struct Link {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl Link {
    pub fn start(handle: &LinkHandle, out: Sender<Inbox>, key: PathBuf) -> Link {
        let shared = handle.0.clone();
        let for_thread = shared.clone();
        let thread = std::thread::Builder::new()
            .name("link".into())
            .spawn(move || {
                let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
                    .enable_time()
                    .build()
                else {
                    let _ = out.send(Inbox::Status("error".into(), "tokio".into()));
                    return;
                };
                let Ok(computer) = Computer::load(&key) else {
                    let _ = out.send(Inbox::Status("error".into(), "computer.key".into()));
                    return;
                };
                let out = InboxOut(out);
                runtime.block_on(async {
                    let mut ble = Ble::default();
                    run(&mut ble, &for_thread, &out, &computer, &|key| {
                        triki_core::lang::tr(key, &[])
                    })
                    .await;
                });
            });
        Link {
            shared,
            thread: thread.ok(),
        }
    }

    pub fn close(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            for _ in 0..50 {
                if thread.is_finished() {
                    let _ = thread.join();
                    return;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    }
}

type Setup = Pin<Box<dyn Future<Output = Result<Adapter, String>>>>;

#[derive(Default)]
struct Ble {
    adapter: Option<Adapter>,
    setup: Option<Setup>,
    found: Option<(Peripheral, bool)>,
    avoided: Vec<PeripheralId>,
}

fn text(e: btleplug::Error) -> String {
    e.to_string()
}

fn starts_with_triki(name: &str) -> bool {
    name.to_lowercase().starts_with("triki")
}

async fn fresh_phone(
    adverts: &mut (impl Stream<Item = CentralEvent> + Unpin),
    avoided: &[PeripheralId],
) -> PeripheralId {
    while let Some(event) = adverts.next().await {
        if let CentralEvent::ServicesAdvertisement { id, services } = event
            && services.contains(&PHONE_SERVICE)
            && !avoided.contains(&id)
        {
            return id;
        }
    }
    std::future::pending().await
}

impl Ble {
    async fn adapter(&mut self) -> Result<Adapter, String> {
        if let Some(adapter) = &self.adapter {
            return Ok(adapter.clone());
        }
        let setup = self.setup.get_or_insert_with(|| {
            Box::pin(async {
                let manager = Manager::new().await.map_err(text)?;
                manager
                    .adapters()
                    .await
                    .map_err(text)?
                    .into_iter()
                    .next()
                    .ok_or_else(|| "No Bluetooth adapter".to_string())
            })
        });
        let result = timeout(ADAPTER, setup).await;
        let adapter = match result {
            Ok(done) => {
                self.setup = None;
                done?
            }
            Err(_) => return Err("Bluetooth is not answering. Allow Triki Pad in System Settings > Privacy & Security > Bluetooth".into()),
        };
        self.adapter = Some(adapter.clone());
        Ok(adapter)
    }
}

pub struct BleGatt {
    peripheral: Peripheral,
    rx: Characteristic,
    battery: Option<Characteristic>,
    phone: bool,
}

impl Gatt for BleGatt {
    fn is_phone(&self) -> bool {
        self.phone
    }

    async fn write(&mut self, data: &[u8]) -> Result<(), String> {
        self.peripheral
            .write(&self.rx, data, WriteType::WithoutResponse)
            .await
            .map_err(text)
    }

    async fn battery(&mut self) -> Option<u8> {
        let characteristic = self.battery.as_ref()?;
        self.peripheral
            .read(characteristic)
            .await
            .ok()?
            .first()
            .copied()
    }
}

type BoxedEvents = Pin<Box<dyn Stream<Item = Event>>>;

impl Connector for Ble {
    type Gatt = BleGatt;
    type Events = BoxedEvents;

    async fn find(&mut self, shared: &Shared) -> Result<Option<String>, String> {
        let adapter = self.adapter().await?;
        let mut adverts = adapter.events().await.map_err(text)?;
        adapter
            .start_scan(ScanFilter::default())
            .await
            .map_err(text)?;
        let end = Instant::now() + SCAN;
        let mut result = None;
        'scan: while Instant::now() < end && !shared.idle() {
            for peripheral in adapter.peripherals().await.map_err(text)? {
                let Ok(Some(properties)) = peripheral.properties().await else {
                    continue;
                };
                if properties.services.contains(&PHONE_SERVICE)
                    || self.avoided.contains(&peripheral.id())
                {
                    continue;
                }
                if let Some(name) = properties.local_name.filter(|n| starts_with_triki(n)) {
                    self.found = Some((peripheral, false));
                    result = Some(name);
                    break 'scan;
                }
            }
            // Список адаптера пам'ятає й закритий застосунок, тому телефон беремо лише зі свіжої реклами.
            let phone = timeout(
                Duration::from_millis(200),
                fresh_phone(&mut adverts, &self.avoided),
            )
            .await;
            if let Ok(id) = phone {
                self.found = Some((adapter.peripheral(&id).await.map_err(text)?, true));
                result = Some(PHONE.to_string());
                break;
            }
        }
        let _ = adapter.stop_scan().await;
        Ok(result)
    }

    async fn open(&mut self, _name: &str) -> Result<(BleGatt, BoxedEvents), String> {
        let adapter = self.adapter().await?;
        let (peripheral, advertised) =
            self.found.take().ok_or_else(|| "device lost".to_string())?;
        let id = peripheral.id();
        let disconnected = adapter.events().await.map_err(text)?;
        timeout(CONNECT, peripheral.connect())
            .await
            .map_err(|_| "Connection timed out".to_string())?
            .map_err(text)?;
        timeout(CONNECT, peripheral.discover_services())
            .await
            .map_err(|_| "Connection timed out".to_string())?
            .map_err(text)?;
        let characteristics = peripheral.characteristics();
        let find = |uuid: Uuid| characteristics.iter().find(|c| c.uuid == uuid).cloned();
        let tx = find(TX).ok_or_else(|| "No data characteristic".to_string())?;
        let rx = find(RX).ok_or_else(|| "No command characteristic".to_string())?;
        let phone_battery = find(PHONE_BATTERY);
        let phone = advertised
            || phone_battery.is_some()
            || peripheral
                .services()
                .iter()
                .any(|s| s.uuid == PHONE_SERVICE);
        let battery = phone_battery
            .or_else(|| find(BATTERY))
            .filter(|c| c.properties.contains(CharPropFlags::READ));
        timeout(CONNECT, peripheral.subscribe(&tx))
            .await
            .map_err(|_| "Connection timed out".to_string())?
            .map_err(text)?;
        let notifications = peripheral.notifications().await.map_err(text)?;
        let data = notifications
            .filter_map(|n| async move { (n.uuid == TX).then_some(Event::Data(n.value)) });
        let gone = disconnected.filter_map(move |event| {
            let id = id.clone();
            async move {
                matches!(event, CentralEvent::DeviceDisconnected(i) if i == id)
                    .then_some(Event::Gone)
            }
        });
        let events: BoxedEvents = Box::pin(futures::stream::select(data, gone));
        Ok((
            BleGatt {
                peripheral,
                rx,
                battery,
                phone,
            },
            events,
        ))
    }

    async fn close(&mut self, gatt: BleGatt) {
        let _ = gatt.peripheral.disconnect().await;
    }

    fn avoid(&mut self, gatt: &BleGatt) {
        self.avoided.push(gatt.peripheral.id());
    }

    fn forgive(&mut self) {
        self.avoided.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::stream;
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use triki_core::trust::testing::FakePhone;

    #[derive(Default)]
    struct Recorded {
        frames: RefCell<usize>,
        missed: RefCell<usize>,
        touches: RefCell<Vec<Touch>>,
        statuses: RefCell<Vec<(String, String)>>,
    }

    impl Out for Recorded {
        fn frame(&self, _: Frame) {
            *self.frames.borrow_mut() += 1;
        }

        fn touch(&self, touch: Touch) {
            self.touches.borrow_mut().push(touch);
        }

        fn phone(&self, _: Phone) {}

        fn missed(&self) {
            *self.missed.borrow_mut() += 1;
        }

        fn status(&self, state: &str, details: &str) {
            self.statuses
                .borrow_mut()
                .push((state.into(), details.into()));
        }
    }

    #[derive(Default)]
    struct FakeGatt {
        writes: Vec<Vec<u8>>,
        battery: Option<u8>,
        phone: bool,
    }

    impl Gatt for FakeGatt {
        fn is_phone(&self) -> bool {
            self.phone
        }

        async fn write(&mut self, data: &[u8]) -> Result<(), String> {
            self.writes.push(data.to_vec());
            Ok(())
        }

        async fn battery(&mut self) -> Option<u8> {
            self.battery
        }
    }

    fn packet() -> Vec<u8> {
        let mut data = vec![0x22, 1];
        data.extend([0u8; 12]);
        data
    }

    #[tokio::test(start_paused = true)]
    async fn frames_and_battery_reach_the_sink() {
        let shared = Shared::default();
        let out = Recorded::default();
        let mut gatt = FakeGatt {
            battery: Some(87),
            ..Default::default()
        };
        let mut events = stream::iter(vec![
            Event::Data(packet()),
            Event::Data(packet()),
            Event::Gone,
        ]);
        let result = session(&mut gatt, &mut events, &shared, &out).await;
        assert_eq!(result, Ok(()));
        assert_eq!(*out.frames.borrow(), 2);
        assert_eq!(
            out.statuses.borrow().as_slice(),
            &[("connected".to_string(), "87%".to_string())]
        );
        assert_eq!(gatt.writes, vec![START.to_vec()]);
    }

    #[tokio::test(start_paused = true)]
    async fn silence_is_an_error() {
        let shared = Shared::default();
        let out = Recorded::default();
        let mut gatt = FakeGatt::default();
        let mut events = stream::pending::<Event>();
        let result = session(&mut gatt, &mut events, &shared, &out).await;
        assert_eq!(result, Err(SessionError::Silent));
        assert_eq!(
            out.statuses.borrow()[0],
            ("connected".to_string(), String::new())
        );
    }

    #[tokio::test(start_paused = true)]
    async fn pause_sends_stop() {
        let shared = Shared::default();
        let out = Recorded::default();
        let mut gatt = FakeGatt::default();
        shared.paused.store(true, Ordering::Relaxed);
        let mut events = stream::pending::<Event>();
        assert_eq!(session(&mut gatt, &mut events, &shared, &out).await, Ok(()));
        assert_eq!(gatt.writes, vec![START.to_vec(), STOP.to_vec()]);
    }

    #[tokio::test(start_paused = true)]
    async fn battery_is_read_every_minute() {
        let shared = Shared::default();
        let out = Recorded::default();
        let mut gatt = FakeGatt {
            battery: Some(50),
            ..Default::default()
        };
        let beat = |_| async { Event::Data(packet()) };
        let mut events = Box::pin(
            stream::unfold(0u32, |n| async move {
                sleep(Duration::from_secs(1)).await;
                (n < 130).then_some((n, n + 1))
            })
            .then(beat),
        );
        let _ = session(&mut gatt, &mut events, &shared, &out).await;
        let battery = out
            .statuses
            .borrow()
            .iter()
            .filter(|(s, _)| s == "connected")
            .count();
        assert_eq!(battery, 3);
    }

    struct FakeConnector {
        finds: VecDeque<Result<Option<String>, String>>,
        shared: Arc<Shared>,
        phone: bool,
    }

    impl Connector for FakeConnector {
        type Gatt = FakeGatt;
        type Events = stream::Iter<std::vec::IntoIter<Event>>;

        async fn find(&mut self, _: &Shared) -> Result<Option<String>, String> {
            match self.finds.pop_front() {
                Some(next) => next,
                None => {
                    self.shared.stop.store(true, Ordering::Relaxed);
                    Ok(None)
                }
            }
        }

        async fn open(&mut self, _: &str) -> Result<(FakeGatt, Self::Events), String> {
            Ok((
                FakeGatt {
                    phone: self.phone,
                    ..Default::default()
                },
                stream::iter(vec![Event::Data(packet()), Event::Gone]),
            ))
        }

        async fn close(&mut self, _: FakeGatt) {}
    }

    #[tokio::test(start_paused = true)]
    async fn statuses_follow_the_python_order() {
        let shared = Arc::new(Shared::default());
        let out = Recorded::default();
        let mut connector = FakeConnector {
            finds: VecDeque::from([
                Ok(None),
                Err("boom".to_string()),
                Ok(Some("Triki-1".to_string())),
            ]),
            shared: shared.clone(),
            phone: false,
        };
        run(&mut connector, &shared, &out, &computer(), &str::to_string).await;
        let states: Vec<String> = out
            .statuses
            .borrow()
            .iter()
            .map(|(s, d)| format!("{s}:{d}"))
            .collect();
        assert_eq!(
            states,
            [
                "searching:",
                "searching:",
                "error:boom",
                "searching:",
                "connecting:",
                "connected:",
                "searching:"
            ]
        );
        assert_eq!(
            shared.name.lock().map(|n| n.clone()).unwrap_or_default(),
            "Triki-1"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn phone_is_named_even_when_found_as_a_cap() {
        let shared = Arc::new(Shared::default());
        let out = Recorded::default();
        let mut connector = FakeConnector {
            finds: VecDeque::from([Ok(Some("Triki".to_string()))]),
            shared: shared.clone(),
            phone: true,
        };
        run(&mut connector, &shared, &out, &computer(), &str::to_string).await;
        assert_eq!(LinkHandle(shared).name(), PHONE);
    }

    fn computer() -> Computer {
        let path = std::env::temp_dir().join(format!("triki-link-{}.key", std::process::id()));
        let computer = Computer::load(&path);
        let _ = std::fs::remove_file(&path);
        computer.unwrap()
    }

    type Sent = futures::channel::mpsc::UnboundedSender<Event>;

    struct PhoneGatt {
        phone: FakePhone,
        session: Option<Session>,
        heard: Vec<Vec<u8>>,
        agrees: Option<bool>,
        answers: Vec<Vec<u8>>,
        old: bool,
        air: Sent,
    }

    impl PhoneGatt {
        fn new(agrees: Option<bool>) -> (PhoneGatt, impl Stream<Item = Event> + Unpin) {
            let (air, events) = futures::channel::mpsc::unbounded();
            let gatt = PhoneGatt {
                phone: FakePhone::new(1),
                session: None,
                heard: Vec::new(),
                agrees,
                answers: Vec::new(),
                old: false,
                air,
            };
            (gatt, events)
        }

        fn say(&self, data: Vec<u8>) {
            let _ = self.air.unbounded_send(Event::Data(data));
        }

        fn sealed(&mut self, payload: &[u8]) -> Vec<u8> {
            self.session.as_mut().unwrap().seal(payload).unwrap()
        }
    }

    impl Gatt for PhoneGatt {
        fn is_phone(&self) -> bool {
            true
        }

        async fn write(&mut self, data: &[u8]) -> Result<(), String> {
            match data[0] {
                _ if self.old => {}
                0x30 => {
                    let commit = self.phone.commit(data);
                    self.say(commit);
                }
                0x32 => {
                    let reveal = self.phone.reveal(data);
                    self.say(reveal);
                }
                0x34 => {
                    self.session = Some(self.phone.session());
                    let early = self.sealed(&packet());
                    self.say(early);
                    if let Some(yes) = self.agrees {
                        let decision = self.sealed(&[0x27, yes as u8]);
                        self.say(decision);
                    }
                }
                _ => {
                    let payload = self.session.as_mut().unwrap().open(data).unwrap();
                    if payload == PHONE_START {
                        for answer in std::mem::take(&mut self.answers) {
                            let _lost_in_the_air = self.sealed(&answer);
                            let sealed = self.sealed(&answer);
                            self.say(sealed);
                        }
                        let _ = self.air.unbounded_send(Event::Gone);
                    }
                    self.heard.push(payload);
                }
            }
            Ok(())
        }

        async fn battery(&mut self) -> Option<u8> {
            Some(64)
        }
    }

    struct Judge<'a>(Recorded, &'a Shared, Verdict);

    impl Out for Judge<'_> {
        fn frame(&self, frame: Frame) {
            self.0.frame(frame);
        }

        fn touch(&self, touch: Touch) {
            self.0.touch(touch);
        }

        fn phone(&self, phone: Phone) {
            assert_eq!(phone.code.len(), 6);
            self.1.judge(&phone.key, self.2);
        }

        fn missed(&self) {
            self.0.missed();
        }

        fn status(&self, state: &str, details: &str) {
            self.0.status(state, details);
        }
    }

    #[tokio::test(start_paused = true)]
    async fn phone_works_once_both_sides_agree() {
        let shared = Shared::default();
        shared.trackpad.store(true, Ordering::Relaxed);
        let out = Judge(Recorded::default(), &shared, Verdict::Allowed);
        let (mut gatt, mut events) = PhoneGatt::new(Some(true));
        let mut data = vec![0x23, 1, 10, 0, 200, 0, 0x38, 0xff];
        data.extend(packet());
        gatt.answers = vec![data];
        let result = phone_session(&mut gatt, &mut events, &shared, &out, &computer()).await;
        assert_eq!(result, Ok(()));
        assert_eq!(*out.0.frames.borrow(), 1, "nothing counts before the start");
        assert_eq!(*out.0.missed.borrow(), 1);
        assert_eq!(
            *out.0.touches.borrow(),
            [Touch::Move {
                t: 10,
                x: 1.0,
                y: -1.0
            }]
        );
        assert_eq!(gatt.heard, [vec![0x26, 1], vec![0x20, 0x10], vec![0x21, 1]]);
        assert_eq!(
            *out.0.statuses.borrow(),
            [("connected".to_string(), "64%".to_string())]
        );
    }

    #[tokio::test(start_paused = true)]
    async fn phone_does_nothing_without_both_approvals() {
        for (agrees, verdict, refused) in [
            (None, Verdict::Allowed, false),
            (Some(true), Verdict::Unknown, false),
            (Some(false), Verdict::Allowed, true),
            (Some(true), Verdict::Refused, true),
        ] {
            let shared = Shared::default();
            let out = Judge(Recorded::default(), &shared, verdict);
            let (mut gatt, mut events) = PhoneGatt::new(agrees);
            let computer = computer();
            let session = phone_session(&mut gatt, &mut events, &shared, &out, &computer);
            let result = timeout(Duration::from_secs(60), session).await;
            if refused {
                assert_eq!(result, Ok(Err(SessionError::Refused)));
            } else {
                assert!(result.is_err(), "keeps waiting");
            }
            assert!(!gatt.heard.contains(&PHONE_START.to_vec()));
            assert_eq!(*out.0.frames.borrow(), 0);
            assert!(out.0.statuses.borrow().is_empty());
        }
    }

    #[tokio::test(start_paused = true)]
    async fn verdict_about_another_phone_does_not_count() {
        let shared = Shared::default();
        shared.judge("aa", Verdict::Allowed);
        assert_eq!(shared.verdict("aa"), Verdict::Allowed);
        assert_eq!(shared.verdict("bb"), Verdict::Unknown);
    }

    #[tokio::test(start_paused = true)]
    async fn old_phone_app_and_plain_packets_are_told_apart() {
        let shared = Shared::default();
        let out = Judge(Recorded::default(), &shared, Verdict::Allowed);
        let (mut gatt, mut events) = PhoneGatt::new(None);
        gatt.old = true;
        let result = phone_session(&mut gatt, &mut events, &shared, &out, &computer()).await;
        assert_eq!(result, Err(SessionError::OldPhone));
        let (mut gatt, mut events) = PhoneGatt::new(Some(true));
        gatt.say(packet());
        let result = phone_session(&mut gatt, &mut events, &shared, &out, &computer()).await;
        assert_eq!(result, Err(SessionError::Broken));
        let (mut gatt, mut events) = PhoneGatt::new(None);
        let air = gatt.air.clone();
        let late = async move {
            sleep(Duration::from_secs(1)).await;
            let _ = air.unbounded_send(Event::Data(packet()));
        };
        let computer = computer();
        let session = phone_session(&mut gatt, &mut events, &shared, &out, &computer);
        let (result, ()) = futures::join!(session, late);
        assert_eq!(result, Err(SessionError::Broken));
        assert_eq!(*out.0.frames.borrow(), 0);
    }

    #[test]
    fn name_filter_is_case_insensitive() {
        assert!(starts_with_triki("TRIKI-02"));
        assert!(starts_with_triki("triki"));
        assert!(!starts_with_triki("My Triki"));
    }
}
