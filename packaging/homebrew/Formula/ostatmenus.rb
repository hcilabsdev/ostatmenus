class Ostatmenus < Formula
  desc "Pure-Rust system monitor, 10-step triage playbook, network analyzer & MCP server"
  homepage "https://github.com/hcilabsdev/ostatmenus"
  url "https://github.com/hcilabsdev/ostatmenus/releases/download/v0.3.3/OpenStatMenus-v0.3.3-linux-gnome-src.tar.gz"
  sha256 "cba95d0abdbb78605bab4aabeeedec819b3d97f8da8bb97603a28ca6bbfe19d5"
  license "Apache-2.0"

  depends_on "rust" => :build
  on_linux do
    depends_on "sqlite"
  end

  def install
    system "cargo", "install", *std_cargo_args(path: "crates/ostat-app")
    pkgshare.install "skills/openstatmenus/SKILL.md"
  end

  test do
    assert_match "OpenStatMenus", shell_output("#{bin}/ostatmenus --help")
    assert_match "name: openstatmenus", shell_output("#{bin}/ostatmenus skills print")
  end
end
