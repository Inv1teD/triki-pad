import CryptoKit

enum Auth {
    static let header: UInt8 = 0x24
    static let challengeSize = 16
    static let replySize = 97

    static func message(challenge: [UInt8]) -> [UInt8] {
        Array("triki-pad-v1".utf8) + challenge
    }

    static func reply(publicKey: [UInt8], signature: [UInt8]) -> [UInt8] {
        [header] + publicKey + signature
    }

    static func code(publicKey: [UInt8], challenge: [UInt8]) -> String {
        let digest = SHA256.hash(data: publicKey + challenge)
        let number = digest.prefix(4).reduce(UInt32(0)) { $0 << 8 | UInt32($1) }
        let digits = String(number % 1_000_000)
        let padded = String(repeating: "0", count: 6 - digits.count) + digits
        return "\(padded.prefix(3)) \(padded.suffix(3))"
    }
}
