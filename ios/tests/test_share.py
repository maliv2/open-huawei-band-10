"""Exercise the home relay with synthetic frames and files. No network sockets."""
import plistlib
import zipfile
from io import BytesIO
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest import TestCase, mock

from ios import share


class RelayTests(TestCase):
    def test_forwards_only_one_complete_frame(self):
        data = (28).to_bytes(4, "big") + bytes(28)
        source = BytesIO(data + b"next")
        target = mock.Mock()
        share.Share.forward_frame(source, target)
        self.assertEqual(b"".join(call.args[0] for call in target.sendall.call_args_list), data)
        self.assertEqual(source.read(), b"next")

    def test_rejects_invalid_lengths_and_truncation(self):
        for data in [b"", bytes(3), (28).to_bytes(4, "big") + bytes(27),
                     (27).to_bytes(4, "big"), (16 * 1024 * 1024 + 1).to_bytes(4, "big")]:
            with self.assertRaises(ValueError):
                share.Share.forward_frame(BytesIO(data), mock.Mock())

    def test_versioned_ipa_precedes_beta_and_uses_numeric_order(self):
        with TemporaryDirectory() as tmp, mock.patch.object(share, "TARGET", Path(tmp)):
            target = Path(tmp)
            (target / "BandRoute-Beta99-unsigned.ipa").write_bytes(b"legacy")
            (target / "BandRoute-v0.9.0-unsigned.ipa").write_bytes(b"older")
            (target / "OpenBand10-v1.0.0-unsigned.ipa.part").write_bytes(b"partial")
            (target / "BandRoute-v0.10.0-unsigned.ipa").write_bytes(b"old name")
            package = target / "OpenBand10-v0.10.0-unsigned.ipa"
            with zipfile.ZipFile(package, "w") as ipa:
                info = {"CFBundleVersion": "56", "CFBundleShortVersionString": "0.10.0"}
                ipa.writestr("Payload/OpenBand10.app/Info.plist", plistlib.dumps(info))
            self.assertEqual(share.latest_package(), (package, "0.10.0", "56"))
            client = mock.Mock(client_address=("10.0.0.2", 1234), path="/OpenBand10.ipa",
                               headers={})
            share.Share.serve(client, False)
            client.send_header.assert_any_call("Content-Disposition", f'attachment; filename="{package.name}"')
            package.rename(target / "BandRoute-v0.11.0-unsigned.ipa")
            with self.assertRaises(ValueError):
                share.latest_package()

    def test_serves_only_completed_regular_packages_on_lan(self):
        with TemporaryDirectory() as tmp, mock.patch.object(share, "TARGET", Path(tmp)):
            target = Path(tmp)
            package = target / "BandRoute-Beta10-unsigned.ipa"
            package.write_bytes(b"fixture")
            (target / "BandRoute-Beta9-unsigned.ipa").write_bytes(b"older")
            (target / "BandRoute-Beta11-unsigned.ipa").symlink_to(package)
            (target / "BandRoute-Beta12-unsigned.ipa.part").write_bytes(b"partial")
            client = mock.Mock(client_address=("172.16.0.2", 1234), path="/BandRoute.ipa",
                               headers={"Range": "bytes=1-3"}, wfile=BytesIO())
            share.Share.serve(client, True)
            client.send_response.assert_called_once_with(206)
            client.send_header.assert_any_call("X-BandRoute-Build", "10")
            self.assertEqual(client.wfile.getvalue(), b"ixt")
            client.headers = {"Range": "bytes=50-"}
            share.Share.serve(client, True)
            client.send_error.assert_called_with(416)
            client.path = "/../private"
            share.Share.serve(client, True)
            client.send_error.assert_called_with(404)
            client.client_address = ("203.0.113.1", 1234)
            share.Share.serve(client, True)
            client.send_error.assert_called_with(403)
            self.assertTrue(share.is_private_ipv4("10.0.0.2"))
            self.assertTrue(share.is_private_ipv4("172.20.10.3"))
            self.assertTrue(share.is_private_ipv4("192.168.0.2"))
            self.assertFalse(share.is_private_ipv4("127.0.0.1"))
            self.assertFalse(share.is_private_ipv4("203.0.113.1"))
