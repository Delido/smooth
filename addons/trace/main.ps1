# The way to a computer like tracert, but all steps at once, and then five questions to each. Without words: the router and the internet.
$tries = 5
function Ask-All([object[]]$To, [int]$Wait) {
    # Each of $To has an address and how many steps the question may take. All of them travel at the same time.
    $tasks = foreach ($t in $To) { [Net.NetworkInformation.Ping]::new().SendPingAsync($t[0], $Wait, [byte[]]::new(32), [Net.NetworkInformation.PingOptions]::new($t[1], $true)) }
    try { [Threading.Tasks.Task]::WaitAll(@($tasks)) } catch { }
    foreach ($t in $tasks) { if ($t.Status -eq 'RanToCompletion') { $t.Result } else { $null } }
}
$path = @()
if ($query) {
    $name = ($query -replace '^\w+://' -replace '[/\s].*$')
    $ip = $null
    if (-not [Net.IPAddress]::TryParse($name, [ref]$ip)) {
        $found = @([Net.Dns]::GetHostAddresses($name))
        $ip = @($found | Where-Object { $_.AddressFamily -eq 'InterNetwork' }) + $found | Select-Object -First 1
    }
    # Twice, because many routers answer only one question a second.
    $steps = @{}
    foreach ($round in 1, 2) {
        $ttl = 0
        foreach ($r in Ask-All @(1..30 | ForEach-Object { , @($ip, $_) }) 1500) { $ttl++; if ($r -and "$($r.Status)" -in 'TtlExpired', 'TimeExceeded', 'Success') { $steps[$ttl] = $r } }
    }
    $end = @($steps.Keys | Where-Object { "$($steps[$_].Status)" -eq 'Success' } | Sort-Object)[0]
    $last = if ($end) { $end } else { ($steps.Keys | Measure-Object -Maximum).Maximum }
    if ($last) { $path = @(foreach ($n in 1..$last) { [pscustomobject]@{ n = $n; ip = $(if ($steps[$n]) { $steps[$n].Address }); name = '' } }) }
    if (-not $end) { $path += [pscustomobject]@{ n = 0; ip = $ip; name = $name } }
} else {
    $router = [Net.NetworkInformation.NetworkInterface]::GetAllNetworkInterfaces() | Where-Object { $_.OperationalStatus -eq 'Up' } | ForEach-Object { $_.GetIPProperties().GatewayAddresses.Address } | Where-Object { $_.AddressFamily -eq 'InterNetwork' -and "$_" -ne '0.0.0.0' } | Select-Object -First 1
    if ($router) { $path += [pscustomobject]@{ n = 0; ip = $router; name = '' } }
    foreach ($a in '1.1.1.1', '8.8.8.8', '9.9.9.9') { $path += [pscustomobject]@{ n = 0; ip = [Net.IPAddress]$a; name = '' } }
}
$there = @($path | Where-Object { $_.ip })
if (-not $there) { return }
$names = @($there | ForEach-Object { [Net.Dns]::GetHostEntryAsync($_.ip) })
$times = @{}
foreach ($round in 1..$tries) {
    if ($round -gt 1) { Start-Sleep -Milliseconds 400 }
    $k = 0
    foreach ($r in Ask-All @($there | ForEach-Object { , @($_.ip, 128) }) 1000) {
        $a = "$($there[$k].ip)"; $k++
        if (-not $times.ContainsKey($a)) { $times[$a] = [Collections.ArrayList]::new() }
        if ($r -and "$($r.Status)" -eq 'Success') { $null = $times[$a].Add($r.RoundtripTime) }
    }
}
for ($k = 0; $k -lt $there.Count; $k++) {
    if (-not $there[$k].name -and $names[$k].Status -eq 'RanToCompletion') { $there[$k].name = $names[$k].Result.HostName }
}
foreach ($h in $path) {
    $n = if ($h.n) { "$($h.n)  " } else { '' }
    if (-not $h.ip) { Item "$n*" '' 'wait'; continue }
    $t = @($times["$($h.ip)"])
    # A router in between may keep silent and still pass everything on. Only at the end that is a loss.
    $goal = -not $h.n -or $h.n -eq $last
    $lost = ($tries - $t.Count) / $tries
    $tag, $tone = if (-not $t.Count) { if ($goal) { 'No answer', 'bad' } else { 'Silent', '' } } else { "$([Math]::Round(($t | Measure-Object -Average).Average)) ms", $(if ($lost) { 'wait' } else { 'good' }) }
    $facts = @(Fact 'Address' "$($h.ip)"; Fact 'Name' $(if ($h.name -ne "$($h.ip)") { $h.name }))
    if ($t.Count) {
        $of = $t | Measure-Object -Average -Minimum -Maximum
        $facts += @(Gap; Fact 'Average' "$([Math]::Round($of.Average)) ms"; Fact 'Fastest' "$($of.Minimum) ms"; Fact 'Slowest' "$($of.Maximum) ms")
    }
    if ($t.Count -or $goal) { $facts += Fact 'Loss' "$([Math]::Round(100 * $lost)) %" $lost }
    $glyph = if ($t.Count -eq $tries) { 'ok' } elseif ($t.Count -or -not $goal) { 'wait' } else { 'bad' }
    $title = if ($h.name -and $h.name -ne "$($h.ip)") { "$n$($h.name)" } else { "$n$($h.ip)" }
    Item $title $(if ($title -ne "$n$($h.ip)") { "$($h.ip)" }) $glyph @((Copy-It "$($h.ip)" 'Copy the address'), (Run-It 'ping.exe' @('-t', "$($h.ip)") 'Keep asking (ping)')) -Tag $tag -Tone $tone -Facts $facts
}
