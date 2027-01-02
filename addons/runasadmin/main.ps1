# https://github.com/Delido/makemeadmin: what the children are waiting for, and their computers. Takes the token of the parents, not the one of the computers.
$server = Address $settings.server
if (-not $server -or -not $settings.token) { throw 'Settings are missing' }
$token = $settings.token.Trim()

if ($act) {
    # 'allow 1234', 'cancel PC-NAME' or 'remove PC-NAME', which has the program in $form
    $what, $whom = $act -split ' ', 2
    if ($what -eq 'remove') {
        $null = Fetch "$server/api/parent/remove" @{} 'POST' (ConvertTo-Json -Compress @{ Token = $token; Computer = $whom; Game = $form.app })
        Say 'Done'
    } elseif ($what -eq 'cancel') {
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
    $facts = (Fact 'Reason' $r.reason), (Fact 'User' $r.user), (Fact 'Computer' $r.computer), (Fact 'Asked' (Moment $r.created))
    Item $(if ($r.reason) { $r.reason } else { "$($r.user) ?" }) "$($r.user) · $($r.computer)" 'wait' @((Again "allow $($r.id)" 'Allow for 15 minutes'), (Again "deny $($r.id)" 'Deny'), (Again "allow_always $($r.id)" 'Always allow' 'It may then run as administrator at any time.')) -Section 'Waiting for you' -Tag 'Waiting' -Tone 'wait' -Facts $facts
}
foreach ($d in @($now.devices) | Sort-Object @{ e = { [bool]$_.admin_active }; Descending = $true }, @{ e = { [bool]$_.online }; Descending = $true }, name) {
    $apps = @($d.apps | Where-Object { $_ })
    $do = @(
        if ($d.admin_active) { Again "cancel $($d.name)" 'Take the rights back' }
        Copy-It $d.name 'Copy the name'
        if ($apps) { Again "remove $($d.name)" 'No longer allow a program' -Fields (Field 'app' 'Program' "$($apps[0])" $apps) }
        Open-It $server 'Open in the browser'
    )
    $tag, $tone = if ($d.admin_active) { 'Administrator', 'wait' } elseif ($d.online) { 'On', 'good' } else { 'Off', '' }
    Item $d.name $d.last_seen_text 'server' $do -Section 'Computers' -Tag $tag -Tone $tone -Facts (Fact 'Last seen' $d.last_seen_text), (Fact 'Version' $d.version), (Fact 'Allowed programs' "$($apps.Count)") -Text ($apps -join "`n")
}
