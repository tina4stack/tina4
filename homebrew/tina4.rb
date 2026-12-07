# Copyright (c) 2026 Code Infinity
# SPDX-License-Identifier: MPL-2.0
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

class Tina4 < Formula
  desc "Unified CLI for the Tina4 framework — Python, PHP, Ruby, Node.js"
  homepage "https://tina4.com"
  license "MPL-2.0"
  version "3.8.118"

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/tina4stack/tina4/releases/download/v3.8.118/tina4-darwin-arm64"
      sha256 "37445a4c29ff67b772bc94316d828290a00c435db24072a49b35c4145b94baa8"
    else
      url "https://github.com/tina4stack/tina4/releases/download/v3.8.118/tina4-darwin-amd64"
      sha256 "7cc51b81f1e26308c38aeee10ae74eaa058374db333382de9aefaee0342c0077"
    end
  end

  on_linux do
    if Hardware::CPU.arm?
      url "https://github.com/tina4stack/tina4/releases/download/v3.8.118/tina4-linux-arm64"
      sha256 "06cb1c4d52f9ad6664b871ba20ba671b8e790d477a3e4d48fb879fd97ae6bb34"
    else
      url "https://github.com/tina4stack/tina4/releases/download/v3.8.118/tina4-linux-amd64"
      sha256 "10b9013db93f1e54aeca330c368352a989134ee09b42fedc40ae4abad70cfddc"
    end
  end

  def install
    bin.install Dir["tina4*"].first => "tina4"
  end

  test do
    assert_match "tina4", shell_output("#{bin}/tina4 --version")
  end
end
