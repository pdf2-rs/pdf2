"""Generate the lossless enumerated-CMYK JPX used by header-only regressions."""

from pathlib import Path
import hashlib
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
OUTPUT = ROOT / "crates/pdf2-render/tests/fixtures/cmyk-header.jp2"
SAMPLES = bytes([26, 51, 76, 102])


def make_cmyk_header_jpx():
    """Write one lossless 1×1 four-component JP2 with no colour transform."""
    with tempfile.TemporaryDirectory() as directory:
        raw = Path(directory) / "cmyk.raw"
        raw.write_bytes(SAMPLES)
        subprocess.run(
            [
                "opj_compress",
                "-i",
                str(raw),
                "-o",
                str(OUTPUT),
                "-F",
                "1,1,4,8,u",
                "-mct",
                "0",
                "-n",
                "1",
                "-r",
                "1",
            ],
            check=True,
        )

    payload = bytearray(OUTPUT.read_bytes())
    colr = payload.find(b"colr")
    if colr < 4 or payload[colr + 4] != 1:
        raise RuntimeError("expected an enumerated JP2 colour-specification box")
    if b"cdef" in payload:
        raise RuntimeError("unexpected JP2 channel-definition/opacity metadata")
    # EnumeratedCS 12 is CMYK. OpenJPEG writes sYCC (18) for this raw input,
    # which readers interpret as RGB plus an alpha channel.
    payload[colr + 7 : colr + 11] = (12).to_bytes(4, "big")
    OUTPUT.write_bytes(payload)

    print(f"{OUTPUT}: {len(payload)} bytes, sha256={hashlib.sha256(payload).hexdigest()}")


if __name__ == "__main__":
    make_cmyk_header_jpx()
