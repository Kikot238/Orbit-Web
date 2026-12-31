# Use only process-local flags. Restore the caller's environment on exit.
$ErrorActionPreference = 'Stop'
$previous = $env:CARGO_ENCODED_RUSTFLAGS
Push-Location -LiteralPath $PSScriptRoot
try {
    $flags = @()
    if ($previous) { $flags += $previous }
    if ($env:USERPROFILE) { $flags += "--remap-path-prefix=$env:USERPROFILE=/home/build" }
    if ($env:CARGO_HOME) { $flags += "--remap-path-prefix=$env:CARGO_HOME=/cargo" }
    $flags += "--remap-path-prefix=$PSScriptRoot=/orbit"
    $env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]31
    cargo build --release --locked
    if ($LASTEXITCODE -ne 0) { throw 'Release build failed' }
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $previous
    Pop-Location
}
