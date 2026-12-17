"""Exercise the home relay with synthetic frames and files. No network sockets."""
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

    def test_serves_only_completed_regular_packages_on_lan(self):
        with TemporaryDirectory() as tmp, mock.patch.object(share, "TARGET", Path(tmp)):
            target = Path(tmp)
            package = target / "BandRoute-Beta10-unsigned.ipa"
            package.write_bytes(b"fixture")
            (target / "BandRoute-Beta9-unsigned.ipa").write_bytes(b"older")
            (target / "BandRoute-Beta11-unsigned.ipa").symlink_to(package)
            (target / "BandRoute-Beta12-unsigned.ipa.part").write_bytes(b"partial")
            client = mock.Mock(client_address=("192.168.1.2", 1234), path="/BandRoute.ipa",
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
