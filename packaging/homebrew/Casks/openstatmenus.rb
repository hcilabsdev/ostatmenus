cask "openstatmenus" do
  version "0.3.1"
  sha256 "76c09f59e8942a7db8898b0eeff1b366f97588c4330c67f0f9d9862b5cb16e89"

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
