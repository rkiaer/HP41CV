"""Confere o pacote Windows antes de disponibilizar seus downloads."""
import hashlib
from pathlib import Path
import re
import struct
import sys
import zipfile


def verify(version):
    if not re.fullmatch(r"\d+\.\d+\.\d+", version):
        raise ValueError("Use uma versão no formato 1.2.3.")
    root = Path(__file__).resolve().parents[1]
    output = root / ".tools" / "releases" / f"v{version}"
    zip_name = f"HP41CV-TI59-v{version}-windows-x64.zip"
    expected = {zip_name, "HP41CV.exe", "TI59.exe", "HP41CV.html", "TI59.html"}
    checksums = {}
    for line in (output / "SHA256SUMS.txt").read_text(encoding="ascii").splitlines():
        digest, name = line.split("  ", 1)
        if name not in expected or name in checksums:
            raise ValueError(f"Arquivo inesperado ou duplicado: {name}")
        actual = hashlib.sha256((output / name).read_bytes()).hexdigest()
        if actual != digest:
            raise ValueError(f"Hash incorreto: {name}")
        checksums[name] = digest
    if set(checksums) != expected:
        raise ValueError("Faltam arquivos em SHA256SUMS.txt.")
    with zipfile.ZipFile(output / zip_name) as archive:
        if archive.testzip() is not None:
            raise ValueError("ZIP corrompido.")
        required = {
            "HP41CV.exe", "TI59.exe", "manual/HP41CV.html", "manual/TI59.html",
            "LICENSE", "NOTICE", "LEIA-ME.txt",
            "examples/programas/quadrado.hp41prog", "examples/programas/quadrado.ti59prog",
            "licencas/hp41-core/LICENSE", "licencas/ti59-core/LICENSE",
            "licencas/ROM-hp41cv.txt", "licencas/ROM-ti59.txt",
        }
        if not required.issubset(archive.namelist()):
            raise ValueError("O ZIP está incompleto.")
        for name in archive.namelist():
            if name.endswith((".settings.json", ".nut.json", ".printer.txt", ".card")):
                raise ValueError(f"Estado pessoal incluído no pacote: {name}")
        for model in ("HP41CV", "TI59"):
            name = f"{model}.exe"
            data = archive.read(name)
            pe = struct.unpack_from("<I", data, 0x3C)[0]
            if data[pe:pe + 4] != b"PE\0\0" or struct.unpack_from("<H", data, pe + 4)[0] != 0x8664:
                raise ValueError(f"Executável Windows x64 inválido: {name}")
            if data != (root / "target" / "release" / name).read_bytes() or data != (output / name).read_bytes():
                raise ValueError(f"Executável diferente da compilação: {name}")
            html = archive.read(f"manual/{model}.html")
            if html != (output / f"{model}.html").read_bytes() or html != (root / "docs" / "manual" / f"{model}.html").read_bytes():
                raise ValueError(f"Manual divergente: {model}")
    print(f"v{version}: hashes, ZIP, executáveis x64, manuais e exemplos conferidos.")


if __name__ == "__main__":
    verify(sys.argv[1])
