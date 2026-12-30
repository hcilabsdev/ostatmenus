cask "openstatmenus" do
  version "0.3.3"
  sha256 "3e2c7af149107bebb3f42198601367351bab61402e93a629b0fc2d511e60c7fd"

  url "https://github.com/hcilabsdev/ostatmenus/releases/download/v#{version}/OpenStatMenus-v#{version}-macos-arm64.dmg"
  name "OpenStatMenus"
  desc "Pure-Rust system monitor, triage playbook, network analyzer, and MCP server"
  homepage "https://github.com/hcilabsdev/ostatmenus"

  depends_on arch: :arm64
  depends_on macos: :ventura

  app "OStatMenus.app"
  binary "#{appdir}/OStatMenus.app/Contents/MacOS/OStatMenus", target: "ostatmenus"

  uninstall quit: "org.ostatmenus.app",
            launchctl: "org.ostatmenus.app"

  zap trash: [
    "~/.config/ostatmenus",
    "~/Library/LaunchAgents/org.ostatmenus.app.plist",
  ]
end
