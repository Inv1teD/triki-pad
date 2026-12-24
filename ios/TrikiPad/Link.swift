import CoreBluetooth
import UIKit

enum LinkStatus: Equatable {
    case starting, unsupported, noPermission, bluetoothOff, waiting, connected, outdated, bluetoothError
}

enum TrackpadSignal {
    case enter, leave, reset
}

@MainActor
final class Link: NSObject {
    private static let serviceID = CBUUID(string: "7B1D0001-5452-494B-4950-484F4E450001")
    private static let batteryID = CBUUID(string: "7B1D0002-5452-494B-4950-484F4E450001")
    private static let txID = CBUUID(string: "6E400003-B5A3-F393-E0A9-E50E24DCCA9E")
    private static let rxID = CBUUID(string: "6E400002-B5A3-F393-E0A9-E50E24DCCA9E")

    var onStatus: (LinkStatus) -> Void = { _ in }
    var onTrackpad: (TrackpadSignal) -> Void = { _ in }
    var onStreaming: (Bool) -> Void = { _ in }
    var onPairing: (Pairing?) -> Void = { _ in }

    private var manager: CBPeripheralManager?
    private var tx: CBMutableCharacteristic?
    private var central: CBCentral? { didSet { onStreaming(isStreaming) } }
    private var started = false { didSet { onStreaming(isStreaming) } }
    private var active = false
    private var published = false
    private var queue = PacketQueue()
    /// Bytes already final (handshake messages and sealed frames), resent unchanged until accepted.
    private var ready: [[UInt8]] = []
    private var session: Session?
    private var computer: [UInt8] = []
    private var approval: Approval? { didSet { if approval?.card != oldValue?.card { onPairing(approval?.card) } } }
    private var trust = TrustStore()
    private var seat = Seat<UUID>()
    private var watchdog: Task<Void, Never>?
    private lazy var identity = Identity.load()

    var isStreaming: Bool { active && started && central != nil }

    func start() {
        active = true
        UIDevice.current.isBatteryMonitoringEnabled = true
        if let manager {
            publish(manager)
        } else {
            manager = CBPeripheralManager(delegate: self, queue: nil)
        }
    }

    func stop() {
        active = false
        if let manager, manager.state == .poweredOn {
            manager.stopAdvertising()
            manager.removeAllServices()
        }
        forget()
        if manager?.state == .poweredOn { onStatus(.waiting) }
    }

    func send(_ packet: [UInt8]) {
        guard isStreaming else { return }
        queue.append(packet)
        pump()
    }

    private var now: Double { ProcessInfo.processInfo.systemUptime }

    func confirmPairing(_ code: String) {
        guard approval?.confirm(code, at: now) == true else { return }
        trust.add(computer)
        queue.append(Command.userAnswer(approved: true))
        pump()
    }

    func cancelPairing(_ code: String) {
        guard approval?.cancel(code) == true else { return }
        trust.remove(computer)
        started = false
        queue.clear()
        if let frame = session?.seal(Command.userAnswer(approved: false)) { ready.append(frame) }
        session?.end()
        pump()
        release()
    }

    private func release() {
        seat.release()
        if let manager, manager.state == .poweredOn { advertise(manager) }
    }

    private func watch() {
        watchdog?.cancel()
        guard let deadline = seat.deadline else { return }
        let delay = max(deadline - now, 0)
        watchdog = Task { [weak self] in
            try? await Task.sleep(for: .seconds(delay))
            guard !Task.isCancelled, let self else { return }
            guard self.seat.expire(at: self.now) else { return self.watch() }
            self.endSession()
            self.central = nil
            self.onStatus(.waiting)
            self.release()
        }
    }

    private func receive(_ message: [UInt8]) {
        switch session?.receive(message) {
        case let .send(reply):
            guard let central, central.maximumUpdateValueLength >= Session.minimumUpdateLength else {
                session?.end()
                onStatus(.bluetoothError)
                release()
                return
            }
            if reply.first == Session.commitHeader {
                seat.startHandshake(at: now)
                watch()
            }
            ready.append(reply)
            pump()
        case let .established(computer, code):
            seat.finishHandshake()
            self.computer = computer
            approval = Approval(code: code, trusted: trust.contains(computer), at: now)
            if approval?.trusted == true {
                queue.append(Command.userAnswer(approved: true))
                pump()
            }
        case let .payload(payload):
            if let command = Command(payload) { obey(command) }
        case .outdated:
            onStatus(.outdated)
            release()
        case .failed:
            endStreaming()
            onStatus(.waiting)
            release()
        case nil:
            break
        }
    }

    private func obey(_ command: Command) {
        switch command {
        case .start:
            guard approval?.trusted == true else { return }
            approval?.computerSays(approved: true, at: now)
            onTrackpad(.reset)
            started = true
        case .stop:
            started = false
            queue.clear()
            onTrackpad(.reset)
        case .enterTrackpad:
            if isStreaming { onTrackpad(.enter) }
        case .leaveTrackpad:
            onTrackpad(.leave)
        case .approved:
            approval?.computerSays(approved: true, at: now)
        case .notApproved:
            started = false
            onTrackpad(.reset)
            approval?.computerSays(approved: false, at: now)
        }
    }

    private func pump() {
        guard let manager, let tx, let central, active else { return }
        while true {
            if ready.isEmpty {
                let batch = queue.batch(maxLength: central.maximumUpdateValueLength - Session.frameOverhead)
                guard !batch.bytes.isEmpty, let frame = session?.seal(batch.bytes) else { return }
                queue.remove(batch)
                ready.append(frame)
            }
            guard let next = ready.first,
                  manager.updateValue(Data(next), for: tx, onSubscribedCentrals: [central])
            else { return }
            ready.removeFirst()
        }
    }

    private func endStreaming() {
        started = false
        queue.clear()
        ready.removeAll()
        approval = nil
        onTrackpad(.reset)
    }

    private func endSession() {
        session = nil
        endStreaming()
    }

    private func forget() {
        central = nil
        published = false
        tx = nil
        seat.clear()
        endSession()
    }

    private func publish(_ manager: CBPeripheralManager) {
        guard active, manager.state == .poweredOn, !published else { return }
        published = true
        let tx = CBMutableCharacteristic(type: Self.txID, properties: .notify, value: nil, permissions: .readable)
        let rx = CBMutableCharacteristic(
            type: Self.rxID, properties: [.write, .writeWithoutResponse], value: nil, permissions: .writeable)
        let battery = CBMutableCharacteristic(type: Self.batteryID, properties: .read, value: nil, permissions: .readable)
        let service = CBMutableService(type: Self.serviceID, primary: true)
        service.characteristics = [tx, rx, battery]
        self.tx = tx
        manager.removeAllServices()
        manager.add(service)
        onStatus(.waiting)
    }

    private func advertise(_ manager: CBPeripheralManager) {
        guard active, published, seat.isOpen, !manager.isAdvertising else { return }
        manager.startAdvertising([
            CBAdvertisementDataServiceUUIDsKey: [Self.serviceID],
            CBAdvertisementDataLocalNameKey: "Triki",
        ])
    }

    private var batteryData: Data {
        let level = UIDevice.current.batteryLevel
        return level < 0 ? Data() : Data([UInt8(min(max(level * 100, 0), 100).rounded())])
    }
}

// The manager is created with a nil queue, so every callback arrives on the main thread.
extension Link: @preconcurrency CBPeripheralManagerDelegate {
    func peripheralManagerDidUpdateState(_ peripheral: CBPeripheralManager) {
        switch peripheral.state {
        case .poweredOn:
            onStatus(.waiting)
            publish(peripheral)
        case .poweredOff:
            forget()
            onStatus(.bluetoothOff)
        case .unauthorized:
            forget()
            onStatus(.noPermission)
        case .unsupported:
            forget()
            onStatus(.unsupported)
        default:
            forget()
            onStatus(.starting)
        }
    }

    func peripheralManager(_ peripheral: CBPeripheralManager, didAdd service: CBService, error: (any Error)?) {
        if error == nil {
            advertise(peripheral)
        } else {
            published = false
        }
    }

    func peripheralManager(
        _ peripheral: CBPeripheralManager, central: CBCentral, didSubscribeTo characteristic: CBCharacteristic
    ) {
        guard active, characteristic.uuid == Self.txID else { return }
        guard seat.admits(central.identifier, at: now) else { return }
        endSession()
        self.central = central
        session = Session(identity: identity.key)
        seat.subscribe(central.identifier, at: now)
        watch()
        peripheral.setDesiredConnectionLatency(.low, for: central)
        peripheral.stopAdvertising()
        onStatus(.connected)
    }

    func peripheralManager(
        _ peripheral: CBPeripheralManager, central: CBCentral, didUnsubscribeFrom characteristic: CBCharacteristic
    ) {
        guard characteristic.uuid == Self.txID, central.identifier == self.central?.identifier else { return }
        self.central = nil
        seat.clear()
        endSession()
        onStatus(.waiting)
        advertise(peripheral)
    }

    func peripheralManager(_ peripheral: CBPeripheralManager, didReceiveWrite requests: [CBATTRequest]) {
        for request in requests
        where request.characteristic.uuid == Self.rxID && request.central.identifier == central?.identifier {
            if let value = request.value { receive(Array(value)) }
        }
        // One response answers the whole batch of requests.
        if let first = requests.first { peripheral.respond(to: first, withResult: .success) }
    }

    func peripheralManager(_ peripheral: CBPeripheralManager, didReceiveRead request: CBATTRequest) {
        guard request.characteristic.uuid == Self.batteryID else {
            peripheral.respond(to: request, withResult: .readNotPermitted)
            return
        }
        let data = batteryData
        guard request.offset <= data.count else {
            peripheral.respond(to: request, withResult: .invalidOffset)
            return
        }
        request.value = data.dropFirst(request.offset)
        peripheral.respond(to: request, withResult: .success)
    }

    func peripheralManagerIsReady(toUpdateSubscribers peripheral: CBPeripheralManager) {
        pump()
    }
}
