# https://github.com/Delido/makemeadmin: what the children are waiting for, and their computers. Takes the token of the parents, not the one of the computers.
$server = Address $settings.server
if (-not $server -or -not $settings.token) { throw 'Settings are missing' }
$token = $settings.token.Trim()

if ($act) {
    # 'allow 1234' or 'cancel PC-NAME'
    $what, $whom = $act -split ' ', 2
    if ($what -eq 'cancel') {
        $null = Fetch "$server/api/parent/cancel" @{} 'POST' (ConvertTo-Json -Compress @{ Token = $token; Computer = $whom })
        Say 'Done'
    } else {
        $null = Fetch "$server/api/parent/decide" @{} 'POST' (ConvertTo-Json -Compress @{ Token = $token; RequestId = $whom; Action = $what })
        Say $(if ($what -eq 'deny') { 'Denied' } else { 'Allowed' })
    }
    return
}
$now = Fetch "$server/api/parent/overview" @{ 'X-RAA-Token' = $token }
foreach ($r in $now.pending) {
    $sub = (@($r.reason, $r.computer, $(if ($r.created) { [DateTimeOffset]::FromUnixTimeSeconds([long]$r.created).LocalDateTime.ToString('g') })) | Where-Object { $_ }) -join ' · '
    Item "$($r.user) ?" $sub 'wait' @((Again "allow $($r.id)" 'Allow for 15 minutes'), (Again "deny $($r.id)" 'Deny'), (Again "allow_always $($r.id)" 'Always allow'))
}
foreach ($d in $now.devices) {
    $sub = (@($d.last_seen_text, $d.version, (@($d.apps) -join ', ')) | Where-Object { $_ }) -join ' · '
    $do = @(Copy-It $d.name 'Copy the name')
    if ($d.admin_active) { $do = @(Again "cancel $($d.name)" 'Take the rights back') + $do }
    Item $d.name $sub $(if ($d.admin_active) { 'EA18' } elseif ($d.online) { 'ok' } else { 'server' }) $do
}
