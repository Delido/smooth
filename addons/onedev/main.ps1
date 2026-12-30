# https://docs.onedev.io: projects, issues, pull requests and builds that contain the words. Without words: what was changed last.
$server = Address $settings.server
if (-not $server -or -not $settings.token) { throw 'Settings are missing' }
$auth = @{ Authorization = "Bearer $($settings.token.Trim())" }
$words = ($query -replace '["~\\]', ' ').Trim()

function Ask([string]$What, [string]$Filter, [int]$Most) {
    # Not every token may read everything.
    try { Fetch "$server/~api/${What}?query=$(Encode $Filter)&offset=0&count=$Most" $auth } catch { if ("$_" -match '^40[13]') { $script:denied = "$_" } else { throw } }
}
$paths = @{}
function Project-Path($Id) {
    if (-not $paths.ContainsKey($Id)) { $paths[$Id] = try { (Fetch "$server/~api/projects/$Id" $auth).path } catch { '' } }
    $paths[$Id]
}
function Line($What, [string]$Kind, $Project, [string]$Title, [string]$Glyph) {
    $path = Project-Path $Project
    if (-not $path) { return }
    $url = "$server/$path/~$Kind/$($What.number)"
    $state = if ($What.state) { $What.state } else { $What.status }
    Item $Title "$path #$($What.number) · $state · $(Day $What.submitDate)" $Glyph @((Open-It $url), (Copy-It $url 'Copy the address'), (Copy-It "$path#$($What.number)" 'Copy the number'))
}
$filter = if ($words) { "~$words~" } else { '' }

foreach ($p in Ask 'projects' ("$filter order by `"Last Activity Date`" desc".Trim()) 6) {
    if ($p.id) { $paths[$p.id] = $p.path }
    $url = "$server/$($p.path)"
    Item $p.path $p.description 'folder' @((Open-It $url), (Open-It "$url/~issues" 'Issues'), (Open-It "$url/~builds" 'Builds'), (Copy-It $url 'Copy the address'))
}
foreach ($i in Ask 'issues' $(if ($words) { $filter } else { '"State" is "Open"' }) 8) { Line $i 'issues' $i.projectId $i.title 'todo' }
foreach ($r in Ask 'pulls' $(if ($words) { $filter } else { 'open' }) 6) { Line $r 'pulls' $r.targetProjectId $r.title 'code' }
foreach ($b in Ask 'builds' $filter 6) {
    $glyph = switch ($b.status) { 'SUCCESSFUL' { 'ok' } 'FAILED' { 'bad' } 'TIMED_OUT' { 'bad' } 'CANCELLED' { 'bad' } default { 'wait' } }
    Line $b 'builds' $b.projectId "$($b.jobName) $($b.version)".Trim() $glyph
}
if ($denied -and $paths.Count -eq 0) { throw $denied }
