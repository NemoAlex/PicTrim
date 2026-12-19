import base64
import hashlib
import json
import os
from pathlib import Path
import struct
import tempfile
from unittest.mock import patch
import zipfile
import zlib
import unittest

import windows_sign as signing


class SignatureTransferTest(unittest.TestCase):
    def setUp(self):
        pe = bytearray(1025)
        struct.pack_into("<I", pe, 60, 128)
        pe[128:132] = b"PE\0\0"
        pe[152:154] = b"\x0b\x02"
        self.original = bytes(pe)
        self.blob = b"csum" + struct.pack("<IHH", 16, 512, 2) + bytes(8)
        self.signed = signing.attach(self.original, self.blob)

    def test_portable_zip(self):
        tag = "v0.1.8"
        name = "PicTrim-0.1.8-Windows-x64.zip"
        run = dict(head_branch=tag, head_sha="abc", path=".github/workflows/release.yml",
                   event="push", conclusion="success")
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            archive = root / name
            with zipfile.ZipFile(archive, "w") as z:
                z.writestr("PicTrim/PicTrim.exe", self.original)
                z.writestr("PicTrim/vips.dll", b"dependency")
            digest = hashlib.sha256(archive.read_bytes()).hexdigest()
            (root / "SHA256SUMS").write_bytes(f"{digest}  {name}\n".encode())
            with patch.object(signing, "gh", side_effect=[json.dumps(run), "abc", ""]):
                _, files = signing.fetch(42, root)
            data = json.dumps({name: base64.b64encode(self.blob).decode()}).encode()
            payload = base64.b64encode(zlib.compress(data))
            cwd = Path.cwd()
            try:
                os.chdir(root)
                with patch.object(signing, "verify") as verify:
                    signing.publish(files, payload)
                    verify.assert_called_once_with(root / "PicTrim.exe")
                with zipfile.ZipFile(root / "signed" / name) as z:
                    self.assertEqual(z.read("PicTrim/PicTrim.exe"), self.signed)
                    self.assertEqual(z.read("PicTrim/vips.dll"), b"dependency")
            finally:
                os.chdir(cwd)

    def test_alignment_and_round_trip(self):
        self.assertEqual(struct.unpack_from("<II", self.signed, 152 + 144), (1032, 16))
        self.assertEqual(signing.detach(self.original, self.signed), self.blob)

    def test_reject_modified_code(self):
        changed = bytearray(self.signed)
        changed[800] ^= 1
        with self.assertRaises(ValueError):
            signing.detach(self.original, changed)

    def test_reject_existing_signature_and_invalid_tables(self):
        with self.assertRaises(ValueError):
            signing.attach(self.signed, self.blob)
        for blob in (b"", bytes(20), self.blob[:-1]):
            with self.assertRaises(ValueError):
                signing.attach(self.original, blob)


if __name__ == "__main__":
    unittest.main()
