# Copyright (c) 2026 Code Infinity
# SPDX-License-Identifier: MPL-2.0
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

class Tina4 < Formula
  desc "Unified CLI for the Tina4 framework — Python, PHP, Ruby, Node.js"
  homepage "https://tina4.com"
  license "MPL-2.0"
  version "3.8.117"

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/tina4stack/tina4/releases/download/v3.8.117/tina4-darwin-arm64"
      sha256 "d147aeedae2fb9422a791fac2c00d723f0f79658f8da98a4df800f0be687522f"
    else
      url "https://github.com/tina4stack/tina4/releases/download/v3.8.117/tina4-darwin-amd64"
      sha256 "aad6305a49f814ab31c45d00a3f08717b761659e47292ca33efa249149bbb6de"
    end
  end

  on_linux do
    if Hardware::CPU.arm?
      url "https://github.com/tina4stack/tina4/releases/download/v3.8.117/tina4-linux-arm64"
      sha256 "98810b946f4db8921b205b2ae978e04a880433a21a424449a656d46e44be622e"
    else
      url "https://github.com/tina4stack/tina4/releases/download/v3.8.117/tina4-linux-amd64"
      sha256 "9669f84b71ee03a2e680bd3f5bb45f272d3c01eacf2182c0e402a4f3e5330ae4"
    end
  end

  def install
    bin.install Dir["tina4*"].first => "tina4"
  end

  test do
    assert_match "tina4", shell_output("#{bin}/tina4 --version")
  end
end
