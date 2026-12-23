cask "anser" do
  arch arm: "aarch64", intel: "x86_64"

  version "0.1.62"
  sha256 arm:   "fe41962979efced495066b2dde46a9193fe83fc0d8d61f2452ba8802a60cd216",
         intel: "87fcc6d1da3b1b52e4d0658b7d18f35af4505e7d1320c21db15b960ade36fb35"

  url "https://github.com/ansermail/anser/releases/download/v#{version}/Anser_#{version}_#{arch}.dmg"
  name "Anser (雁信)"
  desc "Multi-account email client with local mail archiving"
  homepage "https://github.com/ansermail/anser"

  auto_updates true
  depends_on macos: :monterey

  app "雁信.app"
end
