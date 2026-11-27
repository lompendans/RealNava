# Build Nava OS on Windows with Docker Desktop.
#   .\build.ps1          full build      -> out\nava-os-1.0-amd64.hybrid.iso
#   .\build.ps1 quick    reuse the last built system tree, rebuild the ISO only (~8 min)
#   .\build.ps1 stage    compile + art + repo only (no ISO)
#
# Notes for Docker Desktop on Windows:
#  - The source is streamed into a Docker volume instead of bind-mounted; the
#    Windows file share can freeze under long, heavy builds.
#  - Compiling and artwork run unprivileged; only live-build runs privileged.
#    Running ImageMagick in a privileged container has deadlocked the Docker VM.
param([ValidateSet("all", "quick", "stage")][string]$Mode = "all")
$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot

docker build -t nava-build -f Dockerfile.build .

tar --exclude=./out --exclude=./vm --exclude=./target -cf - . |
    docker run --rm -i -v nava-src:/src nava-build bash -c "find /src -mindepth 1 -delete; tar -xf - -C /src"

$vols = @("-v", "nava-src:/src", "-v", "nava-cargo:/root/.cargo/registry", "-v", "nava-work:/work")
docker rm -f nava-builder 2>$null | Out-Null

docker run --rm @vols nava-build bash /src/scripts/build.sh stage
if ($LASTEXITCODE -ne 0 -or $Mode -eq "stage") { exit $LASTEXITCODE }
$isoMode = if ($Mode -eq "quick") { "quick-iso" } else { "iso" }
docker run --name nava-builder --privileged @vols nava-build bash /src/scripts/build.sh $isoMode
$rc = $LASTEXITCODE
if ($rc -eq 0) {
    New-Item -ItemType Directory -Force out | Out-Null
    Remove-Item out\*.iso, out\*.sha256 -ErrorAction SilentlyContinue
    docker cp nava-builder:/src/out/. out/
    Get-ChildItem out
}
docker rm nava-builder | Out-Null
exit $rc
