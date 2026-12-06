cask "anser" do
  arch arm: "aarch64", intel: "x86_64"

  version "0.1.58"
  sha256 arm:   "67570ad111738e548fc9620e570bb2a26df0958386cd0abbf1308dc1103045b7",
         intel: "840ac625b63694c0b65ac2b394dc74235a113541834522cc58106061cd8936f6"

  url "https://github.com/ansermail/anser/releases/download/v#{version}/Anser_#{version}_#{arch}.dmg"
  name "Anser (雁信)"
  desc "Multi-account email client with local mail archiving"
  homepage "https://github.com/ansermail/anser"

  auto_updates true
  depends_on macos: :monterey

  app "雁信.app"
end
