# About dialog research

Researched on 2026-12-09 against official platform documentation and this checkout.

An About dialog should identify the running application, credit its creators, explain
its license, and provide useful project links. Keep the first view short; longer
credits, license texts and troubleshooting details can sit behind secondary controls.
This is a design recommendation based on the conventions below.

## Platform conventions

| Source | What it establishes |
|---|---|
| [Apple Human Interface Guidelines: the menu bar](https://developer.apple.com/design/human-interface-guidelines/the-menu-bar) | About appears first in the native app menu, separated from other commands. The window includes version and copyright information. The menu label names the app without a version number. |
| [GNOME: AdwAboutDialog](https://gnome.pages.gitlab.gnome.org/libadwaita/doc/main/class.AboutDialog.html) | The main page emphasizes icon, name, developer and version. Website, support and issue links are supported. Credits, copyright/licenses, release notes and debugging information have separate sections or pages; all components are optional. |
| [KDE: KAboutData](https://api.kde.org/kaboutdata.html) | About data includes name, version, short description, authors, contributors, copyright, licenses, homepage and bug-report address. Its metadata is reused for About, bug reporting and command-line help. |
| [Microsoft: menu flyout and menu bar](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/menus) | The official menu-bar example places About inside Help. This demonstrates a familiar placement for an app with an in-window menu bar. |

For this app, keep **Help → About 3D New Era AI** in the shared editor menu.
If native macOS menus are added later, expose the same dialog from the app menu too,
following Apple's convention. Help placement is a deliberate cross-platform choice,
not the native macOS convention.

## Recommended contents

| Priority | Content for 3D New Era AI | Project source |
|---|---|---|
| Essential | App name and the running build's version, using Cargo's embedded package version | [Workspace metadata](../Cargo.toml), [current dialog](../crates/newera-app/src/about.rs) |
| Essential | Copyright notice: © 2026 Leandro Ferreira and 3D New Era AI contributors | [MIT license](../LICENSE-MIT) |
| Essential | “MIT or Apache 2.0, at your option,” with access to both full license texts | [README license statement](../README.md#license), [MIT](../LICENSE-MIT), [Apache 2.0](../LICENSE-APACHE) |
| Useful | Existing app icon and a short description, such as “Open-source home and interior design” | [App icon](../assets/icon-256.png), [project introduction](../README.md) |
| Useful | Website, Source code and Report an issue links | [Website link in README](../README.md), [repository metadata](../Cargo.toml), [issue templates](../.github/ISSUE_TEMPLATE) |
| Secondary | Credits and notices for bundled components, accurately labeled by component | [Phosphor icon license](../crates/newera-app/assets/Phosphor-LICENSE.txt), [dependency license policy](../deny.toml) |
| Optional later | Release notes and copyable troubleshooting information, including a commit identifier only if reliably embedded in the build | [Changelog](../CHANGELOG.md); GNOME's troubleshooting section above |

Use the existing project destinations:

- [Website](https://3dneweraai.com/)
- [Source repository](https://github.com/3dneweraai/3d-new-era-ai)
- [Issue chooser](https://github.com/3dneweraai/3d-new-era-ai/issues/new/choose)

The issue chooser preserves the project's existing bug-report template and private
security-report route. See the [issue configuration](../.github/ISSUE_TEMPLATE/config.yml).

## Implementation guidance

Show the concise identity, copyright and license summary before the links. Make the
version easy to copy for a bug report. Reuse Cargo metadata where available, and keep
copyright wording aligned with the license file rather than generating a new year at
runtime. Translate UI labels while retaining project names and license names.

An expandable section or small separate view can expose bundled license texts without
requiring a network connection. Known third-party notices should retain their own
copyright holders and license terms. The Phosphor notice alone is not an exhaustive
dependency inventory; adding links or credits here does not establish that distribution
requirements have been audited.
