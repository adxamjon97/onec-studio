# 1C_Studio test on Windows (inside the dockur/windows VM): CLI, the window, and 1C installed by oem\install.bat.
# Reads the builds from the shared folder \\host.lan\Data, writes results\ there.
$ErrorActionPreference = 'Continue'
$share = '\\host.lan\Data'
$work = 'C:\studio-test'
$out = Join-Path $share 'results'
New-Item -ItemType Directory -Force $work, $out | Out-Null
Start-Transcript -Path (Join-Path $out 'transcript.txt') -Force
Copy-Item "$share\*.exe" $work -Force
Copy-Item "$share\small-xml" $work -Recurse -Force
Copy-Item "$share\demo-xml" $work -Recurse -Force
$cli = Join-Path $work '1C_Studio_cli-windows-x86_64.exe'
$res = @()
function Step($name, [scriptblock]$b) {
  $t = [Diagnostics.Stopwatch]::StartNew()
  $log = Join-Path $out "$name.log"
  try { & $b *> $log; $code = $LASTEXITCODE } catch { $_ | Out-File $log -Append; $code = -1 }
  $script:res += [pscustomobject]@{ step = $name; exit = $code; ms = $t.ElapsedMilliseconds }
}
Step 'version'   { & $cli --version }
Step 'help'      { & $cli help }
Step 'xml2cf-small' { & $cli convert xml2cf "$work\small-xml" "$work\small.cf" }
Step 'cf2xml-small' { & $cli convert cf2xml "$work\small.cf" "$work\small-back" }
Step 'xml2cf-demo'  { & $cli convert xml2cf "$work\demo-xml" "$work\demo.cf" }
Step 'cf2xml-demo'  { & $cli convert cf2xml "$work\demo.cf" "$work\demo-back" }
Step 'xml2edt-demo' { & $cli convert xml2edt "$work\demo-xml" "$work\demo-edt" }
Step 'edt2cf-demo'  { & $cli convert edt2cf "$work\demo-edt" "$work\demo-edt.cf" }
Step 'check-demo'   { & $cli check "$work\demo-xml" }
# round trip compare: same file set and contents (line ends ignored)
$a = Get-ChildItem -Recurse -File "$work\demo-xml" | Where-Object Name -ne 'ConfigDumpInfo.xml'
$diff = 0; $missing = 0
foreach ($f in $a) {
  $rel = $f.FullName.Substring("$work\demo-xml".Length)
  $g = "$work\demo-back$rel"
  if (-not (Test-Path -LiteralPath $g)) { $missing++; continue }
  if ((Get-Content -LiteralPath $f.FullName -Raw) -replace "`r", '' -ne (Get-Content -LiteralPath $g -Raw) -replace "`r", '') { $diff++ }
}
"demo round trip: files=$($a.Count) diff=$diff missing=$missing" | Out-File (Join-Path $out 'roundtrip.txt')
# the window: start, wait, screenshot, close
$gui = Join-Path $work '1C_Studio-windows-x86_64.exe'
$env:STUDIO_CONFIG = "$work\config"
$p = Start-Process $gui -PassThru -RedirectStandardError (Join-Path $out 'gui-stderr.txt') -RedirectStandardOutput (Join-Path $out 'gui-stdout.txt')
Start-Sleep 20
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$b = [Windows.Forms.Screen]::PrimaryScreen.Bounds
$bmp = New-Object Drawing.Bitmap $b.Width, $b.Height
[Drawing.Graphics]::FromImage($bmp).CopyFromScreen($b.Location, [Drawing.Point]::Empty, $b.Size)
$bmp.Save((Join-Path $out 'gui.png'))
$alive = -not $p.HasExited
$exit = if ($p.HasExited) { $p.ExitCode } else { 'running' }
$res += [pscustomobject]@{ step = 'gui'; exit = $exit; ms = 20000 }
if ($alive) { Stop-Process $p -Force }
function Shot($name) {
  $b = [Windows.Forms.Screen]::PrimaryScreen.Bounds
  $bmp = New-Object Drawing.Bitmap $b.Width, $b.Height
  [Drawing.Graphics]::FromImage($bmp).CopyFromScreen($b.Location, [Drawing.Point]::Empty, $b.Size)
  $bmp.Save((Join-Path $out "$name.png"))
}
# 1C installed by oem\install.bat: a temp file base per version, the window with it, the client and Designer
$plats = Get-ChildItem 'C:\Program Files\1cv8' -Directory -ErrorAction SilentlyContinue | Where-Object Name -match '^\d+\.\d+\.\d+\.\d+$'
"platforms: $($plats.Name -join ', ')" | Out-File (Join-Path $out 'platforms.txt')
$list = "$work\ibases.v8i"; $lines = @()
foreach ($pl in $plats) {
  $v = $pl.Name; $exe = Join-Path $pl.FullName 'bin\1cv8.exe'
  if (-not (Test-Path $exe)) { continue }
  $base = "$work\base-$v"
  Step "create-$v" { $q = Start-Process $exe -ArgumentList @('CREATEINFOBASE', "File=`"$base`"", '/Out', "$out\create-$v.txt") -Wait -PassThru; $global:LASTEXITCODE = $q.ExitCode }
  $lines += "[Тест $v]", "Connect=File=`"$base`";", "Folder=/", "Version=$v", ""
}
if ($lines) { [IO.File]::WriteAllLines($list, $lines, (New-Object Text.UTF8Encoding $true)) }
$env:ONEC_IBASES = $list
# 1C started by 1C_Studio_cli (as the window does it): as installed (V8DARK_OFF) and with the dark look (v8dark.dll)
foreach ($pl in $plats) {
  $v = $pl.Name
  foreach ($look in @('original', 'dark')) {
    foreach ($mode in @('client', 'designer')) {
      if ($look -eq 'original') { $env:V8DARK_OFF = '1' } else { Remove-Item Env:V8DARK_OFF -ErrorAction SilentlyContinue }
      $a = @('base', 'run', "`"Тест $v`""); if ($mode -eq 'designer') { $a += '--designer' }
      $q = Start-Process $cli -ArgumentList $a -PassThru -RedirectStandardError (Join-Path $out "run-$v-$look-$mode.txt")
      Start-Sleep 45; Shot "1c-$v-$mode-$look"
      $one = Get-Process 1cv8*, 1cv8c* -ErrorAction SilentlyContinue
      $mods = $one | ForEach-Object { $_.Modules } | Where-Object ModuleName -match 'v8dark|cairo' | ForEach-Object ModuleName
      $res += [pscustomobject]@{ step = "1c-$v-$mode-$look"; exit = $(if ($one) { 'running' } else { 'exited' }); ms = 45000; modules = ($mods -join ',') }
      $one | Stop-Process -Force -ErrorAction SilentlyContinue
      Start-Sleep 3
    }
  }
}
Remove-Item Env:V8DARK_OFF -ErrorAction SilentlyContinue
if ($lines) {
  $p2 = Start-Process $gui -PassThru
  Start-Sleep 15; Shot 'gui-bases'
  if (-not $p2.HasExited) { Stop-Process $p2 -Force }
}
$os = (Get-CimInstance Win32_OperatingSystem)
"$($os.Caption) $($os.Version)" | Out-File (Join-Path $out 'os.txt')
$res | Format-Table -AutoSize | Out-String -Width 200 | Out-File (Join-Path $out 'summary.txt')
$res | ConvertTo-Csv -NoTypeInformation | Out-File (Join-Path $out 'summary.csv')
'done' | Out-File (Join-Path $out 'done.txt')
Stop-Transcript
# later runs without reinstalling: the host drops rerun.ps1 into the share, this loop runs it once
if (-not $env:STUDIO_RERUN) {
  $w = @'
while ($true) {
  $r = '\\host.lan\Data\rerun.ps1'
  $run = '\\host.lan\Data\rerun-running.ps1'
  if (Test-Path $r) { Move-Item $r $run -Force; $env:STUDIO_RERUN = '1'; & powershell -NoProfile -ExecutionPolicy Bypass -File $run; Move-Item $run "$r.done" -Force }
  Start-Sleep 20
}
'@
  Get-CimInstance Win32_Process -Filter "CommandLine like '%studio-watch%'" | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
  $w | Out-File C:\studio-watch.ps1 -Encoding utf8
  Start-Process powershell -WindowStyle Hidden -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', 'C:\studio-watch.ps1'
}
