cask "anser" do
  arch arm: "aarch64", intel: "x86_64"

  version "0.1.63"
  sha256 arm:   "d85a6d63a966c02255217cbc1b2f9b3ce12a5c9003145cbfc71d6807bcd83657",
         intel: "2d79ff08ac9b4d7dd82f4e7e102739324067688f66ddb97f49936963a400fd14"

  url "https://github.com/ansermail/anser/releases/download/v#{version}/Anser_#{version}_#{arch}.dmg"
  name "Anser (雁信)"
  desc "Multi-account email client with local mail archiving"
  homepage "https://github.com/ansermail/anser"

  auto_updates true
  depends_on macos: :monterey

  app "雁信.app"
end
