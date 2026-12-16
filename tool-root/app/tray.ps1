# Marketing Suite System Tray Controller (single-instance, hidden console)
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing

$createdNew = $false
$mutex = New-Object System.Threading.Mutex($true, "Local\MarketingSuiteTraySingleton", [ref]$createdNew)
if (-not $createdNew) {
    exit 0
}

$appDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$iconPath = Join-Path $appDir "marketing-suite.ico"
$launcherPy = Join-Path $appDir "launcher.pyw"
$pythonw = (Get-Command pythonw.exe -ErrorAction SilentlyContinue).Source
if (-not $pythonw) { $pythonw = "pythonw.exe" }

function Run-Launcher([string[]]$extraArgs, [switch]$Wait) {
    $argList = @("`"$launcherPy`"") + $extraArgs
    try {
        $process = Start-Process -FilePath $pythonw -ArgumentList $argList -WindowStyle Hidden -PassThru -Wait:$Wait -ErrorAction Stop
        if ($Wait) { return $process.ExitCode }
    } catch {
        [System.Windows.Forms.MessageBox]::Show($_.Exception.Message, "Marketing Suite") | Out-Null
        if ($Wait) { return 1 }
    }
}

$notify = New-Object System.Windows.Forms.NotifyIcon
if (Test-Path $iconPath) {
    $notify.Icon = New-Object System.Drawing.Icon($iconPath)
} else {
    $notify.Icon = [System.Drawing.SystemIcons]::Application
}
$notify.Text = "Marketing Suite - Dang chay (3462 & 18720)"
$notify.Visible = $true

$menu = New-Object System.Windows.Forms.ContextMenuStrip

$miOpen = New-Object System.Windows.Forms.ToolStripMenuItem "Mo Marketing Suite (3462)"
$miOpen.Font = New-Object System.Drawing.Font($miOpen.Font, [System.Drawing.FontStyle]::Bold)
$miOpen.Add_Click({ Run-Launcher @() })

$miExtBrowser = New-Object System.Windows.Forms.ToolStripMenuItem "Mo Trinh Duyet San Khach (Extension)"
$miExtBrowser.Add_Click({
    $bat = Join-Path (Split-Path -Parent $appDir) "Mo-Trinh-Duyet-San-Khach.bat"
    if (Test-Path $bat) { Start-Process -FilePath "cmd.exe" -ArgumentList @("/c", "`"$bat`"") -WindowStyle Hidden }
})

$miPool = New-Object System.Windows.Forms.ToolStripMenuItem "Xem trang thai AI Pool (18720)"
$miPool.Add_Click({ Start-Process "http://127.0.0.1:18720/pool/status" })

$miRestart = New-Object System.Windows.Forms.ToolStripMenuItem "Khoi dong lai dich vu"
$miRestart.Add_Click({ Run-Launcher @("--restart") })

$miStop = New-Object System.Windows.Forms.ToolStripMenuItem "Tat han Marketing Suite"
$miStop.Add_Click({
    if ((Run-Launcher @("--stop") -Wait) -eq 0) {
        [System.Windows.Forms.Application]::Exit()
    }
})

$menu.Items.Add($miOpen) | Out-Null
$menu.Items.Add($miExtBrowser) | Out-Null
$menu.Items.Add($miPool) | Out-Null
$menu.Items.Add((New-Object System.Windows.Forms.ToolStripSeparator)) | Out-Null
$menu.Items.Add($miRestart) | Out-Null
$menu.Items.Add($miStop) | Out-Null

$notify.ContextMenuStrip = $menu
$notify.Add_DoubleClick({ Run-Launcher @() })

$ctx = New-Object System.Windows.Forms.ApplicationContext
try {
    [System.Windows.Forms.Application]::Run($ctx)
} finally {
    $notify.Visible = $false
    $notify.Dispose()
    $mutex.ReleaseMutex() | Out-Null
    $mutex.Dispose()
}
