#Requires -Version 7
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
if (!(Test-Path '.sdk/sdk/rust/openidea-plugin/Cargo.toml')) {
    git clone --depth 1 --branch v0.1.57 https://github.com/l0ng-ai/openidea.git .sdk
    if ($LASTEXITCODE) { throw 'SDK checkout failed' }
}
cargo test --locked
if ($LASTEXITCODE) { throw 'Unit tests failed' }
cargo build --locked --release --target wasm32-wasip2
if ($LASTEXITCODE) { throw 'WebAssembly build failed' }
New-Item -Type Directory -Force dist,release | Out-Null
Copy-Item target/wasm32-wasip2/release/openidea_nginx.wasm dist/plugin.wasm -Force
$version = [regex]::Match((Get-Content plugin.toml -Raw), '(?m)^version = "([^"]+)"').Groups[1].Value
$archive = Join-Path $PSScriptRoot "release/openidea-nginx-$version.oiplugin"
Add-Type -AssemblyName System.IO.Compression
$stream = [IO.File]::Open($archive, 'Create')
try {
    $zip = [IO.Compression.ZipArchive]::new($stream, 'Create')
    try {
        foreach ($file in 'plugin.toml','languages/nginx.toml','dist/plugin.wasm','icons/nginx.svg','icons/theme.json','LICENSE','licenses/meanmail-MIT.txt','licenses/OpenIDEA-Apache-2.0.txt','README.md') {
            [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip,(Join-Path $PSScriptRoot $file),$file) | Out-Null
        }
    } finally { $zip.Dispose() }
} finally { $stream.Dispose() }
Get-FileHash $archive
