cask "openstatmenus" do
  version "0.3.2"
  sha256 "a01f8de95efb8c13693d425e3ebbe227420e4c62e3d9d6dd19a7244e9a732da3"

  url "https://github.com/hcilabsdev/ostatmenus/releases/download/v#{version}/OpenStatMenus-v#{version}-macos-arm64.dmg"
  name "OpenStatMenus"
  desc "Pure-Rust system monitor, triage playbook, network analyzer, and MCP server"
  homepage "https://github.com/hcilabsdev/ostatmenus"

  depends_on arch: :arm64
  depends_on macos: ">= :ventura"

  app "OStatMenus.app"
  binary "#{appdir}/OStatMenus.app/Contents/MacOS/OStatMenus", target: "ostatmenus"

  uninstall quit: "org.ostatmenus.app",
            launchctl: "org.ostatmenus.app"

  zap trash: [
    "~/.config/ostatmenus",
    "~/Library/LaunchAgents/org.ostatmenus.app.plist",
  ]
end
