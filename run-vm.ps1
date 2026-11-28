# Boot the Nava OS ISO in QEMU on Windows (UEFI).
#   .\run-vm.ps1                 boot the live ISO
#   .\run-vm.ps1 -Disk           also attach a 32 GB disk to try the installer
#   .\run-vm.ps1 -Bios           legacy BIOS boot instead of UEFI
# Uses the Windows Hypervisor Platform (WHPX) when available, else software emulation.
# A QEMU monitor listens on 127.0.0.1:4444 (e.g. "screendump shot.ppm").
#   .\run-vm.ps1 -RelativeMouse  PS/2-style mouse (for scripted drags via the monitor)
param([switch]$Disk, [switch]$Bios, [switch]$RelativeMouse, [int]$MemoryMB = 4096, [int]$Cpus = 4)
$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot

$qemuDir = "C:\Program Files\qemu"
$qemu = Join-Path $qemuDir "qemu-system-x86_64.exe"
$iso = Get-ChildItem out\*.iso | Select-Object -First 1
if (-not $iso) { throw "No ISO in out\ — run .\build.ps1 first." }

New-Item -ItemType Directory -Force vm | Out-Null
$qargs = @(
    "-name", "Nava OS",
    "-machine", "q35",
    "-accel", "whpx,kernel-irqchip=off", "-accel", "tcg",
    "-cpu", "max",
    "-smp", "$Cpus",
    "-m", "$MemoryMB",
    "-vga", "none", "-device", "virtio-vga,xres=1920,yres=1080",
    "-display", "sdl",
    "-device", "qemu-xhci",
    "-nic", "user,model=virtio-net-pci",
    "-audiodev", "dsound,id=snd", "-device", "intel-hda", "-device", "hda-output,audiodev=snd",
    "-cdrom", $iso.FullName,
    "-boot", "d",
    "-monitor", "tcp:127.0.0.1:4444,server=on,wait=off"
)
if (-not $RelativeMouse) { $qargs += @("-device", "usb-tablet") }
if (-not $Bios) {
    $vars = "vm\nava-vars.fd"
    if (-not (Test-Path $vars)) { Copy-Item (Join-Path $qemuDir "share\edk2-i386-vars.fd") $vars }
    $qargs += @(
        "-drive", "if=pflash,format=raw,readonly=on,file=$(Join-Path $qemuDir 'share\edk2-x86_64-code.fd')",
        "-drive", "if=pflash,format=raw,file=$vars"
    )
}
if ($Disk) {
    $img = "vm\nava-disk.qcow2"
    if (-not (Test-Path $img)) { & (Join-Path $qemuDir "qemu-img.exe") create -f qcow2 $img 32G | Out-Null }
    $qargs += @("-drive", "file=$img,if=virtio,format=qcow2")
}
& $qemu @qargs
