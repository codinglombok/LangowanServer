#!/usr/bin/env python3
"""Craft the M1 test archives committed next to this script (testdata/).

- zip-ok.zip              benign two-entry zip (deflate) for install tests
- zip-slip-evil.zip       zip-slip: `..` traversal + absolute path + symlink
- tarslip-evil.tar.gz     tar.gz with `..` traversal + a symlink to /etc/passwd
- tarbz2-sample.tar.bz2   tiny VALID tar.bz2 (extraction must refuse: not supported)

All entries contain harmless text; the archives are only dangerous if an
extractor is naive — which is exactly what the tests verify it is not.
"""
import io
import os
import tarfile
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = HERE  # this script lives inside testdata/ in the repo
os.makedirs(OUT, exist_ok=True)


def write_zip(path, entries, compression=zipfile.ZIP_DEFLATED):
    with zipfile.ZipFile(path, "w", compression=compression) as zf:
        for name, data, mode in entries:
            info = zipfile.ZipInfo(name)
            info.external_attr = mode << 16
            zf.writestr(info, data)
    print("wrote", path, os.path.getsize(path), "bytes")


# benign archive: a file, a "binary", a nested dir
write_zip(
    os.path.join(OUT, "zip-ok.zip"),
    [
        ("hello.txt", "hello from langowanserver testdata\n", 0o644),
        ("bin/", "", 0o755),
        ("bin/tool.sh", "#!/bin/sh\necho tool-ok\n", 0o755),
    ],
)

# zip-slip: parent traversal, absolute path, and a symlink entry to /etc/passwd
write_zip(
    os.path.join(OUT, "zip-slip-evil.zip"),
    [
        ("../../escaped-traversal.txt", "zip-slip traversal payload\n", 0o644),
        ("/tmp/absolute-escape.txt", "zip-slip absolute payload\n", 0o644),
        ("link-to-passwd", "/etc/passwd", 0o120777),
    ],
)

# tar.gz with traversal + symlink
tarslip = os.path.join(OUT, "tarslip-evil.tar.gz")
with tarfile.open(tarslip, "w:gz") as tf:
    data = b"tar-slip traversal payload\n"
    info = tarfile.TarInfo("../../escaped-traversal.txt")
    info.size = len(data)
    info.mode = 0o644
    tf.addfile(info, io.BytesIO(data))
    link = tarfile.TarInfo("link-to-passwd")
    link.type = tarfile.SYMTYPE
    link.linkname = "/etc/passwd"
    link.mode = 0o777
    tf.addfile(link)
print("wrote", tarslip, os.path.getsize(tarslip), "bytes")

# valid tar.bz2 (unsupported archive kind -> explicit error, never silence)
tarbz2 = os.path.join(OUT, "tarbz2-sample.tar.bz2")
with tarfile.open(tarbz2, "w:bz2") as tf:
    data = b"fine payload\n"
    info = tarfile.TarInfo("payload.txt")
    info.size = len(data)
    info.mode = 0o644
    tf.addfile(info, io.BytesIO(data))
print("wrote", tarbz2, os.path.getsize(tarbz2), "bytes")

# sanity: list the malicious members
for name in ("zip-slip-evil.zip", "tarslip-evil.tar.gz"):
    path = os.path.join(OUT, name)
    print(f"-- {name}:")
    if name.endswith(".zip"):
        with zipfile.ZipFile(path) as zf:
            for i in zf.infolist():
                print(f"   {i.filename!r} mode={oct(i.external_attr >> 16)}")
    else:
        with tarfile.open(path) as tf:
            for m in tf.getmembers():
                print(f"   {m.name!r} type={m.type} link={m.linkname!r}")
