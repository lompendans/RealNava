# Take a screenshot of the running Nava VM (run-vm.ps1) as a PNG.
#   .\scripts\vm-shot.ps1 shot.png            screenshot
#   .\scripts\vm-shot.ps1 -Keys "ret"         send keys (QEMU sendkey names, space separated)
#   .\scripts\vm-shot.ps1 -Text "ls -la"      type a line and press Enter
#   .\scripts\vm-shot.ps1 -Raw "mouse_move 0 40;mouse_button 1"   raw monitor commands
param([string]$Out = "vm\shot.png", [string]$Keys = "", [string]$Text = "", [string]$Raw = "", [int]$WaitSeconds = 0)
$ErrorActionPreference = "Stop"
Set-Location (Split-Path $PSScriptRoot)
if ($WaitSeconds -gt 0) { Start-Sleep -Seconds $WaitSeconds }

function Send-Monitor([string[]]$Commands) {
    $c = New-Object System.Net.Sockets.TcpClient("127.0.0.1", 4444)
    $s = $c.GetStream()
    $w = New-Object System.IO.StreamWriter($s); $w.AutoFlush = $true
    Start-Sleep -Milliseconds 200
    foreach ($cmd in $Commands) { $w.WriteLine($cmd); Start-Sleep -Milliseconds 250 }
    Start-Sleep -Milliseconds 500
    $c.Close()
}

if ($Raw) {
    Send-Monitor ($Raw.Split(";") | ForEach-Object { $_.Trim() })
    return
}
if ($Text) {
    $map = @{ ' '='spc'; '.'='dot'; '/'='slash'; '-'='minus'; ';'='semicolon'; ':'='shift-semicolon'
              '&'='shift-7'; '>'='shift-dot'; '<'='shift-comma'; '|'='shift-backslash'; '_'='shift-minus'
              '='='equal'; ','='comma'; "'"='apostrophe'; '"'='shift-apostrophe'; '~'='shift-grave_accent'
              '$'='shift-4'; '('='shift-9'; ')'='shift-0'; '*'='shift-8'; '!'='shift-1'; '+'='shift-equal'
              '^'='shift-6'; '#'='shift-3'; '%'='shift-5'; '@'='shift-2'; '?'='shift-slash' }
    $names = foreach ($ch in $Text.ToCharArray()) {
        $c = [string]$ch
        if ($map.ContainsKey($c)) { $map[$c] }
        # ToLowerInvariant: on a Turkish locale "I".ToLower() is a dotless "ı".
        elseif ($c -cmatch '[A-Z]') { "shift-" + $c.ToLowerInvariant() }
        else { $c }
    }
    Send-Monitor (($names + "ret") | ForEach-Object { "sendkey $_" })
    return
}
if ($Keys) {
    Send-Monitor ($Keys.Split(" ") | ForEach-Object { "sendkey $_" })
    return
}
New-Item -ItemType Directory -Force (Split-Path $Out) | Out-Null
$ppm = [System.IO.Path]::ChangeExtension((Resolve-Path (Split-Path $Out)).Path + "\" + (Split-Path $Out -Leaf), ".ppm")
Remove-Item $ppm -ErrorAction SilentlyContinue
Send-Monitor @("screendump `"$($ppm -replace '\\','/')`"")
# Wait until QEMU has finished writing the dump (size stops changing).
$last = -1
for ($i = 0; $i -lt 50; $i++) {
    Start-Sleep -Milliseconds 200
    $size = if (Test-Path $ppm) { (Get-Item $ppm).Length } else { 0 }
    if ($size -gt 0 -and $size -eq $last) { break }
    $last = $size
}
ffmpeg -v error -y -i $ppm $Out
Remove-Item $ppm
Write-Output (Resolve-Path $Out).Path
