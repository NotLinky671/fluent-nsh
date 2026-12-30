"""Build one current Showcase target or explicitly select an external artifact."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess

from smoke_windows import ROOT, capture, specimen


def save_frame(probe, name):
    """Keep the specimen's native dimensions, independent of shared capture defaults."""
    capture(probe.hwnd, output_size=None).save(probe.out / (name + '.png'))


def read_tree(probe):
    """Only retry a stale enumeration inside an enclosing eventually() budget."""
    try:
        return probe.automation.request('tree')
    except AssertionError as error:
        if not str(error).startswith(('Exception calling "FindAll"',
                                      'Exception calling "GetCurrentPropertyValue"')):
            raise
        return None


def run(name, check, *, cases=(), extra_flags=None):
    parser = argparse.ArgumentParser(description=check.__doc__)
    parser.add_argument('--exe', type=Path, help='Use this prebuilt executable instead of Cargo')
    parser.add_argument('--out', type=Path, default=ROOT / 'target' / f'{name}-smoke')
    parser.add_argument('--reduced-motion', action='store_true')
    if cases:
        parser.add_argument('--case', choices=cases, help='Run one case instead of the full matrix')
        theme = parser.add_mutually_exclusive_group()
        theme.add_argument('--high-contrast-preview', action='store_true')
        theme.add_argument('--dark', action='store_true')
    args = parser.parse_args()
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    flags = ['--dark' if cases and args.dark else '--light']
    if cases and args.high_contrast_preview:
        flags.append('--high-contrast-preview')
    if args.reduced_motion:
        flags.append('--reduced-motion')
    command = None
    if args.exe is None:
        command = ['cargo', 'build', '--locked', '-p', 'fluent-nsh-showcase', '--bin', name,
                   '--message-format=json-render-diagnostics']
        lines = subprocess.check_output(
            command, cwd=ROOT, creationflags=getattr(subprocess, 'CREATE_NO_WINDOW', 0),
        ).splitlines()
        artifacts = (json.loads(line) for line in lines)
        exe, = [Path(item['executable']) for item in artifacts
                if item['reason'] == 'compiler-artifact' and item['target']['name'] == name
                and item.get('executable')]
    else:
        exe = args.exe
    exe = exe.resolve(strict=True)
    with exe.open('rb') as stream:
        digest = hashlib.file_digest(stream, 'sha256').hexdigest()
    revision = subprocess.check_output(
        ['git', 'rev-parse', 'HEAD'], cwd=ROOT, text=True,
        creationflags=getattr(subprocess, 'CREATE_NO_WINDOW', 0),
    ).strip()
    metadata = {'workspace_head': revision, 'build': command, 'exe': str(exe),
                'source': 'cargo' if command else 'explicit-prebuilt', 'sha256': digest, 'flags': flags}
    print(name, exe, digest, flush=True)
    for case in ([args.case] if cases and args.case else cases or [None]):
        directory = out / case if case else out
        directory.mkdir(parents=True, exist_ok=True)
        options = flags + (['--' + case] if case else [])
        if extra_flags:
            options += list(extra_flags.get(case, ()))
        metadata['flags'] = options
        (directory / 'artifact.json').write_text(json.dumps(metadata, indent=2) + '\n', encoding='utf-8')
        with (directory / 'app.log').open('w', encoding='utf-8') as log:
            with specimen(exe, options, directory, log) as probe:
                if cases:
                    check(probe, case, args)
                else:
                    check(probe)
    print(f'{name}: passed')
