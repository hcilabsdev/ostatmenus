#!/usr/bin/env python3
"""
Create & import a macOS 'Developer ID Application' certificate 100% via CLI
using an App Store Connect API Key (Admin role) — zero Xcode GUI required.

Usage:
  python3 scripts/create_developer_id_cert.py \
      --key ~/.appstoreconnect/private_keys/AuthKey_XXXXXXXXXX.p8 \
      --key-id XXXXXXXXXX \
      --issuer 00000000-0000-0000-0000-000000000000
"""

import argparse
import base64
import json
import os
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request
from pathlib import Path


def b64url(data: bytes) -> str:
    return base64.urlsafe_b64encode(data).rstrip(b"=").decode("ascii")


def der_ecdsa_sig_to_raw_r_s(der: bytes) -> bytes:
    """Convert ASN.1 DER ECDSA signature (SEQUENCE { INTEGER r, INTEGER s }) to 64-byte raw R||S."""
    if der[0] != 0x30:
        raise ValueError("Unexpected DER sequence header")
    idx = 2 if der[1] < 0x80 else 2 + (der[1] & 0x7F)

    def read_int(pos: int):
        if der[pos] != 0x02:
            raise ValueError("Expected DER INTEGER")
        length = der[pos + 1]
        val = der[pos + 2 : pos + 2 + length]
        val = val.lstrip(b"\x00")
        if len(val) > 32:
            raise ValueError("ECDSA integer > 32 bytes")
        return val.rjust(32, b"\x00"), pos + 2 + length

    r, idx = read_int(idx)
    s, _ = read_int(idx)
    return r + s


def make_asc_jwt(key_path: Path, key_id: str, issuer_id: str) -> str:
    now = int(time.time())
    header = {"alg": "ES256", "kid": key_id, "typ": "JWT"}
    payload = {
        "iss": issuer_id,
        "iat": now,
        "exp": now + 600,
        "aud": "appstoreconnect-v1",
    }
    signing_input = f"{b64url(json.dumps(header, separators=(',', ':')).encode())}.{b64url(json.dumps(payload, separators=(',', ':')).encode())}".encode()
    der_sig = subprocess.check_output(
        ["openssl", "dgst", "-sha256", "-sign", str(key_path)],
        input=signing_input,
    )
    raw_sig = der_ecdsa_sig_to_raw_r_s(der_sig)
    return f"{signing_input.decode()}.{b64url(raw_sig)}"


def asc_request(method: str, path: str, token: str, body: dict | None = None) -> dict:
    url = f"https://api.appstoreconnect.apple.com{path}"
    data = json.dumps(body).encode() if body is not None else None
    req = urllib.request.Request(
        url,
        data=data,
        method=method,
        headers={
            "Authorization": f"Bearer {token}",
            "Content-Type": "application/json",
            "Accept": "application/json",
        },
    )
    try:
        with urllib.request.urlopen(req, timeout=30) as resp:
            return json.loads(resp.read().decode())
    except urllib.error.HTTPError as e:
        detail = e.read().decode(errors="replace")
        raise RuntimeError(f"App Store Connect API {method} {path} failed ({e.code}): {detail}") from e


def main() -> int:
    ap = argparse.ArgumentParser(description="Provision macOS Developer ID Application cert via CLI")
    ap.add_argument("--key", required=True, help="Path to AuthKey_<KEY_ID>.p8")
    ap.add_argument("--key-id", required=True, help="App Store Connect API Key ID")
    ap.add_argument("--issuer", required=True, help="App Store Connect Issuer ID (UUID)")
    ap.add_argument("--cn", default="OpenStatMenus Developer ID", help="CSR Common Name")
    ap.add_argument("--check", action="store_true", help="List existing Developer ID certs only")
    ap.add_argument("--out-dir", default=os.path.expanduser("~/.config/ostatmenus/apple-certs"))
    args = ap.parse_args()

    key_path = Path(os.path.expanduser(args.key))
    if not key_path.is_file():
        print(f"Error: API key file not found: {key_path}", file=sys.stderr)
        return 1

    token = make_asc_jwt(key_path, args.key_id, args.issuer)

    existing = asc_request(
        "GET",
        "/v1/certificates?filter[certificateType]=DEVELOPER_ID_APPLICATION",
        token,
    )
    certs = existing.get("data", [])
    print(f"Found {len(certs)} existing DEVELOPER_ID_APPLICATION certificate(s) on account:")
    for c in certs:
        attrs = c.get("attributes", {})
        print(f"  - id={c['id']} name={attrs.get('name')} serial={attrs.get('serialNumber')} exp={attrs.get('expirationDate')}")

    if args.check:
        return 0

    out_dir = Path(args.out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)
    os.chmod(out_dir, 0o700)

    priv_key = out_dir / "developer_id_application.key"
    csr_path = out_dir / "developer_id_application.csr"
    cer_path = out_dir / "developer_id_application.cer"

    subprocess.run(
        ["openssl", "genrsa", "-out", str(priv_key), "2048"],
        check=True,
    )
    os.chmod(priv_key, 0o600)

    subprocess.run(
        ["openssl", "req", "-new", "-key", str(priv_key), "-out", str(csr_path), "-subj", f"/CN={args.cn}"],
        check=True,
    )
    csr_pem = csr_path.read_text()

    resp = asc_request(
        "POST",
        "/v1/certificates",
        token,
        {
            "data": {
                "type": "certificates",
                "attributes": {
                    "certificateType": "DEVELOPER_ID_APPLICATION",
                    "csrContent": csr_pem,
                },
            }
        },
    )
    cer_b64 = resp["data"]["attributes"]["certificateContent"]
    cer_path.write_bytes(base64.b64decode(cer_b64))
    os.chmod(cer_path, 0o600)
    print(f"Issued Developer ID Application certificate -> {cer_path}")

    # Convert Apple DER .cer -> PEM, then wrap key + cert into PKCS#12 for keychain import
    pem_cer = out_dir / "developer_id_application.pem"
    subprocess.run(["openssl", "x509", "-inform", "DER", "-in", str(cer_path), "-out", str(pem_cer)], check=True)
    os.chmod(pem_cer, 0o600)

    keychain = os.path.expanduser("~/Library/Keychains/login.keychain-db")
    with tempfile.NamedTemporaryFile(suffix=".p12", delete=False) as tf:
        p12_path = Path(tf.name)
    try:
        base_cmd = [
            "openssl", "pkcs12", "-export",
            "-inkey", str(priv_key),
            "-in", str(pem_cer),
            "-out", str(p12_path),
            "-passout", "pass:temp-import",
        ]
        # OpenSSL 3 needs -legacy for macOS security import; LibreSSL does not accept -legacy
        r = subprocess.run(base_cmd + ["-legacy"], capture_output=True)
        if r.returncode != 0:
            subprocess.run(base_cmd, check=True)
        subprocess.run(
            [
                "security", "import", str(p12_path),
                "-k", keychain,
                "-P", "temp-import",
                "-T", "/usr/bin/codesign",
                "-T", "/usr/bin/security",
            ],
            check=True,
        )
    finally:
        p12_path.unlink(missing_ok=True)

    print("\nInstalled identities:")
    subprocess.run(["security", "find-identity", "-v", "-p", "codesigning"], check=False)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
