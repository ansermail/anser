cask "anser" do
  arch arm: "aarch64", intel: "x86_64"

  version "0.1.59"
  sha256 arm:   "2911d0ea9339c882be94236a8191906864e44350c1317527c8b241b6a3a10bb3",
         intel: "75e5daf29172e3e4a46639f9fce15b8c6c7ecf15f739d2e4ab56002bc97d2ccb"

  url "https://github.com/ansermail/anser/releases/download/v#{version}/Anser_#{version}_#{arch}.dmg"
  name "Anser (雁信)"
  desc "Multi-account email client with local mail archiving"
  homepage "https://github.com/ansermail/anser"

  auto_updates true
  depends_on macos: :monterey

  app "雁信.app"
end
