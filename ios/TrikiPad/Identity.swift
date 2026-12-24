import CryptoKit
import Foundation
import Security

struct Identity {
    private let key: Curve25519.Signing.PrivateKey

    var publicKey: [UInt8] { Array(key.publicKey.rawRepresentation) }

    func reply(to challenge: [UInt8]) -> [UInt8]? {
        guard let signature = try? key.signature(for: Auth.message(challenge: challenge)) else { return nil }
        return Auth.reply(publicKey: publicKey, signature: Array(signature))
    }

    static func load(service: String = "app.trikipad.phone.identity") -> Identity {
        var query: [CFString: Any] = [
            kSecClass: kSecClassGenericPassword,
            kSecAttrService: service,
            kSecAttrAccount: "signing-key",
            kSecAttrSynchronizable: false,
        ]
        var found: CFTypeRef?
        let status = SecItemCopyMatching(query.merging([kSecReturnData: true]) { $1 } as CFDictionary, &found)
        if status == errSecSuccess, let data = found as? Data,
           let key = try? Curve25519.Signing.PrivateKey(rawRepresentation: data) {
            return Identity(key: key)
        }
        let key = Curve25519.Signing.PrivateKey()
        // Only a missing or unreadable item is replaced; a locked Keychain keeps the approved key.
        if status == errSecSuccess { SecItemDelete(query as CFDictionary) }
        if status == errSecSuccess || status == errSecItemNotFound {
            query[kSecValueData] = key.rawRepresentation
            query[kSecAttrAccessible] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
            SecItemAdd(query as CFDictionary, nil)
        }
        return Identity(key: key)
    }
}
