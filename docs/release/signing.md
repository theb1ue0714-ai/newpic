# Signing and Notarization

CI produces **development builds only**. Windows and Linux artifacts are
unsigned. macOS artifacts use Tauri's ad-hoc identity (`-`) and CI rejects the
bundle unless `codesign --verify --deep --strict` succeeds. Ad-hoc signing fixes
the invalid completely-unsigned bundle previously published in `v0.1.3`, but
it does not identify a trusted publisher and is not notarization.

## Windows

Public MSI/NSIS distribution requires a publisher-controlled code-signing certificate and protected CI access to its private key and password. Configure signing through Tauri's supported Windows signing variables, verify Authenticode after packaging, and timestamp signatures. Never commit certificates or passwords.

## macOS

Public DMG/app distribution requires an Apple Developer ID Application identity, a publisher-controlled keychain certificate, Apple notarization credentials, hardened runtime signing, notarization submission, and stapling. Verify both `codesign` and Gatekeeper on a clean machine.

Until those credentials are available, a tester must copy `NewPic.app` from the
DMG to Applications, try to open it once, then open **System Settings → Privacy
& Security** and choose **Open Anyway** for NewPic. On current macOS versions,
Control-clicking the app is not a reliable replacement for this Settings flow.
Never recommend disabling Gatekeeper globally or removing quarantine metadata.

## Release gate

Signing remains blocked until the publisher supplies credentials through protected CI secrets and approves the final application identifier and product name. Linux packages do not remove the Windows/macOS signing block. Record the signer identity, artifact hash, verification output, and notarization request in the private release record without exposing secrets.
