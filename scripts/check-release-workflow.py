#!/usr/bin/env python3
from pathlib import Path


workflow = Path('.github/workflows/build-installers.yml').read_text(encoding='utf-8')

required = [
    'publish-release:',
    "if: startsWith(github.ref, 'refs/tags/v')",
    'contents: write',
    'actions/download-artifact@v8',
    'softprops/action-gh-release@v2',
    'NewPic-${VERSION}-x64-setup.exe',
    'NewPic-${VERSION}-x64.msi',
    'NewPic-${VERSION}-Apple-Silicon.dmg',
    'NewPic-${VERSION}-Intel.dmg',
    'NewPic-${VERSION}-x86_64.AppImage',
    'NewPic-${VERSION}-amd64.deb',
    'SHA256SUMS.txt',
    'Build ad-hoc signed macOS development bundles',
    'APPLE_SIGNING_IDENTITY: "-"',
    'Verify macOS app bundle signature',
    'codesign --verify --deep --strict',
]

missing = [value for value in required if value not in workflow]
if missing:
    raise SystemExit(f'missing release workflow contracts: {missing}')

macos_build = workflow.split(
    'Build ad-hoc signed macOS development bundles', maxsplit=1
)[1].split('Verify macOS app bundle signature', maxsplit=1)[0]
if '--no-sign' in macos_build:
    raise SystemExit('macOS development bundles must not disable code signing')

print('release workflow contract passed')
