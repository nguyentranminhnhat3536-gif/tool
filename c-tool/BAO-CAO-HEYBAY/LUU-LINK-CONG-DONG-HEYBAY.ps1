$ErrorActionPreference = 'Stop'
$OutputEncoding = [System.Text.UTF8Encoding]::new($false)
[Console]::OutputEncoding = $OutputEncoding
$link = (Get-Clipboard -Raw).Trim()
Write-Host "Link dang co trong clipboard: $link"
Write-Host '1. Hoi ve / gia ve    2. Hanh ly / doi ve    3. Ve doan / cong tac    4. Hop tac B2B'
$choice = Read-Host 'Chon chu de sau khi mo link va kiem tra dung bai (1-4)'
if ($choice -notmatch '^[1-4]$') { exit 1 }
$selection = @{ link = $link; topic = $choice }
$selection | ConvertTo-Json -Compress | wsl.exe -d Ubuntu -u ethan -- python3 -B /mnt/c/TOOL/marketing-suite-local/marketing-suite/heybay_community_post.py
exit $LASTEXITCODE
