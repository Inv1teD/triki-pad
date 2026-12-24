import CryptoKit
import Foundation
import Security
import Testing
@testable import TrikiPad

private let publicKey = (0x00...0x1f).map { UInt8($0) }
private let challenge = (0xa0...0xaf).map { UInt8($0) }

struct AuthTests {
    @Test func sharedCodeVector() {
        #expect(Auth.code(publicKey: publicKey, challenge: challenge) == "540 581")
    }

    @Test func layout() {
        let reply = Auth.reply(publicKey: publicKey, signature: Array(repeating: 7, count: 64))
        #expect(reply.count == Auth.replySize)
        #expect(reply[0] == 0x24 && reply[1] == 0 && reply[32] == 0x1f && reply[33] == 7)
        #expect(Auth.message(challenge: challenge) == Array("triki-pad-v1".utf8) + challenge)
    }

    @Test func commands() {
        #expect(Command([0x22] + challenge) == .challenge(challenge))
        #expect(Command([0x22] + challenge.dropLast()) == nil)
        #expect(Command([0x22] + challenge + [0]) == nil)
        #expect(Command([0x25, 0x01]) == .showCode)
        #expect(Command([0x25, 0x00]) == .hideCode)
    }

    @Test func replyIsSignedByTheStoredKey() throws {
        let service = "app.trikipad.phone.tests.\(UUID().uuidString)"
        defer { SecItemDelete([kSecClass: kSecClassGenericPassword, kSecAttrService: service] as CFDictionary) }
        let identity = Identity.load(service: service)
        #expect(Identity.load(service: service).publicKey == identity.publicKey)
        let reply = try #require(identity.reply(to: challenge))
        let key = try Curve25519.Signing.PublicKey(rawRepresentation: Data(reply[1..<33]))
        #expect(key.isValidSignature(Data(reply[33...]), for: Data(Auth.message(challenge: challenge))))
    }

    @Test func queueNeverMergesOrDropsTheReply() {
        var queue = PacketQueue(capacity: 2)
        // Byte 1 of a reply is key material and may look like a move.
        let reply = Auth.reply(publicKey: Array(repeating: 1, count: 32), signature: Array(repeating: 0, count: 64))
        queue.append(reply)
        queue.append(reply)
        for _ in 0..<100 { queue.append(TouchPacket.make(TouchPacket.button, time: 0)) }
        for _ in 0..<10 { queue.append(Packet.encode(Frame(gyro: .zero, accel: .zero), down: false)) }
        #expect(queue.touches.filter { $0 == reply }.count == 2)
        #expect(queue.batch(maxLength: 96).bytes.isEmpty)
        #expect(queue.batch(maxLength: 182).bytes.prefix(97).elementsEqual(reply))
    }
}
