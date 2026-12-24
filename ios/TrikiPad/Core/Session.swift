import CryptoKit
import Foundation

struct Session {
    static let frameOverhead = 21
    static let commitHeader: UInt8 = 0x31
    static let minimumUpdateLength = 145

    enum Event: Equatable {
        case send([UInt8])
        case established(computer: [UInt8], code: String)
        case payload([UInt8])
        case outdated
        case failed
    }

    struct Keys {
        var toComputer: SymmetricKey
        var toPhone: SymmetricKey
    }

    private struct Peer {
        var key: Curve25519.Signing.PublicKey
        var ephemeral: [UInt8]
        var secret: SharedSecret
    }

    private enum Step {
        case hello
        case nonce(Peer)
        case signature(Peer, transcript: [UInt8])
        case open(Keys)
        case dead
    }

    private let identity: Curve25519.Signing.PrivateKey
    private let ephemeral: Curve25519.KeyAgreement.PrivateKey
    private let nonce: [UInt8]
    private var step = Step.hello
    private var sent: UInt32 = 0
    private var lowestAccepted: UInt64 = 0

    init(
        identity: Curve25519.Signing.PrivateKey,
        ephemeral: Curve25519.KeyAgreement.PrivateKey = Curve25519.KeyAgreement.PrivateKey(),
        nonce: [UInt8] = (0..<16).map { _ in UInt8.random(in: .min ... .max) }
    ) {
        self.identity = identity
        self.ephemeral = ephemeral
        self.nonce = nonce
    }

    var keys: Keys? {
        if case let .open(keys) = step { keys } else { nil }
    }

    mutating func end() {
        step = .dead
    }

    mutating func receive(_ message: [UInt8]) -> Event? {
        let current = step
        step = .dead
        let publicKey = Array(identity.publicKey.rawRepresentation)
        let ownEphemeral = Array(ephemeral.publicKey.rawRepresentation)
        switch current {
        case .hello:
            if message.first == 0x22 || message.starts(with: [0x20, 0x10]) { return .outdated }
            guard message.count == 66, message.starts(with: [0x30, 0x01]),
                  let computer = try? Curve25519.Signing.PublicKey(rawRepresentation: Data(message[2..<34])),
                  let theirs = try? Curve25519.KeyAgreement.PublicKey(rawRepresentation: Data(message[34...])),
                  let secret = try? ephemeral.sharedSecretFromKeyAgreement(with: theirs),
                  secret.withUnsafeBytes({ $0.contains { $0 != 0 } })
            else { return .failed }
            step = .nonce(Peer(key: computer, ephemeral: Array(message[34...]), secret: secret))
            return .send([Self.commitHeader] + Self.hash("triki-pad-v2 commit", publicKey, ownEphemeral, nonce))
        case let .nonce(peer):
            guard message.count == 17, message[0] == 0x32 else { return .failed }
            let transcript = Self.hash(
                "triki-pad-v2", Array(peer.key.rawRepresentation), peer.ephemeral, Array(message[1...]),
                publicKey, ownEphemeral, nonce)
            guard let signature = try? identity.signature(for: Self.bytes("triki-pad-v2 phone") + transcript)
            else { return .failed }
            step = .signature(peer, transcript: transcript)
            return .send([0x33] + publicKey + ownEphemeral + nonce + Array(signature))
        case let .signature(peer, transcript):
            guard message.count == 65, message[0] == 0x34,
                  peer.key.isValidSignature(
                      Data(message[1...]), for: Data(Self.bytes("triki-pad-v2 computer") + transcript))
            else { return .failed }
            step = .open(Self.keys(secret: peer.secret, transcript: transcript))
            return .established(computer: Array(peer.key.rawRepresentation), code: Self.code(transcript: transcript))
        case let .open(keys):
            guard let (counter, payload) = Self.open(message, key: keys.toPhone), UInt64(counter) >= lowestAccepted
            else { return .failed }
            lowestAccepted = UInt64(counter) + 1
            step = current
            return .payload(payload)
        case .dead:
            return nil
        }
    }

    /// Call only when the frame is about to be sent; resend the same bytes if the link is busy.
    mutating func seal(_ payload: [UInt8]) -> [UInt8]? {
        guard let keys, sent < .max, let frame = Self.frame(payload, counter: sent, key: keys.toComputer)
        else { return nil }
        sent += 1
        return frame
    }

    static func keys(secret: SharedSecret, transcript: [UInt8]) -> Keys {
        let both = secret.hkdfDerivedSymmetricKey(
            using: SHA256.self, salt: Data(transcript), sharedInfo: Data(bytes("triki-pad-v2 keys")),
            outputByteCount: 64
        ).withUnsafeBytes { Array($0) }
        return Keys(toComputer: SymmetricKey(data: both[..<32]), toPhone: SymmetricKey(data: both[32...]))
    }

    static func code(transcript: [UInt8]) -> String {
        let number = hash("triki-pad-v2 code", transcript).prefix(4).reduce(UInt32(0)) { $0 << 8 | UInt32($1) }
        let digits = String(number % 1_000_000)
        let padded = String(repeating: "0", count: 6 - digits.count) + digits
        return "\(padded.prefix(3)) \(padded.suffix(3))"
    }

    static func hash(_ label: String, _ parts: [UInt8]...) -> [UInt8] {
        Array(SHA256.hash(data: parts.reduce(bytes(label), +)))
    }

    static func frame(_ payload: [UInt8], counter: UInt32, key: SymmetricKey) -> [UInt8]? {
        let header = [0x40] + littleEndian(counter)
        guard let nonce = nonce(counter),
              let box = try? ChaChaPoly.seal(Data(payload), using: key, nonce: nonce, authenticating: Data(header))
        else { return nil }
        return header + Array(box.ciphertext) + Array(box.tag)
    }

    static func open(_ frame: [UInt8], key: SymmetricKey) -> (UInt32, [UInt8])? {
        guard frame.count >= frameOverhead, frame[0] == 0x40 else { return nil }
        let counter = frame[1..<5].reversed().reduce(UInt32(0)) { $0 << 8 | UInt32($1) }
        guard let nonce = nonce(counter),
              let box = try? ChaChaPoly.SealedBox(
                  nonce: nonce, ciphertext: Data(frame[5..<(frame.count - 16)]), tag: Data(frame.suffix(16))),
              let payload = try? ChaChaPoly.open(box, using: key, authenticating: Data(frame[0..<5]))
        else { return nil }
        return (counter, Array(payload))
    }

    static func bytes(_ label: String) -> [UInt8] { Array(label.utf8) }

    private static func littleEndian(_ value: UInt32) -> [UInt8] {
        (0..<4).map { UInt8(truncatingIfNeeded: value >> ($0 * 8)) }
    }

    private static func nonce(_ counter: UInt32) -> ChaChaPoly.Nonce? {
        try? ChaChaPoly.Nonce(data: Data([0, 0, 0, 0] + littleEndian(counter) + [0, 0, 0, 0]))
    }
}
