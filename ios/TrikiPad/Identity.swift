import CryptoKit
import Foundation
import Security

private func item(_ service: String, account: String) -> [CFString: Any] {
    [
        kSecClass: kSecClassGenericPassword,
        kSecAttrService: service,
        kSecAttrAccount: account,
        kSecAttrSynchronizable: false,
    ]
}

struct Identity {
    let key: Curve25519.Signing.PrivateKey

    static func load(service: String = "app.trikipad.phone.identity") -> Identity {
        var query = item(service, account: "signing-key")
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

struct TrustStore {
    var service = "app.trikipad.phone.computers"
    private var remembered: Set<[UInt8]> = []

    init(service: String = "app.trikipad.phone.computers") {
        self.service = service
    }

    func contains(_ computer: [UInt8]) -> Bool {
        remembered.contains(computer)
            || SecItemCopyMatching(query(computer) as CFDictionary, nil) == errSecSuccess
    }

    mutating func add(_ computer: [UInt8]) {
        remembered.insert(computer)
        var query = query(computer)
        query[kSecValueData] = Data(computer)
        query[kSecAttrAccessible] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
        SecItemAdd(query as CFDictionary, nil)
    }

    mutating func remove(_ computer: [UInt8]) {
        remembered.remove(computer)
        SecItemDelete(query(computer) as CFDictionary)
    }

    private func query(_ computer: [UInt8]) -> [CFString: Any] {
        item(service, account: Data(computer).base64EncodedString())
    }
}
