# Run the Nava OS ISO in VirtualBox (creates the VM on first use).
#   .\run-vbox.ps1            boot the live ISO
#   .\run-vbox.ps1 -Disk      also attach a 32 GB disk to try the installer
#   .\run-vbox.ps1 -Recreate  delete and recreate the VM definition (keeps nothing)
param([switch]$Disk, [switch]$Recreate, [int]$MemoryMB = 4096, [int]$Cpus = 4)
$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot

$vbm = Join-Path (Get-ItemProperty HKLM:\SOFTWARE\Oracle\VirtualBox).InstallDir "VBoxManage.exe"
if (-not (Test-Path $vbm)) { throw "VBoxManage.exe not found — is VirtualBox installed?" }
$iso = Get-ChildItem out\*.iso | Select-Object -First 1
if (-not $iso) { throw "No ISO in out\ — run .\build.ps1 first." }
$name = "Nava OS"

$exists = (& $vbm list vms) -match "`"$name`""
if ($exists -and $Recreate) {
    & $vbm controlvm $name poweroff 2>$null | Out-Null
    & $vbm unregistervm $name --delete
    $exists = $false
}
if (-not $exists) {
    & $vbm createvm --name $name --ostype Debian_64 --register | Out-Null
    & $vbm modifyvm $name --memory $MemoryMB --cpus $Cpus --firmware efi `
        --graphicscontroller vmsvga --vram 256 --accelerate-3d on `
        --mouse usbtablet --usb-xhci on --nic1 nat --audio-enabled on `
        --clipboard-mode bidirectional --rtc-use-utc on
    & $vbm storagectl $name --name SATA --add sata --controller IntelAhci --portcount 2
    # Full-HD from the first frame: firmware (GRUB) and the desktop.
    & $vbm setextradata $name VBoxInternal2/EfiGraphicsResolution 1920x1080
    & $vbm setextradata $name GUI/LastGuestSizeHint 1920,1080
    & $vbm setextradata $name CustomVideoMode1 1920x1080x32
}

& $vbm storageattach $name --storagectl SATA --port 0 --device 0 --type dvddrive --medium $iso.FullName
if ($Disk) {
    $folder = Split-Path ((& $vbm showvminfo $name --machinereadable | Select-String '^CfgFile=').ToString().Split('"')[1])
    $vdi = Join-Path $folder "nava-disk.vdi"
    if (-not (Test-Path $vdi)) { & $vbm createmedium disk --filename $vdi --size 32768 | Out-Null }
    & $vbm storageattach $name --storagectl SATA --port 1 --device 0 --type hdd --medium $vdi
}
& $vbm startvm $name --type gui
