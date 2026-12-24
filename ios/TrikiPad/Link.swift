import CoreBluetooth
import UIKit

enum LinkStatus: Equatable {
    case starting, unsupported, noPermission, bluetoothOff, waiting, connected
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
    var onTrackpadSupport: (Bool) -> Void = { _ in }
    var onPairingCode: (String?) -> Void = { _ in }

    private var manager: CBPeripheralManager?
    private var tx: CBMutableCharacteristic?
    private var central: CBCentral? { didSet { reportSupport() } }
    private var started = false { didSet { reportSupport() } }
    /// The desktop announces trackpad support by sending any `21 xx` in this connection.
    private var trackpadKnown = false { didSet { reportSupport() } }
    private var active = false
    private var published = false
    private var queue = PacketQueue()
    private var challenge: [UInt8]?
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

    private func reportSupport() {
        onTrackpadSupport(trackpadKnown && isStreaming)
    }

    private func answer(_ challenge: [UInt8]) {
        self.challenge = challenge
        guard let central, central.maximumUpdateValueLength >= Auth.replySize,
              let reply = identity.reply(to: challenge)
        else { return }
        queue.append(reply)
        pump()
    }

    private func pump() {
        guard let manager, let tx, let central, active else { return }
        while !queue.isEmpty {
            let batch = queue.batch(maxLength: central.maximumUpdateValueLength)
            guard !batch.bytes.isEmpty,
                  manager.updateValue(Data(batch.bytes), for: tx, onSubscribedCentrals: [central])
            else { return }
            queue.remove(batch)
        }
    }

    private func forget() {
        central = nil
        started = false
        published = false
        tx = nil
        trackpadKnown = false
        challenge = nil
        queue.clear()
        onTrackpad(.reset)
        onPairingCode(nil)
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
        guard active, published, central == nil, !manager.isAdvertising else { return }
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
        self.central = central
        queue.clear()
        onTrackpad(.reset)
        onPairingCode(nil)
        peripheral.setDesiredConnectionLatency(.low, for: central)
        peripheral.stopAdvertising()
        onStatus(.connected)
    }

    func peripheralManager(
        _ peripheral: CBPeripheralManager, central: CBCentral, didUnsubscribeFrom characteristic: CBCharacteristic
    ) {
        guard characteristic.uuid == Self.txID, central.identifier == self.central?.identifier else { return }
        self.central = nil
        started = false
        trackpadKnown = false
        challenge = nil
        queue.clear()
        onTrackpad(.reset)
        onPairingCode(nil)
        onStatus(.waiting)
        advertise(peripheral)
    }

    func peripheralManager(_ peripheral: CBPeripheralManager, didReceiveWrite requests: [CBATTRequest]) {
        for request in requests where request.characteristic.uuid == Self.rxID {
            switch request.value.flatMap(Command.init) {
            case .start:
                started = true
                onTrackpad(.reset)
                onPairingCode(nil)
            case .stop:
                started = false
                queue.clear()
                onTrackpad(.reset)
                onPairingCode(nil)
            case .enterTrackpad:
                trackpadKnown = true
                onPairingCode(nil)
                if isStreaming { onTrackpad(.enter) }
            case .leaveTrackpad:
                trackpadKnown = true
                onTrackpad(.leave)
            case let .challenge(bytes):
                answer(bytes)
            case .showCode:
                if let challenge { onPairingCode(Auth.code(publicKey: identity.publicKey, challenge: challenge)) }
            case .hideCode:
                onPairingCode(nil)
            case nil:
                break
            }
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
