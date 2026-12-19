use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use btleplug::api::{
    Central, CentralEvent, CharPropFlags, Characteristic, Manager as _, Peripheral as _,
    ScanFilter, WriteType,
};
use btleplug::platform::{Adapter, Manager, Peripheral};
use crossbeam_channel::Sender;
use futures::{Stream, StreamExt};
use tokio::time::{Instant, sleep, timeout};
use triki_core::app::{Inbox, LinkControl};
use triki_core::gestures::{Frame, FrameParser};
use uuid::Uuid;

const RX: Uuid = Uuid::from_u128(0x6e400002_b5a3_f393_e0a9_e50e24dcca9e);
const TX: Uuid = Uuid::from_u128(0x6e400003_b5a3_f393_e0a9_e50e24dcca9e);
const BATTERY: Uuid = Uuid::from_u128(0x00002a19_0000_1000_8000_00805f9b34fb);
const START: [u8; 8] = [0x20, 0x10, 0x00, 0xD0, 0x07, 0x34, 0x00, 0x03];
const STOP: [u8; 7] = [0x20, 0, 0, 0, 0, 0, 0];
const SILENCE: Duration = Duration::from_secs(5);
const SCAN: Duration = Duration::from_secs(5);
const BACK_OFF: Duration = Duration::from_secs(3);
const BATTERY_EVERY: Duration = Duration::from_secs(60);
const CONNECT: Duration = Duration::from_secs(15);
const ADAPTER: Duration = Duration::from_secs(10);
const TICK: Duration = Duration::from_millis(250);

#[derive(Default)]
pub struct Shared {
    paused: AtomicBool,
    stop: AtomicBool,
    name: Mutex<String>,
}

impl Shared {
    fn idle(&self) -> bool {
        self.stop.load(Ordering::Relaxed) || self.paused.load(Ordering::Relaxed)
    }

    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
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

    fn close(&self) {
        self.0.stop.store(true, Ordering::Relaxed);
    }
}

pub trait Out {
    fn frame(&self, frame: Frame);
    fn status(&self, state: &str, details: &str);
}

pub struct InboxOut(pub Sender<Inbox>);

impl Out for InboxOut {
    fn frame(&self, frame: Frame) {
        let _ = self.0.send(Inbox::Frame(frame));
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
}

pub trait Connector {
    type Gatt: Gatt;
    type Events: Stream<Item = Event> + Unpin;
    async fn find(&mut self, shared: &Shared) -> Result<Option<String>, String>;
    async fn open(&mut self, name: &str) -> Result<(Self::Gatt, Self::Events), String>;
    async fn close(&mut self, gatt: Self::Gatt);
}

#[derive(Debug, PartialEq)]
pub enum SessionError {
    Silent,
    Gatt(String),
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
            let text = gatt
                .battery()
                .await
                .map(|b| format!("{b}%"))
                .unwrap_or_default();
            out.status("connected", &text);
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
    silent_text: &dyn Fn() -> String,
) {
    while !shared.stopped() {
        if shared.paused.load(Ordering::Relaxed) {
            out.status("paused", "");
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
                        let result = session(&mut gatt, &mut events, shared, out).await;
                        connector.close(gatt).await;
                        match result {
                            Ok(()) => None,
                            Err(SessionError::Silent) => Some(silent_text()),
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
    pub fn start(handle: &LinkHandle, out: Sender<Inbox>) -> Link {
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
                let out = InboxOut(out);
                runtime.block_on(async {
                    let mut ble = Ble::default();
                    run(&mut ble, &for_thread, &out, &|| {
                        triki_core::lang::tr("silent", &[])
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
    found: Option<Peripheral>,
}

fn text(e: btleplug::Error) -> String {
    e.to_string()
}

fn starts_with_triki(name: &str) -> bool {
    name.to_lowercase().starts_with("triki")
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
}

impl Gatt for BleGatt {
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
                if let Some(name) = properties.local_name.filter(|n| starts_with_triki(n)) {
                    self.found = Some(peripheral);
                    result = Some(name);
                    break 'scan;
                }
            }
            sleep(Duration::from_millis(200)).await;
        }
        let _ = adapter.stop_scan().await;
        Ok(result)
    }

    async fn open(&mut self, _name: &str) -> Result<(BleGatt, BoxedEvents), String> {
        let adapter = self.adapter().await?;
        let peripheral = self.found.take().ok_or_else(|| "device lost".to_string())?;
        let id = peripheral.id();
        let disconnected = adapter.events().await.map_err(text)?;
        timeout(CONNECT, peripheral.connect())
            .await
            .map_err(|_| "Connection timed out".to_string())?
            .map_err(text)?;
        peripheral.discover_services().await.map_err(text)?;
        let characteristics = peripheral.characteristics();
        let find = |uuid: Uuid| characteristics.iter().find(|c| c.uuid == uuid).cloned();
        let tx = find(TX).ok_or_else(|| "No data characteristic".to_string())?;
        let rx = find(RX).ok_or_else(|| "No command characteristic".to_string())?;
        let battery = find(BATTERY).filter(|c| c.properties.contains(CharPropFlags::READ));
        peripheral.subscribe(&tx).await.map_err(text)?;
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
            },
            events,
        ))
    }

    async fn close(&mut self, gatt: BleGatt) {
        let _ = gatt.peripheral.disconnect().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::stream;
    use std::cell::RefCell;
    use std::collections::VecDeque;

    #[derive(Default)]
    struct Recorded {
        frames: RefCell<usize>,
        statuses: RefCell<Vec<(String, String)>>,
    }

    impl Out for Recorded {
        fn frame(&self, _: Frame) {
            *self.frames.borrow_mut() += 1;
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
    }

    impl Gatt for FakeGatt {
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
                FakeGatt::default(),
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
        };
        run(&mut connector, &shared, &out, &|| "silent".to_string()).await;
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

    #[test]
    fn name_filter_is_case_insensitive() {
        assert!(starts_with_triki("TRIKI-02"));
        assert!(starts_with_triki("triki"));
        assert!(!starts_with_triki("My Triki"));
    }
}
