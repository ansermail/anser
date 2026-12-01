cask "anser" do
  arch arm: "aarch64", intel: "x86_64"

  version "0.1.55"
  sha256 arm:   "9fcdf145a57b77dc6b2d142500755e3e2c18210e59423989ab0647780d6ce855",
         intel: "db710985f5c8bd33c1ddae61fa1f40372e7a80933c5c372027e90152d2556d44"

  url "https://github.com/ansermail/anser/releases/download/v#{version}/Anser_#{version}_#{arch}.dmg"
  name "Anser (雁信)"
  desc "Multi-account email client with local mail archiving"
  homepage "https://github.com/ansermail/anser"

  auto_updates true
  depends_on macos: :monterey

  app "雁信.app"
end
