# Known Platform Limitations

## Smart Boundary Assist

- Windows is the first runtime acceptance target. The detector is platform-neutral, but macOS and X11 remain pending until interactive native checks are recorded.
- Wayland compositors may own display selection through the portal and reject a specific pre-overlay display snapshot. In that case F7 continues without boundary assistance.
- Low-contrast, photographic, animated, translucent, or borderless content may produce no candidate. This is a normal fallback, not a capture failure.
- Holding Alt or disabling the Capture setting always preserves the exact raw drag rectangle.

## Linux Wayland

- XDG Desktop Portal may require a user chooser for each capture and can prevent unattended repeat capture.
- Active-window targeting and pointer inclusion depend on portal/compositor support.
- Global shortcuts depend on the desktop global-shortcut portal; tray actions and configurable alternatives remain available when unsupported.
- GNOME and KDE can expose different capability results. Diagnostics is authoritative for the current session.

## Linux X11

Native capture and shortcuts are expected, but mixed-DPI coordinate behavior varies by desktop configuration and requires manual evidence.

## macOS

Screen Recording permission is requested by the operating system. Active-window discovery can also require Accessibility permission. Bare F7–F10 may require `Fn` or enabling standard function keys.
Development DMGs are ad-hoc signed but not Developer ID signed or notarized.
Their first launch therefore requires explicit approval in **System Settings →
Privacy & Security**. A normal one-step external distribution requires the
publisher's Apple Developer ID certificate and notarization credentials.

## Windows

Foreground-window APIs may expose full-window bounds when content-only bounds are unavailable; NewPic reports that fallback. Public installers require Authenticode signing.

## All platforms

The Phase 1 editor switch remains off because editing is a separately specified later phase. The `NewPic` name and `app.newpic.desktop` identifier are provisional until publisher approval and trademark review.
