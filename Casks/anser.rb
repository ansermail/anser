cask "anser" do
  arch arm: "aarch64", intel: "x86_64"

  version "0.1.54"
  sha256 arm:   "2653e961a3ceab4c43e8a8659ad3996e4dd2c8f7db67764751ceccb13a52e1e7",
         intel: "b021b4609ed6cf96181c55ba02b2f1be7f0944ee8027ab8d4ca89ee0c47784e6"

  url "https://github.com/ansermail/anser/releases/download/v#{version}/Anser_#{version}_#{arch}.dmg"
  name "Anser (雁信)"
  desc "Multi-account email client with local mail archiving"
  homepage "https://github.com/ansermail/anser"

  auto_updates true
  depends_on macos: :monterey

  app "雁信.app"
end
