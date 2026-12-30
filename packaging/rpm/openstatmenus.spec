Name:           openstatmenus
Version:        0.3.3
Release:        1%{?dist}
Summary:        Pure-Rust system monitor, triage playbook, network analyzer & MCP server

License:        Apache-2.0
URL:            https://github.com/hcilabsdev/ostatmenus
Source0:        https://github.com/hcilabsdev/ostatmenus/releases/download/v%{version}/OpenStatMenus-v%{version}-linux-gnome-src.tar.gz

BuildRequires:  cargo >= 1.75
BuildRequires:  rust >= 1.75
BuildRequires:  sqlite-devel
Requires:       sqlite-libs

%description
OpenStatMenus is a clean-room, Apache 2.0, pure-Rust system monitor with a
24-bit Braille TUI, GNOME Shell 45-48 extension, 10-step First-5-Minutes USE
triage playbook, storage treemap, open ports and file lock Sankeys, Network
Analyzer, iPerf3, hardware benchmarks, 12-language i18n, and a zero-dependency
MCP server + bundled Agent Skill.

%prep
%autosetup -n OpenStatMenus-v%{version}

%build
cargo build --release -p ostat-app

%install
install -Dm0755 target/release/ostatmenus %{buildroot}%{_bindir}/ostatmenus
install -Dm0644 packaging/deb/openstatmenus.desktop %{buildroot}%{_datadir}/applications/openstatmenus.desktop
install -Dm0644 assets/ostatmenus-256.png %{buildroot}%{_datadir}/icons/hicolor/256x256/apps/openstatmenus.png
install -Dm0644 skills/openstatmenus/SKILL.md %{buildroot}%{_datadir}/openstatmenus/skills/openstatmenus/SKILL.md
mkdir -p %{buildroot}%{_datadir}/gnome-shell/extensions
cp -a gnome-extension/ostatmenus@ostatmenus.org %{buildroot}%{_datadir}/gnome-shell/extensions/

%files
%license LICENSE NOTICE
%doc README.md PRIVACY.md
%{_bindir}/ostatmenus
%{_datadir}/applications/openstatmenus.desktop
%{_datadir}/icons/hicolor/256x256/apps/openstatmenus.png
%{_datadir}/openstatmenus/skills/openstatmenus/SKILL.md
%{_datadir}/gnome-shell/extensions/ostatmenus@ostatmenus.org

%changelog
* Sat Dec 26 2026 OpenStatMenus Contributors - 0.3.2-1
- Release 0.3.2: Pure-Rust MCP server, Agent Skills, 12-language i18n, and full triage/network/benchmark suite.
