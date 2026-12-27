class Ostatmenus < Formula
  desc "Pure-Rust system monitor, 10-step triage playbook, network analyzer & MCP server"
  homepage "https://github.com/hcilabsdev/ostatmenus"
  url "https://github.com/hcilabsdev/ostatmenus/releases/download/v0.3.1/OpenStatMenus-v0.3.1-linux-gnome-src.tar.gz"
  sha256 "2a8e37a7f70aab61c84623babaaefb4e97f57b2d0fede8e213780fb6a41e92d9"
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
