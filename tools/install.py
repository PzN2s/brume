#!/usr/bin/env python3
"""Cross distro installer for brume-glyph."""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import platform
import shlex
import shutil
import subprocess
import sys
import tempfile
from datetime import datetime, timezone
from pathlib import Path

APP = "brume-glyph"
SOURCE_NAME = "brume_glyph.c"


class InstallerError(RuntimeError):
    pass


def info(msg: str) -> None:
    print(f"[info] {msg}", flush=True)


def ok(msg: str) -> None:
    print(f"[ok] {msg}", flush=True)


def warn(msg: str) -> None:
    print(f"[warn] {msg}", file=sys.stderr, flush=True)


def fail(msg: str) -> None:
    print(f"[error] {msg}", file=sys.stderr, flush=True)


def confirm(prompt: str) -> bool:
    try:
        answer = input(f"{prompt} [y/N] ").strip().lower()
    except EOFError:
        print()
        return False
    except KeyboardInterrupt:
        print()
        raise
    return answer in ("y", "yes")


def read_os_release() -> dict[str, str]:
    data: dict[str, str] = {}
    path = Path("/etc/os-release")
    if not path.is_file():
        return data
    try:
        for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
            if "=" not in line or line.startswith("#"):
                continue
            key, value = line.split("=", 1)
            value = value.strip()
            if len(value) >= 2 and value[0] == value[-1] and value[0] in ("'", '"'):
                value = value[1:-1]
            data[key.strip()] = value
    except OSError:
        pass
    return data


def is_nixos() -> bool:
    if Path("/etc/NIXOS").exists():
        return True
    release = read_os_release()
    tokens = (release.get("ID", "") + " " + release.get("ID_LIKE", "")).lower().split()
    return "nixos" in tokens


def nix_available() -> bool:
    return shutil.which("nix-shell") is not None


def privilege_prefix() -> list[str] | None:
    if hasattr(os, "geteuid") and os.geteuid() == 0:
        return []
    if shutil.which("sudo"):
        return ["sudo"]
    if shutil.which("doas"):
        return ["doas"]
    return None


MANAGER_COMMANDS: dict[str, list[list[str]]] = {
    "apt-get": [
        ["apt-get", "update"],
        [
            "apt-get", "install", "-y",
            "build-essential", "pkg-config",
            "libcairo2-dev", "libpango1.0-dev",
        ],
    ],
    "dnf": [
        [
            "dnf", "install", "-y",
            "gcc", "pkgconf-pkg-config",
            "cairo-devel", "pango-devel",
        ],
    ],
    "yum": [
        [
            "yum", "install", "-y",
            "gcc", "pkgconfig",
            "cairo-devel", "pango-devel",
        ],
    ],
    "pacman": [
        [
            "pacman", "-Sy", "--needed", "--noconfirm",
            "base-devel", "cairo", "pango", "pkgconf",
        ],
    ],
    "zypper": [
        [
            "zypper", "--non-interactive", "install",
            "gcc", "pkg-config", "cairo-devel", "pango-devel",
        ],
    ],
    "apk": [
        [
            "apk", "add", "--no-cache",
            "build-base", "pkgconf", "cairo-dev", "pango-dev",
        ],
    ],
    "xbps-install": [
        [
            "xbps-install", "-Sy",
            "base-devel", "pkg-config", "cairo-devel", "pango-devel",
        ],
    ],
    "eopkg": [
        ["eopkg", "install", "-y", "-c", "system.devel"],
        ["eopkg", "install", "-y", "cairo-devel", "pango-devel", "pkg-config"],
    ],
    "emerge": [
        [
            "emerge", "--noreplace",
            "dev-libs/cairo", "dev-libs/pango",
            "dev-util/pkgconf", "sys-devel/gcc",
        ],
    ],
    "pkg": [
        [
            "pkg", "install", "-y",
            "clang", "pkg-config", "cairo", "pango",
        ],
    ],
    "freebsd-pkg": [
        [
            "pkg", "install", "-y",
            "pkgconf", "cairo", "pango",
        ],
    ],
    "pkg_add": [
        ["pkg_add", "pkgconf", "cairo", "pango"],
    ],
    "brew": [
        ["brew", "install", "cairo", "pango", "pkgconf"],
    ],
}

PREFERRED_MANAGERS: dict[str, list[str]] = {
    "debian": ["apt-get"],
    "ubuntu": ["apt-get"],
    "linuxmint": ["apt-get"],
    "pop": ["apt-get"],
    "kali": ["apt-get"],
    "raspbian": ["apt-get"],
    "fedora": ["dnf", "yum"],
    "rhel": ["dnf", "yum"],
    "centos": ["dnf", "yum"],
    "rocky": ["dnf", "yum"],
    "almalinux": ["dnf", "yum"],
    "arch": ["pacman"],
    "manjaro": ["pacman"],
    "endeavouros": ["pacman"],
    "opensuse": ["zypper"],
    "suse": ["zypper"],
    "alpine": ["apk"],
    "void": ["xbps-install"],
    "solus": ["eopkg"],
    "gentoo": ["emerge"],
    "openbsd": ["pkg_add"],
}

FALLBACK_MANAGER_ORDER = [
    "apt-get", "dnf", "yum", "pacman", "zypper",
    "apk", "xbps-install", "eopkg", "emerge", "pkg_add", "brew",
]


def is_termux() -> bool:
    prefix = os.environ.get("PREFIX", "")
    return "com.termux" in prefix or "com.termux" in str(Path.home())


def detect_manager() -> str | None:
    if is_termux() and shutil.which("pkg"):
        return "pkg"
    system = platform.system()
    if system in ("FreeBSD", "DragonFly") and shutil.which("pkg"):
        return "freebsd-pkg"
    if system == "OpenBSD" and shutil.which("pkg_add"):
        return "pkg_add"
    release = read_os_release()
    tokens = (release.get("ID", "") + " " + release.get("ID_LIKE", "")).lower().split()
    for token in tokens:
        for manager in PREFERRED_MANAGERS.get(token, []):
            if shutil.which(manager) and manager in MANAGER_COMMANDS:
                return manager
    for manager in FALLBACK_MANAGER_ORDER:
        if shutil.which(manager):
            return manager
    return None


def direct_toolchain() -> tuple[list[str], str, list[str], list[str]] | None:
    pkg_config = shutil.which("pkg-config") or shutil.which("pkgconf")
    if not pkg_config:
        return None
    try:
        cflags_run = subprocess.run(
            [pkg_config, "--cflags", "pangocairo", "cairo"],
            capture_output=True, text=True, errors="replace",
        )
        libs_run = subprocess.run(
            [pkg_config, "--libs", "pangocairo", "cairo"],
            capture_output=True, text=True, errors="replace",
        )
    except OSError:
        return None
    if cflags_run.returncode != 0 or libs_run.returncode != 0:
        return None
    cc_env = os.environ.get("CC", "").strip()
    if cc_env:
        cc_cmd = shlex.split(cc_env)
        if not cc_cmd or shutil.which(cc_cmd[0]) is None:
            return None
    else:
        found = None
        for candidate in ("cc", "gcc", "clang"):
            if shutil.which(candidate):
                found = candidate
                break
        if not found:
            return None
        cc_cmd = [found]
    return (
        cc_cmd,
        pkg_config,
        shlex.split(cflags_run.stdout),
        shlex.split(libs_run.stdout),
    )


def install_packages(manager: str) -> None:
    # Termux pkg and Homebrew must run as the normal user; everything else
    # (including FreeBSD pkg) needs root or sudo/doas.
    if manager not in ("pkg", "brew"):
        prefix = privilege_prefix()
        if prefix is None:
            raise InstallerError(
                "missing build deps and no sudo or doas found; "
                "run as root or install cairo pango pkg-config and a c compiler"
            )
    else:
        prefix = []
    for command in MANAGER_COMMANDS[manager]:
        full = prefix + command
        info("running: " + " ".join(shlex.quote(part) for part in full))
        try:
            result = subprocess.run(full)
        except OSError as exc:
            raise InstallerError(f"failed to run {manager}: {exc}") from exc
        if result.returncode != 0:
            raise InstallerError(f"package manager command failed with exit code {result.returncode}")


def find_source(explicit: str | None) -> Path:
    if explicit:
        path = Path(explicit).expanduser().resolve()
        if not path.is_file():
            raise InstallerError(f"source file not found: {path}")
        return path
    here = Path(__file__).resolve().parent
    candidates = [
        here / SOURCE_NAME,
        Path.cwd() / SOURCE_NAME,
        Path.cwd() / "tools" / SOURCE_NAME,
        here.parent / "tools" / SOURCE_NAME,
    ]
    for path in candidates:
        if path.is_file():
            return path.resolve()
    raise InstallerError(
        f"{SOURCE_NAME} not found next to installer; run from the repo or pass --source"
    )


def build_direct(
    source: Path,
    output: Path,
    toolchain: tuple[list[str], str, list[str], list[str]],
) -> None:
    cc_cmd, _pkg_config, cflags, libs = toolchain
    cmd = cc_cmd + [
        *cflags,
        "-O2", "-Wall", "-Wextra",
        "-o", str(output), str(source),
        *libs,
    ]
    try:
        result = subprocess.run(cmd, capture_output=True, text=True, errors="replace")
    except OSError as exc:
        raise InstallerError(f"failed to run compiler: {exc}") from exc
    if result.returncode != 0:
        detail = (result.stderr or result.stdout or "").strip()
        raise InstallerError(f"build failed\n{detail}")


def build_with_nix(source: Path, output: Path) -> None:
    nix_shell = shutil.which("nix-shell")
    if not nix_shell:
        raise InstallerError("nix-shell not found")
    inner = (
        "cc -O2 -Wall -Wextra -o "
        + shlex.quote(str(output))
        + " "
        + shlex.quote(str(source))
        + " $(pkg-config --cflags --libs pangocairo cairo)"
    )
    cmd = [
        nix_shell,
        "-p", "cairo", "pango", "pkg-config",
        "--run", inner,
    ]
    try:
        result = subprocess.run(cmd)
    except OSError as exc:
        raise InstallerError(f"failed to run nix-shell: {exc}") from exc
    if result.returncode != 0:
        raise InstallerError(f"nix-shell build failed with exit code {result.returncode}")


def verify_binary(binary: Path) -> None:
    try:
        check = subprocess.run(
            [str(binary), "--check"],
            capture_output=True, text=True, errors="replace", timeout=15,
        )
        if check.returncode != 0 or check.stdout.strip() != "brume-glyph ok":
            raise InstallerError("built binary failed --check")
        w, h = 64, 32
        smoke = subprocess.run(
            [str(binary), str(w), str(h), "#ffffff", "#ffffff", "#ffffff", "ok", "", ""],
            capture_output=True, timeout=15,
        )
    except (OSError, subprocess.SubprocessError) as exc:
        raise InstallerError(f"could not run built binary: {exc}") from exc
    if smoke.returncode != 0:
        raise InstallerError("built binary failed smoke render")
    if len(smoke.stdout) != w * h * 4 or not any(smoke.stdout):
        raise InstallerError("built binary produced invalid output")


def sha256_file(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(65536), b""):
            digest.update(chunk)
    return digest.hexdigest()


def manifest_path() -> Path:
    data_home = os.environ.get("XDG_DATA_HOME")
    base = Path(data_home).expanduser() if data_home else Path.home() / ".local" / "share"
    return base.resolve() / APP / "manifest.json"


def default_bin_dir() -> Path:
    env_dir = os.environ.get("BRUME_GLYPH_BIN_DIR")
    if env_dir:
        return Path(env_dir).expanduser().resolve()
    return (Path.home() / ".local" / "bin").resolve()


def write_manifest(binary: Path, digest: str, source: Path) -> None:
    path = manifest_path()
    path.parent.mkdir(parents=True, exist_ok=True)
    payload = {
        "app": APP,
        "binary": str(binary),
        "sha256": digest,
        "source": str(source),
        "installed_at": datetime.now(timezone.utc).isoformat(),
        "platform": platform.platform(),
    }
    tmp = path.with_suffix(".tmp")
    tmp.write_text(json.dumps(payload, indent=2) + "\n", encoding="utf-8")
    os.replace(tmp, path)


def read_manifest() -> dict:
    path = manifest_path()
    if not path.is_file():
        return {}
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
        return data if isinstance(data, dict) else {}
    except (OSError, ValueError):
        return {}


def do_install(args: argparse.Namespace) -> int:
    try:
        if not args.yes:
            if not confirm("do you want to install brume-glyph?"):
                print("cancelled", flush=True)
                return 0
        source = find_source(args.source)
        bin_dir = Path(args.bin_dir).expanduser().resolve() if args.bin_dir else default_bin_dir()
        target_dir = bin_dir
        target = target_dir / APP

        toolchain = direct_toolchain()
        strategy = "direct"

        if toolchain is None:
            if is_nixos():
                if not nix_available():
                    raise InstallerError("nixos detected but nix-shell is not available")
                strategy = "nix"
                info("using nix-shell for build dependencies")
            else:
                manager = detect_manager()
                if manager:
                    info(f"missing build deps; detected package manager {manager}")
                    install_packages(manager)
                    toolchain = direct_toolchain()
                    if toolchain is None:
                        raise InstallerError(
                            "dependencies still missing after package install; "
                            "install cairo pango pkg-config and a c compiler"
                        )
                elif nix_available():
                    strategy = "nix"
                    info("using nix-shell for build dependencies")
                else:
                    raise InstallerError(
                        "unsupported system or missing build deps; "
                        "install cairo pango pkg-config and a c compiler"
                    )

        with tempfile.TemporaryDirectory(prefix="brume-glyph-build-") as tmp_dir:
            built = Path(tmp_dir) / APP
            if strategy == "direct":
                build_direct(source, built, toolchain)
            else:
                build_with_nix(source, built)
            if not built.is_file():
                raise InstallerError("build did not produce a binary")

            target_dir.mkdir(parents=True, exist_ok=True)
            fd, tmp_name = tempfile.mkstemp(prefix=f".{APP}.", dir=str(target_dir))
            os.close(fd)
            tmp_target = Path(tmp_name)
            try:
                shutil.copy2(built, tmp_target)
                os.chmod(tmp_target, 0o755)
                verify_binary(tmp_target)
                os.replace(tmp_target, target)
            finally:
                if tmp_target.exists():
                    try:
                        tmp_target.unlink()
                    except OSError:
                        pass

            digest = sha256_file(target)
            try:
                write_manifest(target, digest, source)
            except OSError as exc:
                warn(f"could not write manifest: {exc}")
            ok(f"installed {APP} at {target}")
            return 0
    except InstallerError as exc:
        fail(str(exc))
        return 1
    except OSError as exc:
        fail(str(exc))
        return 1
    except KeyboardInterrupt:
        print()
        warn("interrupted")
        return 130


def remove_file(path: Path) -> None:
    try:
        path.unlink()
        return
    except PermissionError:
        prefix = privilege_prefix()
        if prefix is None:
            raise InstallerError(f"permission denied removing {path}")
        result = subprocess.run(prefix + ["rm", "-f", str(path)])
        if result.returncode != 0:
            raise InstallerError(f"failed to remove {path}")


def do_uninstall(args: argparse.Namespace) -> int:
    try:
        if not args.yes:
            if not confirm("do you want to uninstall brume-glyph?"):
                print("cancelled", flush=True)
                return 0
        manifest = read_manifest()
        if manifest and manifest.get("app") != APP:
            manifest = {}
        expected_hash = manifest.get("sha256")

        manifest_target = None
        if manifest.get("binary"):
            candidate = Path(str(manifest["binary"])).expanduser()
            if candidate.is_absolute() and candidate.name == APP:
                manifest_target = candidate
            else:
                warn("ignoring invalid manifest binary path")

        if args.bin_dir:
            target = Path(args.bin_dir).expanduser().resolve() / APP
        elif manifest_target is not None:
            target = manifest_target
        else:
            target = default_bin_dir() / APP

        tracks_target = manifest_target is None or manifest_target == target
        mf = manifest_path()
        if not target.exists():
            info(f"{APP} not found at {target}")
            if mf.exists() and (not args.bin_dir or tracks_target):
                remove_file(mf)
                try:
                    mf.parent.rmdir()
                except OSError:
                    pass
            return 0

        if tracks_target and isinstance(expected_hash, str) and expected_hash and sha256_file(target) != expected_hash:
            warn("installed binary differs from recorded hash")

        remove_file(target)
        if mf.exists() and tracks_target:
            remove_file(mf)
            try:
                mf.parent.rmdir()
            except OSError:
                pass
        ok(f"removed {target}")
        return 0
    except InstallerError as exc:
        fail(str(exc))
        return 1
    except OSError as exc:
        fail(str(exc))
        return 1
    except KeyboardInterrupt:
        print()
        warn("interrupted")
        return 130


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        prog="brume-glyph-installer",
        description="install or uninstall brume-glyph",
    )
    parser.add_argument("--uninstall", action="store_true", help="remove installed brume-glyph")
    parser.add_argument("-y", "--yes", action="store_true", help="skip confirmation prompt")
    parser.add_argument("--bin-dir", help="destination bin directory (default ~/.local/bin)")
    parser.add_argument("--source", help="path to brume_glyph.c")
    args = parser.parse_args(argv)

    if args.uninstall:
        return do_uninstall(args)
    return do_install(args)


if __name__ == "__main__":
    raise SystemExit(main())
