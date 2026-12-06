"""Verify the measured and replayed implementations against the published archive."""
import hashlib
from io import BytesIO
import json
from pathlib import Path
from zipfile import ZipFile


def main():
    root = Path(__file__).resolve().parent
    expected = json.loads((root / "identities.json").read_text())
    data = (root / "evidence.zip").read_bytes()
    if hashlib.sha256(data).hexdigest() != expected["archive_sha256"]:
        raise ValueError("Historical archive digest changed")
    with ZipFile(BytesIO(data)) as archive:
        study = json.loads(archive.read("handover/primary.json"))
        replay = json.loads(archive.read("projection-final-manifest.json"))
    if set(study["artefacts"]) != {"P", "V"}:
        raise ValueError("Expected both measured dossiers")
    for name, dossier in study["artefacts"].items():
        for key in ("tracked_revision", "server_sha256", "source_sha256"):
            if dossier["candidate"][key] != expected["measured"][key]:
                raise ValueError(f"Measured {name} {key} differs from the manifest")
    for key in ("revisions", "binaries_sha256", "candidate_production_file_sha256"):
        if replay[key] != expected["replay"][key]:
            raise ValueError(f"Replayed {key} differs from the manifest")
    print("Archive, measured candidate and replay identities match.")


if __name__ == "__main__":
    main()
