param([Parameter(Mandatory)][string]$KeyFile,[switch]$Publish)
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
Set-Location $PSScriptRoot
$meta=cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
$version=$meta.packages[0].version
$target=Join-Path $meta.target_directory 'release'
cargo build --locked --release --bin TwitchPingUpdater
if($LASTEXITCODE){throw 'Updater build failed'}
Copy-Item -LiteralPath (Join-Path $target TwitchPingUpdater.exe) -Destination .
$env:TWITCHPING_UPDATER=(Resolve-Path .\TwitchPingUpdater.exe).Path
cargo build --locked --release --bin TwitchPing --features bundle-updater
if($LASTEXITCODE){throw 'Build failed'}
$loader=Get-ChildItem -Path $target -Recurse -Filter WebView2Loader.dll | Where-Object FullName -Like '*\out\x64\WebView2Loader.dll' | Select-Object -First 1
if(!$loader){throw 'WebView2Loader.dll not found'}
Copy-Item -LiteralPath $loader.FullName -Destination .
Copy-Item -LiteralPath $loader.FullName -Destination $target
Copy-Item -LiteralPath (Join-Path $target TwitchPing.exe) -Destination .
cargo test --locked --release
if($LASTEXITCODE){throw 'Tests failed'}
node sign.mjs $KeyFile
if($LASTEXITCODE){throw 'Signing failed'}
cargo test --locked --release signed_fixture -- --ignored
if($LASTEXITCODE){throw 'Signature failed'}
$compiler=if($env:ISCC){$env:ISCC}else{(Get-Command ISCC.exe).Source}
& $compiler /Q "/DAppVersion=$version" setup.iss
if($LASTEXITCODE -or !(Test-Path TwitchPing-Setup.exe)){throw 'Installer build failed'}
if($Publish){
    if(git status --porcelain){throw 'Commit your changes before publishing'}
    $commit=git rev-parse HEAD
    gh release create "v$version" TwitchPing-Setup.exe TwitchPing.exe twitchping.json --repo Leshy152/TwitchPing --target $commit --title "Twitch Ping $version" --generate-notes --latest
    if($LASTEXITCODE){throw 'Release failed'}
    cargo test --locked --release published_release -- --ignored
}
