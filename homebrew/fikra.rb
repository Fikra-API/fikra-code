# Homebrew formula for Fikra Code. Lives in Fikra-API/homebrew-tap; the release
# workflow updates version and sha256 on each tag.
class Fikra < Formula
  desc "Lightweight terminal coding agent with every model in one plan"
  homepage "https://fikraapi.co.ke/fikra-code"
  version "0.4.1"
  license "Apache-2.0"

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/Fikra-API/fikra-code/releases/download/v#{version}/fikra-package-aarch64-apple-darwin.tar.gz"
      sha256 "REPLACE_ON_RELEASE"
    else
      url "https://github.com/Fikra-API/fikra-code/releases/download/v#{version}/fikra-package-x86_64-apple-darwin.tar.gz"
      sha256 "REPLACE_ON_RELEASE"
    end
  end

  def install
    bin.install "bin/fikra"
    # Helper binaries and resources ship next to the entrypoint.
    prefix.install Dir["*"] if Dir.exist?("lib")
  end

  test do
    assert_match "fikra", shell_output("#{bin}/fikra --version")
  end
end
