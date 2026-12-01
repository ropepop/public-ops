#!/usr/bin/env python3
"""Check real OpenSSH policy and read-only SFTP without a daemon or privileges."""
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[3]
SOURCE = ROOT / 'infra/example.invalid/media-sftp'


def run(*args, **kwargs):
    return subprocess.run(args, capture_output=True, text=True, timeout=15, **kwargs)


def main():
    sshd = shutil.which('sshd') or '/usr/sbin/sshd'
    server = next((p for p in ['/usr/libexec/sftp-server', '/usr/lib/openssh/sftp-server']
                   if Path(p).is_file()), None)
    with tempfile.TemporaryDirectory(prefix='ops-media-sftp-') as temporary:
        directory = Path(temporary)
        key = directory / 'hostkey'
        result = run('ssh-keygen', '-q', '-t', 'ed25519', '-N', '', '-f', str(key))
        assert result.returncode == 0, result.stderr
        config = directory / 'sshd_config'
        config.write_text(f'HostKey "{key}"\nUsePAM yes\nPasswordAuthentication yes\n'
                          'AllowTcpForwarding local\nPermitTTY yes\n'
                          f'Include "{SOURCE / "90-arbuzas-media-sftp.conf"}"\n')
        tailscale = ['192.0.2.1', '2001:db8::1']
        public = ['192.0.2.1', '2001:db8::1', '127.0.0.1']
        for source in tailscale + public:
            for local in tailscale + public:
                result = run(sshd, '-T', '-f', str(config), '-C',
                             f'user=media-sftp,host=fixture,addr={source},laddr={local},lport=22')
                assert result.returncode == 0, result.stderr
                values = dict(line.split(' ', 1) for line in result.stdout.splitlines())
                assert values['forcecommand'] == 'internal-sftp -R -d /media'
                assert values['chrootdirectory'] == '/srv/media-sftp'
                assert values['authenticationmethods'] == 'publickey password'
                assert values['pubkeyauthentication'] == 'yes'
                assert values['passwordauthentication'] == 'yes'
                assert values['authorizedkeysfile'] == '/etc/ssh/authorized_keys/media-sftp'
                for name in ['kbdinteractiveauthentication',
                             'permittty', 'permittunnel', 'permituserrc']:
                    assert values[name] == 'no', (name, values[name])
                assert values['disableforwarding'] == 'yes'
                denied = 'media-sftp' in values.get('denyusers', '').split()
                assert denied == (source in public or local in public), (source, local, denied)
        for user in ['exampleowner', 'root']:
            result = run(sshd, '-T', '-f', str(config), '-C',
                         f'user={user},host=fixture,addr=198.51.100.1,laddr=192.0.2.1,lport=22')
            assert result.returncode == 0, result.stderr
            values = dict(line.split(' ', 1) for line in result.stdout.splitlines())
            assert values['forcecommand'] == 'none' and values['chrootdirectory'] == 'none'
            assert values['passwordauthentication'] == 'yes' and values['permittty'] == 'yes'
            assert 'media-sftp' not in values.get('denyusers', '').split()

        if server:
            original = directory / 'existing media.bin'
            content = bytes(range(256)) * 64
            original.write_bytes(content)
            copied = directory / 'downloaded media.bin'
            batch = directory / 'commands'
            batch.write_text(f'get "{original}" "{copied}"\n')
            result = run('sftp', '-q', '-b', str(batch), '-D', f'{server} -R')
            assert result.returncode == 0, result.stderr
            assert copied.read_bytes() == content
            copied.write_bytes(content[:8192])
            batch.write_text(f'reget "{original}" "{copied}"\n')
            result = run('sftp', '-q', '-b', str(batch), '-D', f'{server} -R')
            assert result.returncode == 0 and copied.read_bytes() == content, result.stderr
            for command in [f'put "{copied}" "{directory / "new.bin"}"',
                            f'rm "{original}"', f'rename "{original}" "{directory / "renamed.bin"}"',
                            f'mkdir "{directory / "new-directory"}"']:
                batch.write_text(command + '\n')
                result = run('sftp', '-q', '-b', str(batch), '-D', f'{server} -R')
                assert result.returncode != 0 and 'denied' in result.stderr.lower(), result.stderr
                assert original.read_bytes() == content
            assert not any((directory / name).exists() for name in ['new.bin', 'renamed.bin', 'new-directory'])
            print('PASS read-only SFTP download/resume and four write denials')
        else:
            print('SKIP optional protocol fixture: external sftp-server absent; internal-sftp -R policy still checked')

    mount = (SOURCE / r'srv-media\x2dsftp-media.mount').read_text()
    assert 'BindsTo=srv-arbuzas-qbittorrent-storage.mount\n' in mount
    assert 'After=srv-arbuzas-qbittorrent-storage.mount\n' in mount
    assert 'What=/srv/example.invalid/qbittorrent/storage/payload\n' in mount
    assert 'Where=/srv/media-sftp/media\n' in mount
    assert 'Options=bind,ro,nosuid,nodev,noexec\n' in mount
    compose = (ROOT / 'infra/example.invalid/docker/compose.yml').read_text()
    assert '\n  jellyfin:\n' not in compose and '\n  jellyfin_private:\n' not in compose
    print('PASS 25 IPv4/IPv6 source/destination policies, operator SSH isolation, storage mount contract, Jellyfin retirement')


if __name__ == '__main__':
    main()
