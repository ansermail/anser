cask "anser" do
  arch arm: "aarch64", intel: "x86_64"

  version "0.1.60"
  sha256 arm:   "7ae5709cf73fb13b5dbc97fc0e92c0a233f2125ad93453c22b470067d7ce90db",
         intel: "18404899d9b37106f319a3d02884913d121ca0abfa2f6fc4bc8381a9ef823403"

  url "https://github.com/ansermail/anser/releases/download/v#{version}/Anser_#{version}_#{arch}.dmg"
  name "Anser (雁信)"
  desc "Multi-account email client with local mail archiving"
  homepage "https://github.com/ansermail/anser"

  auto_updates true
  depends_on macos: :monterey

  app "雁信.app"
end
