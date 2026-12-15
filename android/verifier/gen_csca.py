"""Generates Chile's CSCA list from the German CSCA Master List (BSI).

    curl -sLo GermanMasterList.zip "https://bsi.bund.de/SharedDocs/Downloads/DE/BSI/ElekAusweise/CSCA/GermanMasterList.zip?__blob=publicationFile"
    unzip GermanMasterList.zip
    python3 -I gen_csca.py DE_ML_<date>.ml > src/main/kotlin/cl/zkage/verifier/ChileCsca.kt
    python3 -I gen_csca.py DE_ML_<date>.ml --rust > ../../prover/verifier/src/chile_csca.rs
    python3 -I gen_csca.py DE_ML_<date>.ml --ts > ../../packages/verifier/src/csca.ts

Needs the `cryptography` package. The master list's own CMS signature is not checked here:
trust comes from the chain instead. Every Chilean key after the oldest must come with a link
certificate signed by the key before it, so a new key is only accepted if a key the project
already trusts signed it; otherwise the script stops. Compare the oldest key with the
previous list by hand (decision 0012).
"""
import hashlib
import sys
import warnings
from pathlib import Path

from cryptography import x509
from cryptography.hazmat.primitives import serialization
from cryptography.hazmat.primitives.asymmetric import rsa
from cryptography.utils import CryptographyDeprecationWarning

# Other countries' certificates break RFC 5280 in ways cryptography only warns about.
warnings.filterwarnings("ignore", category=CryptographyDeprecationWarning)

MAX_FILE_BYTES = 16 * 1024 * 1024
MAX_DER_CHILDREN = 4096

base = Path.cwd().resolve()
target = (base / sys.argv[1]).resolve()
if not target.is_relative_to(base) or not target.is_file():
    raise SystemExit(f"input file must be inside {base}: {sys.argv[1]}")
if target.stat().st_size > MAX_FILE_BYTES:
    raise SystemExit(f"input file exceeds {MAX_FILE_BYTES} bytes: {sys.argv[1]}")
mode = (sys.argv[2:] or ["--kotlin"])[0]
raw = target.read_bytes()


def tlv(data, i, limit=None):
    """Tag, start of the value and its end, for the DER element at i."""
    end_limit = len(data) if limit is None else min(limit, len(data))
    if i < 0 or i + 2 > end_limit:
        raise ValueError("truncated DER header")
    start = i
    tag, size = data[i], data[i + 1]
    i += 2
    if size & 0x80:
        n = size & 0x7F
        if n == 0 or n > 4 or i + n > end_limit:
            raise ValueError("invalid DER length")
        size = int.from_bytes(data[i:i + n], "big")
        i += n
    stop = i + size
    if stop <= start or stop > end_limit:
        raise ValueError("DER element out of bounds")
    return tag, i, stop


def children(data, start, end):
    limit = min(end, len(data))
    for _ in range(MAX_DER_CHILDREN):
        if start >= limit:
            return
        tag, value, stop = tlv(data, start, limit)
        yield tag, start, value, stop
        start = stop
    raise ValueError(f"DER container exceeds {MAX_DER_CHILDREN} elements")


def master_list_certs(cms):
    """The certificates of a CscaMasterList inside a CMS SignedData (ICAO Doc 9303-12)."""
    _, value, end = tlv(cms, 0)  # ContentInfo
    (_, _, _, _), (_, _, sd, _) = list(children(cms, value, end))[:2]  # contentType, [0]
    _, sd_value, sd_stop = tlv(cms, sd)  # SignedData
    encap = list(children(cms, sd_value, sd_stop))[2]  # version, digestAlgorithms, encapContentInfo
    _, explicit = list(children(cms, encap[2], encap[3]))[1][1:3]  # eContentType, [0]
    _, octets, _ = tlv(cms, explicit)
    _, ml, ml_end = tlv(cms, octets)  # CscaMasterList ::= SEQUENCE { version, certList }
    cert_set = list(children(cms, ml, ml_end))[1]
    for _, start, _, stop in children(cms, cert_set[2], cert_set[3]):
        try:
            yield x509.load_der_x509_certificate(cms[start:stop])
        except ValueError:
            pass  # a few other countries' certificates do not parse; Chile's do


def spki(cert):
    return cert.public_key().public_bytes(serialization.Encoding.DER, serialization.PublicFormat.SubjectPublicKeyInfo)


def signed_by(cert, issuer):
    try:
        cert.verify_directly_issued_by(issuer)
        return True
    except Exception:
        return False


def signs_until(cert):
    try:
        period = cert.extensions.get_extension_for_oid(x509.ObjectIdentifier("2.5.29.16")).value
    except x509.ExtensionNotFound:
        return None
    return period.not_after.date().isoformat() if period.not_after else None


chilean = [c for c in master_list_certs(raw) if c.subject.get_attributes_for_oid(x509.NameOID.COUNTRY_NAME)[0].value == "CL"]
# Chile names every CSCA the same, so self-signed means "signed by its own key", not issuer == subject.
roots = {}
for c in chilean:
    if signed_by(c, c):
        roots.setdefault(spki(c), c)
keys = sorted(roots.values(), key=lambda c: c.not_valid_before_utc)
if not keys:
    raise SystemExit("no Chilean CSCA in this master list")
for older, newer in zip(keys, keys[1:]):
    if not any(spki(c) == spki(newer) and signed_by(c, older) for c in chilean):
        raise SystemExit(f"no link certificate from {older.not_valid_before_utc.date()} to {newer.not_valid_before_utc.date()}: not trusted")

rows = []
for c in keys:
    key = c.public_key()
    assert isinstance(key, rsa.RSAPublicKey)
    numbers = key.public_numbers()
    rows.append({
        "label": f"CHL {c.not_valid_before_utc.year} RSA{key.key_size}",
        "from": c.not_valid_before_utc.date().isoformat(),
        "until": c.not_valid_after_utc.date().isoformat(),
        "signs_until": signs_until(c),
        "modulus": f"{numbers.n:x}",
        "exponent": numbers.e,
        "sha256": hashlib.sha256(spki(c)).hexdigest(),
    })
source = f"German CSCA Master List {target.name}, sha256 {hashlib.sha256(raw).hexdigest()}"

if mode == "--rust":
    out = [
        "// Generated by android/verifier/gen_csca.py --rust. Do not edit by hand.",
        f"// Source: {source}",
        "",
        "/// Chile's CSCAs, oldest first: label and SHA-256 of the DER SubjectPublicKeyInfo.",
        "pub const CHILE_CSCAS: &[(&str, [u8; 32])] = &[",
    ]
    for r in rows:
        digest = bytes.fromhex(r["sha256"])
        out.append(f'    ("{r["label"]}", [{", ".join(f"0x{b:02x}" for b in digest)}]),')
    out += ["];", ""]
elif mode == "--ts":
    out = [
        "// Generated by android/verifier/gen_csca.py --ts. Do not edit by hand.",
        f"// Source: {source}",
        "// As in prover/verifier/src/chile_csca.rs, which the WebAssembly module trusts. Here only",
        "// to name the CSCA in results; a test checks both lists match.",
        "",
        "/** A country signing CA: a readable label and the SHA-256 of its DER SubjectPublicKeyInfo. */",
        "export interface Csca {",
        "  label: string",
        "  sha256: string",
        "}",
        "",
        "/** Chile's CSCAs, oldest first. */",
        "export const CHILE_CSCAS: readonly Csca[] = [",
    ]
    for r in rows:
        out.append(f"  {{ label: '{r['label']}', sha256: '{r['sha256']}' }},")
    out += ["]", ""]
elif mode == "--kotlin":
    out = [
        "// Generated by gen_csca.py. Do not edit by hand.",
        f"// Source: {source}",
        "package cl.zkage.verifier",
        "",
        "import java.math.BigInteger",
        "",
        "/** Chile's country signing CA public keys (RSA), oldest first. */",
        "object ChileCsca {",
        "    val keys: List<CscaKey> = listOf(",
    ]
    for r in rows:
        signs = f'"{r["signs_until"]}"' if r["signs_until"] else "null"
        out += [
            "        CscaKey(",
            f'            label = "{r["label"]}",',
            f'            validFrom = "{r["from"]}",',
            f'            validUntil = "{r["until"]}",',
            f"            signsUntil = {signs},",
            f'            modulus = BigInteger("{r["modulus"]}", 16),',
            f"            exponent = BigInteger.valueOf({r['exponent']}),",
            "        ),",
        ]
    out += ["    )", "}", ""]
else:
    raise SystemExit(f"unknown mode {mode}: use --kotlin, --rust or --ts")
sys.stdout.buffer.write("\n".join(out).encode())
