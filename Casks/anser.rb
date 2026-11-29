cask "anser" do
  arch arm: "aarch64", intel: "x86_64"

  version "0.1.53"
  sha256 arm:   "0ba545dd2af5d41849b67f693b4b268b33140d253a9bf4fb92a7568d32f04d91",
         intel: "50297b4b49b675e073c6c10a16f8d7fc84f985364a8f4d4fcc723568a4ff62f2"

  url "https://github.com/ansermail/anser/releases/download/v#{version}/Anser_#{version}_#{arch}.dmg"
  name "Anser (雁信)"
  desc "Multi-account email client with local mail archiving"
  homepage "https://github.com/ansermail/anser"

  auto_updates true
  depends_on macos: :monterey

  app "雁信.app"
end
