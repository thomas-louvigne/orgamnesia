#!/bin/sh
# The .desktop of the AppImage: the common one, plus the fields read by AppImage
# managers (X-AppImage-Version is added by appimagetool, from VERSION).
# Prints the Tauri configuration that puts it in the AppImage only.
set -e
cd "$(dirname "$0")/../.."
mkdir -p target
url=https://github.com/thomas-louvigne/orgamnesia
{
  cat packaging/arch/orgamnesia.desktop
  echo "X-AppImage-Name=Orgamnesia"
  echo "X-AppImage-Arch=x86_64"
  echo "X-AppImage-Homepage=$url"
  echo "X-AppImage-UpdateURL=$url"
} > target/appimage.desktop
echo '{"bundle":{"linux":{"appimage":{"files":{"/usr/share/applications/Orgamnesia.desktop":"../target/appimage.desktop"}}}}}'
