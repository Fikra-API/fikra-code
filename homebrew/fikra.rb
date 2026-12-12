# Homebrew formula for Fikra Code. Lives in Fikra-API/homebrew-tap.
# Checksums are the real ones published next to each release asset; the release
# workflow writes them, so this file never carries :no_check.
class Fikra < Formula
  desc "Terminal coding agent with every model on one prepaid allowance"
  homepage "https://fikraapi.co.ke/fikra-code"
  version "0.4.10"
  license "Apache-2.0"

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/Fikra-API/fikra-code/releases/download/v#{version}/fikra-package-aarch64-apple-darwin.tar.gz"
      sha256 "UPDATED_ON_RELEASE"
    else
      url "https://github.com/Fikra-API/fikra-code/releases/download/v#{version}/fikra-package-x86_64-apple-darwin.tar.gz"
      sha256 "UPDATED_ON_RELEASE"
    end
  end

  on_linux do
    if Hardware::CPU.arm?
      url "https://github.com/Fikra-API/fikra-code/releases/download/v#{version}/fikra-package-aarch64-unknown-linux-musl.tar.gz"
      sha256 "UPDATED_ON_RELEASE"
    else
      url "https://github.com/Fikra-API/fikra-code/releases/download/v#{version}/fikra-package-x86_64-unknown-linux-musl.tar.gz"
      sha256 "UPDATED_ON_RELEASE"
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
