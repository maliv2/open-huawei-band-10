import Combine
import CoreBluetooth
import Foundation

final class PhoneLink: NSObject, ObservableObject, CBCentralManagerDelegate, CBPeripheralDelegate {
    @Published var music = false
    @Published var calls = false
    @Published var busy = false
    @Published var sending = false
    @Published var code: UInt32?
    @Published var status = ""
    private let service = CBUUID(string: "66EA309D-F26D-474F-8045-0A347EF04810")
    private let input = CBUUID(string: "66EA309D-F26D-474F-8045-0A347EF04811")
    private var central: CBCentralManager?
    private var pc: CBPeripheral?
    private var writer: CBCharacteristic?
    private var pin: UInt32 = 0
    private var data = Data()
    private var offset = 0
    private var pending = 0

    func toggle() {
        if busy {
            end("")
            return
        }
        busy = true
        status = label("Looking for BandPC…", "BandPC aranıyor…")
        central = CBCentralManager(delegate: self, queue: .main)
    }

    private func end(_ message: String) {
        central?.stopScan()
        if let pc { central?.cancelPeripheralConnection(pc) }
        pc?.delegate = nil
        central?.delegate = nil
        central = nil
        pc = nil
        writer = nil
        code = nil
        data = Data()
        busy = false
        sending = false
        status = message
    }

    func centralManagerDidUpdateState(_ central: CBCentralManager) {
        guard central === self.central else { return }
        switch central.state {
        case .poweredOn: central.scanForPeripherals(withServices: [service])
        case .unknown, .resetting: break
        default: end(label("Check Bluetooth permission and power.", "Bluetooth iznini ve bağlantıyı kontrol et."))
        }
    }

    func centralManager(
        _ central: CBCentralManager, didDiscover peripheral: CBPeripheral,
        advertisementData: [String: Any], rssi RSSI: NSNumber
    ) {
        guard central === self.central, pc == nil else { return }
        central.stopScan()
        pc = peripheral
        peripheral.delegate = self
        central.connect(peripheral, options: [CBConnectPeripheralOptionRequiresANCS: calls])
    }

    func centralManager(_ central: CBCentralManager, didFailToConnect peripheral: CBPeripheral, error: Error?) {
        if central === self.central {
            end(error?.localizedDescription ?? label("Connection failed", "Bağlantı kurulamadı"))
        }
    }

    func centralManager(
        _ central: CBCentralManager, didDisconnectPeripheral peripheral: CBPeripheral, error: Error?
    ) {
        if central === self.central {
            end(error?.localizedDescription ?? label("Disconnected", "Bağlantı kesildi"))
        }
    }

    func centralManager(_ central: CBCentralManager, didConnect peripheral: CBPeripheral) {
        if central === self.central { peripheral.discoverServices([service]) }
    }

    func peripheral(_ peripheral: CBPeripheral, didDiscoverServices error: Error?) {
        guard let found = peripheral.services?.first(where: { $0.uuid == service }) else {
            end(error?.localizedDescription ?? "BandPC ?")
            return
        }
        peripheral.discoverCharacteristics([input], for: found)
    }

    func peripheral(_ peripheral: CBPeripheral, didDiscoverCharacteristicsFor service: CBService, error: Error?) {
        guard let ch = service.characteristics?.first(where: { $0.uuid == input }) else {
            end(error?.localizedDescription ?? "BandPC ?")
            return
        }
        writer = ch
        pin = UInt32.random(in: 100000...999999)
        status = label("Confirm Bluetooth pairing", "Bluetooth eşleştirmesini onayla")
        let flags: UInt8 = (music ? 1 : 0) | (calls ? 2 : 0)
        peripheral.writeValue(Data([0, flags]) + Packets.bytes(pin), for: ch, type: .withResponse)
    }

    func send(_ file: URL) {
        guard code != nil, !sending else { return }
        do {
            data = try Data(contentsOf: file)
            offset = 0
            sending = true
            sendNext()
        } catch { status = error.localizedDescription }
    }

    private func sendNext() {
        guard let pc, let writer else { return }
        status = "GPS · \(offset / 12) / \(data.count / 12)"
        if offset == data.count {
            sending = false
            data = Data()
            status = label("Transfer complete", "Aktarım tamamlandı")
            return
        }
        guard let packet = Packets.packet(data, offset: offset, mtu: pc.maximumWriteValueLength(for: .withResponse))
        else {
            end(label("Invalid GPS data", "Geçersiz GPS verisi"))
            return
        }
        pending = packet.count - 1
        pc.writeValue(packet, for: writer, type: .withResponse)
    }

    func peripheral(_ peripheral: CBPeripheral, didWriteValueFor characteristic: CBCharacteristic, error: Error?) {
        guard peripheral === pc, characteristic.uuid == input else { return }
        if let error {
            if sending {
                sending = false
                data = Data()
                status = error.localizedDescription
            } else {
                end(error.localizedDescription)
            }
        } else if sending {
            offset += pending
            sendNext()
        } else {
            code = pin
            status = label("PC verification", "PC doğrulaması")
        }
    }
}
