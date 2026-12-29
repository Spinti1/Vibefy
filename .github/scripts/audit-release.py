"""Check public package coordinates only. No project files or tokens leave CI."""
import ast
import json
import re
import time
import tomllib
import urllib.request
from pathlib import Path

root = Path(__file__).resolve().parents[2]
web = root / "web"
# Review exceptions on every run. Only maintenance notices are accepted for
# the Linux desktop stack. Any new advisory on these packages still fails CI.
maintenance = {"zbus_names": "RUSTSEC-2026-0371", "zvariant": "RUSTSEC-2026-0370",
               "zvariant_derive": "RUSTSEC-2026-0372"}


def packages():
    for pkg in tomllib.loads((root / "Cargo.lock").read_text())["package"]:
        if pkg.get("source") == "registry+https://github.com/rust-lang/crates.io-index":
            yield "crates.io", pkg["name"], pkg["version"]
    pins = (web / "requirements.lock").read_text()
    if pins.splitlines() != (web / "requirements.txt").read_text().splitlines():
        raise ValueError("Check both Python dependency manifests")
    for line in pins.splitlines():
        if line.strip() and not line.startswith("#"):
            name, version = line.split("==")
            yield "PyPI", name, version
    gradle = (root / "mobile/android/app/build.gradle").read_text()
    deps = re.findall(r'^\s*(?:implementation|coreLibraryDesugaring|testImplementation)[ (]+"([\w.-]+:[\w.-]+):([\w.+-]+)"', gradle, re.M)
    if len(deps) < 6:
        raise ValueError("Review Android dependency parsing")
    for name, version in deps:
        yield "Maven", name, version


def check_pillow():
    # The affected ImageMath API isn't required for covers. Keep this explicit
    # until an upstream fix ships. Scan production modules, including subpackages.
    for path in web.rglob("*.py"):
        if any(part.startswith(".") or part == "tests" for part in path.relative_to(web).parts):
            continue
        tree = ast.parse(path.read_text(encoding="utf-8-sig"))
        for node in ast.walk(tree):
            if isinstance(node, ast.ImportFrom) and (node.module or "").split(".")[0] == "PIL":
                if node.module != "PIL" or any(n.name not in {"Image", "ImageOps"} for n in node.names):
                    raise ValueError(f"Review Pillow usage in {path.name}")
            if isinstance(node, ast.Import) and any(n.name.split(".")[0] == "PIL" for n in node.names):
                raise ValueError(f"Review Pillow usage in {path.name}")


def query(chunk):
    payload = {"queries": [{"package": {"name": n, "ecosystem": e}, "version": v} for e,n,v in chunk]}
    request = urllib.request.Request("https://api.osv.dev/v1/querybatch", json.dumps(payload).encode(),
                                     {"Content-Type": "application/json"})
    for attempt in range(3):
        try:
            with urllib.request.urlopen(request, timeout=30) as response:
                return json.load(response)["results"]
        except OSError:
            if attempt == 2:
                raise
            time.sleep(2**attempt)


if __name__ == "__main__":
    check_pillow()
    inventory = sorted(set(packages()))
    failed = reviewed = 0
    for start in range(0, len(inventory), 200):
        batch = inventory[start:start+200]
        for (_, name, version), result in zip(batch, query(batch), strict=True):
            for notice in result.get("vulns", []):
                key = notice["id"]
                if key == maintenance.get(name):
                    status = "Maintenance"
                elif (name,version,key) == ("Pillow","13.0.0","GHSA-rr9w-vmjp-9cg9"):
                    status = "Review upstream fix, ImageMath unused"
                else:
                    failed += 1
                    status = "BLOCK"
                print(status, name, version, key)
                reviewed += 1
    print(len(inventory), "packages,", reviewed, "notices,", failed, "blocking")
    raise SystemExit(int(bool(failed)))
