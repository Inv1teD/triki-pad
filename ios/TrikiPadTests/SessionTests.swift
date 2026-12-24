import CryptoKit
import Foundation
import Security
import Testing
@testable import TrikiPad

private func repeated(_ byte: UInt8, _ count: Int = 32) -> [UInt8] { Array(repeating: byte, count: count) }

private func hex(_ bytes: some Sequence<UInt8>) -> String {
    bytes.map { String($0 >> 4, radix: 16) + String($0 & 15, radix: 16) }.joined()
}

private func raw(_ key: SymmetricKey) -> [UInt8] { key.withUnsafeBytes { Array($0) } }

private struct Desktop {
    let identity: Curve25519.Signing.PrivateKey
    let ephemeral: Curve25519.KeyAgreement.PrivateKey
    let nonce = repeated(0x06, 16)
    var commit: [UInt8] = []
    var transcript: [UInt8] = []
    var keys: Session.Keys?

    init() throws {
        identity = try .init(rawRepresentation: Data(repeated(0x02)))
        ephemeral = try .init(rawRepresentation: Data(repeated(0x04)))
    }

    var publicKey: [UInt8] { Array(identity.publicKey.rawRepresentation) }
    var hello: [UInt8] { [0x30, 0x01] + publicKey + Array(ephemeral.publicKey.rawRepresentation) }
    var challenge: [UInt8] { [0x32] + nonce }

    mutating func finish(_ reveal: [UInt8]) throws -> [UInt8]? {
        guard reveal.count == 145, reveal[0] == 0x33 else { return nil }
        let phone = Array(reveal[1..<33]), theirs = Array(reveal[33..<65]), phoneNonce = Array(reveal[65..<81])
        guard commit == [0x31] + Session.hash("triki-pad-v2 commit", phone, theirs, phoneNonce) else { return nil }
        transcript = Session.hash(
            "triki-pad-v2", publicKey, Array(ephemeral.publicKey.rawRepresentation), nonce, phone, theirs, phoneNonce)
        let key = try Curve25519.Signing.PublicKey(rawRepresentation: Data(phone))
        guard key.isValidSignature(
            Data(reveal[81...]), for: Data(Session.bytes("triki-pad-v2 phone") + transcript))
        else { return nil }
        let secret = try ephemeral.sharedSecretFromKeyAgreement(with: .init(rawRepresentation: Data(theirs)))
        keys = Session.keys(secret: secret, transcript: transcript)
        return [0x34] + Array(try identity.signature(for: Session.bytes("triki-pad-v2 computer") + transcript))
    }

    func frame(_ payload: [UInt8], counter: UInt32) throws -> [UInt8] {
        let keys = try #require(keys)
        return try #require(Session.frame(payload, counter: counter, key: keys.toPhone))
    }
}

private func phone() throws -> Session {
    Session(
        identity: try .init(rawRepresentation: Data(repeated(0x01))),
        ephemeral: try .init(rawRepresentation: Data(repeated(0x03))),
        nonce: repeated(0x05, 16))
}

private func bytes(_ event: Session.Event?) throws -> [UInt8] {
    guard case let .send(message) = event else {
        Issue.record("expected a reply, got \(String(describing: event))")
        return []
    }
    return message
}

private func connected() throws -> (Session, Desktop) {
    var session = try phone()
    var desktop = try Desktop()
    desktop.commit = try bytes(session.receive(desktop.hello))
    let revealed = try bytes(session.receive(desktop.challenge))
    let finished = try desktop.finish(revealed)
    let proof = try #require(finished)
    _ = session.receive(proof)
    return (session, desktop)
}

struct SessionTests {
    @Test func fullHandshakeThenFramesBothWays() throws {
        var session = try phone()
        var desktop = try Desktop()
        desktop.commit = try bytes(session.receive(desktop.hello))
        #expect(desktop.commit.count == 33)
        let reveal = try bytes(session.receive(desktop.challenge))
        let finished = try desktop.finish(reveal)
        let proof = try #require(finished)
        let code = Session.code(transcript: desktop.transcript)
        #expect(session.receive(proof) == .established(computer: desktop.publicKey, code: code))
        #expect(session.receive(try desktop.frame([0x20, 0x10], counter: 0)) == .payload([0x20, 0x10]))
        #expect(session.receive(try desktop.frame([0x21, 0x01], counter: 5)) == .payload([0x21, 0x01]))
        let keys = try #require(desktop.keys)
        for counter in 0..<2 {
            let frameBytes = session.seal([0x27, 1])
            let frame = try #require(frameBytes)
            #expect(frame.count == 2 + Session.frameOverhead)
            let opened = try #require(Session.open(frame, key: keys.toComputer))
            #expect(opened.0 == UInt32(counter) && opened.1 == [0x27, 1])
        }
    }

    @Test func sharedVector() throws {
        var (session, desktop) = try connected()
        let keys = try #require(desktop.keys)
        let frameBytes = session.seal([0x22])
        let frame = try #require(frameBytes)
        #expect(hex(desktop.transcript) == "b674eec3468c4dfe7c809326798169467f0f7f018be45f0a0a7824d6491f7d3e")
        #expect(Session.code(transcript: desktop.transcript) == "264 395")
        #expect(hex(raw(keys.toComputer)) == "b7e7720ab0fd67660c811b0ac859fbce6755f136ab58451d201c469b4c20321d")
        #expect(hex(raw(keys.toPhone)) == "f56397686956be16073a36719f6287a6ca62d55df7c2e1ef78cc3a4c782c4e85")
        #expect(hex(frame) == "4000000000f8962a62197c58f0daca0580aca27c4073")
    }

    @Test func wrongOrderEndsIt() throws {
        var session = try phone()
        let desktop = try Desktop()
        #expect(session.receive(desktop.challenge) == .failed)
        #expect(session.receive(desktop.hello) == nil)
        var second = try phone()
        _ = second.receive(desktop.hello)
        #expect(second.receive([0x34] + repeated(0, 64)) == .failed)
        #expect(second.receive(desktop.challenge) == nil)
    }

    @Test func repeatedHelloIsNotAnswered() throws {
        var session = try phone()
        let desktop = try Desktop()
        _ = try bytes(session.receive(desktop.hello))
        #expect(session.receive(desktop.hello) == .failed)
        #expect(session.receive(desktop.hello) == nil)
    }

    @Test(arguments: [65, 67])
    func wrongLengthEndsIt(length: Int) throws {
        var session = try phone()
        let hello = try Desktop().hello + [0]
        #expect(session.receive(Array(hello.prefix(length))) == .failed)
    }

    @Test(arguments: [[0x20, 0x10], [0x22] + repeated(0xa0, 16)] as [[UInt8]])
    func oldDesktopIsRecognised(first: [UInt8]) throws {
        var session = try phone()
        #expect(session.receive(first) == .outdated)
        #expect(session.receive(try Desktop().hello) == nil)
    }

    @Test func tamperedCommitDoesNotMatchTheReveal() throws {
        var session = try phone()
        var desktop = try Desktop()
        desktop.commit = try bytes(session.receive(desktop.hello))
        desktop.commit[5] ^= 1
        let reveal = try bytes(session.receive(desktop.challenge))
        let finished = try desktop.finish(reveal)
        #expect(finished == nil)
    }

    @Test func tamperedSignatureEndsIt() throws {
        var session = try phone()
        var desktop = try Desktop()
        desktop.commit = try bytes(session.receive(desktop.hello))
        let revealed = try bytes(session.receive(desktop.challenge))
        let finished = try desktop.finish(revealed)
        let proof = try #require(finished)
        var forged = proof
        forged[10] ^= 1
        #expect(session.receive(forged) == .failed)
        #expect(session.receive(proof) == nil)
        #expect(session.seal([1]) == nil)
    }

    @Test(arguments: [0, 1, 5, 7, 22])
    func tamperedFrameEndsIt(index: Int) throws {
        var (session, desktop) = try connected()
        var frame = try desktop.frame([0x20, 0x10], counter: 0)
        frame[index] ^= 1
        #expect(session.receive(frame) == .failed)
        #expect(session.receive(try desktop.frame([0x20, 0x10], counter: 1)) == nil)
    }

    @Test(arguments: [UInt32(3), 2])
    func replayedOrOlderCounterEndsIt(counter: UInt32) throws {
        var (session, desktop) = try connected()
        _ = session.receive(try desktop.frame([1], counter: 3))
        #expect(session.receive(try desktop.frame([1], counter: counter)) == .failed)
    }

    @Test func allZeroKeyIsRefused() throws {
        var session = try phone()
        let hello = try Desktop().hello.prefix(34) + repeated(0)
        #expect(session.receive(Array(hello)) == .failed)
    }

    @Test func directionKeysAreNotInterchangeable() throws {
        var (session, desktop) = try connected()
        let keys = try #require(desktop.keys)
        #expect(raw(keys.toComputer) != raw(keys.toPhone))
        let ownBytes = session.seal([0x20, 0x10])
        let own = try #require(ownBytes)
        #expect(Session.open(own, key: keys.toPhone) == nil)
        #expect(session.receive(own) == .failed)
    }

    @Test func nothingIsSealedBeforeTheHandshakeEnds() throws {
        var session = try phone()
        #expect(session.seal([1]) == nil)
    }
}

struct ApprovalTests {
    private func asking(trusted: Bool = false) -> Approval {
        Approval(code: "1", trusted: trusted, at: 0)
    }

    @Test func newComputerAsksThenWaits() {
        var approval = asking()
        #expect(approval.card == .ask(code: "1"))
        approval.computerSays(approved: false, at: 0)
        let confirmed = approval.confirm("1", at: 1)
        #expect(confirmed && approval.trusted && approval.card == .waiting(code: "1"))
        approval.computerSays(approved: false, at: 1)
        #expect(approval.card == .waiting(code: "1"))
        approval.computerSays(approved: true, at: 2)
        #expect(approval.card == nil)
    }

    @Test func computerThatApprovedFirstLeavesNothingToWaitFor() {
        var approval = asking()
        approval.computerSays(approved: true, at: 0)
        #expect(approval.card == .ask(code: "1") && !approval.trusted)
        let confirmed = approval.confirm("1", at: 1)
        #expect(confirmed && approval.card == nil)
    }

    @Test func aCodeFromAnotherCardApprovesNothing() {
        var approval = asking()
        let confirmed = approval.confirm("2", at: 1)
        let cancelled = approval.cancel("2")
        #expect(!confirmed && !cancelled && !approval.trusted && approval.card == .ask(code: "1"))
    }

    @Test func sameCodeWaitsUntilTheCardHasBeenSeen() {
        var approval = asking()
        let early = approval.confirm("1", at: 0.69)
        #expect(!early && !approval.trusted)
        let later = approval.confirm("1", at: 0.7)
        #expect(later)
        var again = asking(trusted: true)
        again.computerSays(approved: false, at: 5)
        let tooSoon = again.confirm("1", at: 5.5)
        #expect(!tooSoon)
    }

    @Test func cancelNeedsNoDelay() {
        var approval = asking()
        let cancelled = approval.cancel("1")
        #expect(cancelled && approval.card == nil)
        approval.computerSays(approved: false, at: 1)
        let confirmed = approval.confirm("1", at: 2)
        #expect(approval.card == nil && !confirmed)
    }

    @Test func knownComputerThatForgotAsksAgainAndCanBeCancelled() {
        var approval = asking(trusted: true)
        #expect(approval.card == nil)
        approval.computerSays(approved: false, at: 0)
        #expect(approval.card == .ask(code: "1"))
        let cancelled = approval.cancel("1")
        #expect(cancelled && !approval.trusted)
    }

    @Test func storeForgetsARemovedComputer() {
        let service = "app.trikipad.phone.tests.\(UUID().uuidString)"
        defer { SecItemDelete([kSecClass: kSecClassGenericPassword, kSecAttrService: service] as CFDictionary) }
        var store = TrustStore(service: service)
        store.add(repeated(9))
        store.add(repeated(8))
        store.remove(repeated(9))
        #expect(!store.contains(repeated(9)))
        #expect(!TrustStore(service: service).contains(repeated(9)))
        #expect(TrustStore(service: service).contains(repeated(8)))
    }

    @Test func storeRemembersApprovedComputers() {
        let service = "app.trikipad.phone.tests.\(UUID().uuidString)"
        defer { SecItemDelete([kSecClass: kSecClassGenericPassword, kSecAttrService: service] as CFDictionary) }
        var store = TrustStore(service: service)
        #expect(!store.contains(repeated(9)))
        store.add(repeated(9))
        #expect(TrustStore(service: service).contains(repeated(9)))
        #expect(!TrustStore(service: service).contains(repeated(8)))
    }

    @Test func identityIsKept() {
        let service = "app.trikipad.phone.tests.\(UUID().uuidString)"
        defer { SecItemDelete([kSecClass: kSecClassGenericPassword, kSecAttrService: service] as CFDictionary) }
        let first = Identity.load(service: service).key.publicKey.rawRepresentation
        #expect(Identity.load(service: service).key.publicKey.rawRepresentation == first)
    }

    @Test func answersAreNeverMergedOrDropped() {
        var queue = PacketQueue(capacity: 2)
        queue.append(Command.userAnswer(approved: true))
        queue.append(Command.userAnswer(approved: true))
        for _ in 0..<100 { queue.append(TouchPacket.make(TouchPacket.button, time: 0)) }
        for _ in 0..<10 { queue.append(Packet.encode(Frame(gyro: .zero, accel: .zero), down: false)) }
        #expect(queue.touches.prefix(2) == [[0x27, 1], [0x27, 1]])
    }
}

struct SeatTests {
    private func handshaking() -> Seat<Int> {
        var seat = Seat<Int>()
        seat.subscribe(1, at: 0)
        seat.startHandshake(at: 1)
        return seat
    }

    @Test func nobodyReplacesARunningHandshake() {
        let seat = handshaking()
        #expect(!seat.admits(2, at: 5) && seat.admits(1, at: 5) && !seat.isOpen)
    }

    @Test func nobodyReplacesAComputerWaitingForTheUser() {
        var seat = handshaking()
        seat.finishHandshake()
        #expect(seat.deadline == nil && !seat.admits(2, at: 1000))
        let expired = seat.expire(at: 1000)
        #expect(!expired)
    }

    @Test func aStalledHandshakeIsDroppedAfterTenSeconds() {
        var seat = handshaking()
        let early = seat.expire(at: 10.9)
        #expect(!early && !seat.isOpen)
        let late = seat.expire(at: 11)
        #expect(late && seat.isOpen && seat.admits(2, at: 11))
    }

    @Test func aSilentSubscriberIsDroppedToo() {
        var seat = Seat<Int>()
        seat.subscribe(1, at: 0)
        #expect(seat.admits(2, at: 1) && seat.deadline == 10)
        let expired = seat.expire(at: 10)
        #expect(expired && seat.isOpen)
    }

    @Test func failureRefusalAndUnsubscribeFreeTheSeat() {
        var released = handshaking()
        released.release()
        var gone = handshaking()
        gone.finishHandshake()
        gone.clear()
        #expect(released.admits(2, at: 2) && released.isOpen)
        #expect(gone.admits(2, at: 2) && gone.isOpen)
    }
}
