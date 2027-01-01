# Homebrew Cask formula for Keytastrophe.
# Publish to https://github.com/livghit/homebrew-tap as `Casks/keytastrophe.rb`
# so users can install via: `brew install --cask livghit/tap/keytastrophe`
cask "keytastrophe" do
  version "1.0.0"
  # Replace `:no_check` with the SHA-256 digest from `SHA256SUMS.txt` once the
  # GitHub Release for `v#{version}` is published:
  # sha256 "<paste sha256 for Keytastrophe_1.0.0_universal.dmg>"
  sha256 :no_check

  url "https://github.com/livghit/Keytastrophe/releases/download/v#{version}/Keytastrophe_#{version}_universal.dmg"
  name "Keytastrophe"
  desc "Lightweight, themeable real-time global keystroke visualizer"
  homepage "https://github.com/livghit/Keytastrophe"

  livecheck do
    url :url
    strategy :github_latest
  end

  depends_on macos: ">= :monterey"

  app "Keytastrophe.app"

  zap trash: [
    "~/Library/Application Support/com.livghit.keytastrophe",
    "~/Library/Caches/com.livghit.keytastrophe",
    "~/Library/LaunchAgents/Keytastrophe.plist",
    "~/Library/LaunchAgents/keytastrophe.plist",
    "~/Library/Preferences/com.livghit.keytastrophe.plist",
    "~/Library/Saved Application State/com.livghit.keytastrophe.savedState",
    "~/Library/WebKit/com.livghit.keytastrophe",
  ]

  caveats <<~EOS
    Keytastrophe requires macOS Input Monitoring permission to display global keystrokes:
      System Settings -> Privacy & Security -> Input Monitoring -> enable Keytastrophe

    If this release is unsigned (not notarized with an Apple Developer ID), remove the
    quarantine attribute before launching:
      xattr -cr "/Applications/Keytastrophe.app"

    Note: Updating an unsigned build changes its signature; you may need to remove and
    re-add Keytastrophe under Input Monitoring after upgrading.
  EOS
end
