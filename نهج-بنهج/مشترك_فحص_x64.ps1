# أدوات مشتركة لفحوص x64 بـPowerShell 5.1 (بلا بايثون ولا Rust). بيتحمّل بـ«. مشترك_فحص_x64.ps1».
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = New-Object Text.UTF8Encoding $false
$utf8 = New-Object Text.UTF8Encoding $false

function Resolve-Full($path) { $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($path) }

# بيشغّل ملف وبيرجّع رمز الخروج و stdout (بايتات) و stderr (نص). Code = $null إذا خلصت المهلة.
# المهلة بتوقّف العملية اللي شغّلناها إحنا بس.
function Invoke-Exe([string]$Exe, [string[]]$Arguments = @(), [string]$Directory = '', [int]$Seconds = 60) {
    $info = New-Object Diagnostics.ProcessStartInfo
    $info.FileName = $Exe
    $info.Arguments = (@($Arguments | ForEach-Object { '"' + ($_ -replace '(\\+)$', '$1$1') + '"' }) -join ' ')
    if ($Directory) { $info.WorkingDirectory = $Directory }
    $info.UseShellExecute = $false
    $info.CreateNoWindow = $true
    $info.RedirectStandardInput = $true
    $info.RedirectStandardOutput = $true
    $info.RedirectStandardError = $true
    $process = [Diagnostics.Process]::Start($info)
    $process.StandardInput.Close()
    $out = New-Object IO.MemoryStream
    $err = New-Object IO.MemoryStream
    $outTask = $process.StandardOutput.BaseStream.CopyToAsync($out)
    $errTask = $process.StandardError.BaseStream.CopyToAsync($err)
    $code = $null
    if ($process.WaitForExit($Seconds * 1000)) { $code = $process.ExitCode }
    else { $process.Kill(); $process.WaitForExit() }
    $outTask.Wait()
    $errTask.Wait()
    $process.Dispose()
    [pscustomobject]@{ Code = $code; Out = [byte[]]$out.ToArray(); Err = $utf8.GetString($err.ToArray()) }
}

function Test-SameBytes([byte[]]$a, [byte[]]$b) { [Convert]::ToBase64String($a) -ceq [Convert]::ToBase64String($b) }
