cask "anser" do
  arch arm: "aarch64", intel: "x86_64"

  version "0.1.57"
  sha256 arm:   "01e490f0730db48f6a874994e356e39327c873c3886538d76e586c372e2dc436",
         intel: "fbaf2d5717c152b0ed22779e8538e2f537273732f393b174e809c1f8428d7d87"

  url "https://github.com/ansermail/anser/releases/download/v#{version}/Anser_#{version}_#{arch}.dmg"
  name "Anser (雁信)"
  desc "Multi-account email client with local mail archiving"
  homepage "https://github.com/ansermail/anser"

  auto_updates true
  depends_on macos: :monterey

  app "雁信.app"
end
