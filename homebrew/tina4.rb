# Copyright (c) 2026 Code Infinity
# SPDX-License-Identifier: MPL-2.0
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

class Tina4 < Formula
  desc "Unified CLI for the Tina4 framework — Python, PHP, Ruby, Node.js"
  homepage "https://tina4.com"
  license "MPL-2.0"
  version "3.8.116"

  on_macos do
    if Hardware::CPU.arm?
      url "https://github.com/tina4stack/tina4/releases/download/v3.8.116/tina4-darwin-arm64"
      sha256 "31fadc9b8635b776c12c2a02e852f2992ea4183eca36a6d82a7959d3b1d4637c"
    else
      url "https://github.com/tina4stack/tina4/releases/download/v3.8.116/tina4-darwin-amd64"
      sha256 "d9e3207db46b2d921493fb615b08fd8fc1cbdb83199608b5a99d3d735863048a"
    end
  end

  on_linux do
    if Hardware::CPU.arm?
      url "https://github.com/tina4stack/tina4/releases/download/v3.8.116/tina4-linux-arm64"
      sha256 "2375f83672b1a3d1ef8981dc3894bd0ec550d726edcf47109eaaed68f9bc5b05"
    else
      url "https://github.com/tina4stack/tina4/releases/download/v3.8.116/tina4-linux-amd64"
      sha256 "d3dbd99c11e215ff5f9c2d68cdc17e7379f87825656d7d7ce06989f00c42a4cc"
    end
  end

  def install
    bin.install Dir["tina4*"].first => "tina4"
  end

  test do
    assert_match "tina4", shell_output("#{bin}/tina4 --version")
  end
end
