cask "anser" do
  arch arm: "aarch64", intel: "x86_64"

  version "0.1.61"
  sha256 arm:   "029935cc33f9035a522ec47c0439c639ae05b879019c7bb7ccd96388105db5c7",
         intel: "5e82173e0570cdd56ab5671f04fcb751cda1508c06aa4ca01b389358f80fda76"

  url "https://github.com/ansermail/anser/releases/download/v#{version}/Anser_#{version}_#{arch}.dmg"
  name "Anser (雁信)"
  desc "Multi-account email client with local mail archiving"
  homepage "https://github.com/ansermail/anser"

  auto_updates true
  depends_on macos: :monterey

  app "雁信.app"
end
