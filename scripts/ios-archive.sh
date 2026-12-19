#!/bin/sh
# Run on macOS with locally configured signing identities and profiles.
set -eu
project=${1:?Specify the generated ios directory}
team=${2:?Specify the Apple development team ID}
options=${3:?Specify the distribution ExportOptions.plist}
[ -f "$options" ] && [ -d "$project/UbiApp.xcodeproj" ] || exit 2
out=$(mktemp -d "$PWD/ubi-archive.XXXXXXXX")
xcodebuild -project "$project/UbiApp.xcodeproj" -scheme UbiApp -configuration Release \
  -destination 'generic/platform=iOS' -archivePath "$out/UbiApp.xcarchive" \
  DEVELOPMENT_TEAM="$team" archive
xcodebuild -exportArchive -archivePath "$out/UbiApp.xcarchive" \
  -exportOptionsPlist "$options" -exportPath "$out/export"
printf 'Exported to %s/export\n' "$out"
