[CmdletBinding(DefaultParameterSetName = 'List', SupportsShouldProcess)]
param(
    [Parameter(Mandatory, ParameterSetName = 'Open')]
    [ValidateRange(1, 9223372036854775807)]
    [long]$ProfileId
)

$ErrorActionPreference = 'Stop'
$profileApi = 'http://localhost:55550/backend/profiles'

if ($PSCmdlet.ParameterSetName -eq 'Open') {
    $state = Invoke-RestMethod -Uri "$profileApi/$ProfileId/ws-endpoint" -TimeoutSec 10 -MaximumRedirection 0
    if ($state.success -ne $true) {
        throw "GenLogin could not find profile $ProfileId."
    }
    if ($state.data.wsEndpoint) {
        Write-Output "GenLogin profile $ProfileId is already open."
        return
    }

    if ($PSCmdlet.ShouldProcess("GenLogin profile $ProfileId", 'Open')) {
        $start = Invoke-RestMethod -Method Put -Uri "$profileApi/$ProfileId/start" -TimeoutSec 90 -MaximumRedirection 0
        if ($start.success -ne $true -and -not $start.wsEndpoint -and -not $start.data.wsEndpoint) {
            throw "GenLogin did not confirm the start request for profile $ProfileId."
        }
        Write-Output "GenLogin accepted the start request for profile $ProfileId."
    }
    return
}

$offset = 0
do {
    $page = Invoke-RestMethod -Uri "$($profileApi)?offset=$offset&limit=100" -TimeoutSec 10 -MaximumRedirection 0
    if ($page.success -ne $true) {
        throw 'GenLogin could not list profiles.'
    }

    $page.data.items | ForEach-Object {
        [pscustomobject]@{
            Id = $_.id
            Name = $_.profile_data.name
        }
    }

    $nextOffset = $page.data.pagination.next_offset
    if ($null -ne $nextOffset -and $nextOffset -le $offset) {
        throw 'GenLogin returned an invalid page offset.'
    }
    $offset = $nextOffset
} while ($null -ne $offset)
