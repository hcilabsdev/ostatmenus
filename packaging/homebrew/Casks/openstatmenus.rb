cask "openstatmenus" do
  version "0.3.2"
  sha256 "ed5cfe6b2f96c76e460fe96467a0ee4c2b14c8df887db23dcda46516fe1dd358"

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
