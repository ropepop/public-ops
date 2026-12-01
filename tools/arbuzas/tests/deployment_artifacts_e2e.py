#!/usr/bin/env python3
"""Use the deployment validator to admit a component and reject modified inputs."""
import argparse
from pathlib import Path
import subprocess
import tempfile


def main():
    repo = Path(__file__).resolve().parents[3]
    parser = argparse.ArgumentParser()
    parser.add_argument('--native', type=Path, default=repo / 'tools/example.invalid/go/bin/arbuzas-deployment-validate-native')
    native = parser.parse_args().native.resolve()
    with tempfile.TemporaryDirectory(prefix='artifact-admission-') as directory:
        component = Path(directory).resolve() / 'component'
        component.mkdir()
        source = 'a' * 64

        def invoke(command, *, expected=True, source_hash=source):
            result = subprocess.run([native, command, 'qbittorrent_housekeeper', component, 'fixture', source_hash],
                                    capture_output=True, timeout=10)
            assert (result.returncode == 0) == expected, (command, result.stderr)
            return result.stdout

        program = component / 'qbittorrent-housekeeper'
        elf = bytearray(64)
        elf[:6] = b'\x7fELF\x02\x01'
        elf[18:20] = b'\x3e\x00'
        program.write_bytes(elf)
        program.chmod(0o755)
        trust = component / 'ca-certificates.crt'
        trust_bytes = b'-----BEGIN CERTIFICATE-----\nfixture trust bytes\n-----END CERTIFICATE-----\n'
        trust.write_bytes(trust_bytes)
        trust.chmod(0o644)
        receipt = component / 'manifest.json'
        receipt.write_bytes(invoke('artifact-component-receipt'))
        receipt.chmod(0o644)

        check = 'artifact-component-check'
        invoke(check)
        invoke(check, expected=False, source_hash='b' * 64)
        program.write_bytes(elf + b'changed')
        invoke(check, expected=False)
        program.write_bytes(elf)
        program.chmod(0o644)
        invoke(check, expected=False)
        program.chmod(0o755)
        trust.write_bytes(trust_bytes + b'changed')
        invoke(check, expected=False)
        trust.write_bytes(trust_bytes)
        target = component.parent / 'external'
        program.rename(target)
        program.symlink_to(target)
        invoke(check, expected=False)
    print('PASS: component admission checks source, executable, mode, trust bytes and symlinks')


if __name__ == '__main__':
    main()
