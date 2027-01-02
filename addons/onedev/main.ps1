# https://docs.onedev.io: projects, issues, pull requests and builds that contain the words. Without words: what was changed last.
$server = Address $settings.server
if (-not $server -or -not $settings.token) { throw 'Settings are missing' }
$auth = @{ Authorization = "Bearer $($settings.token.Trim())" }
function Json($What) { ConvertTo-Json -Compress -Depth 5 $What }

if ($act) {
    # 'issue 4', 'state 77', 'rebuild 12', 'cancel 12'
    $what, $id = $act -split ' '
    switch ($what) {
        'issue' { $null = Fetch "$server/~api/issues" $auth 'POST' (Json @{ projectId = [long]$id; title = $form.title; description = [string]$form.body; confidential = $false; iterationIds = @(); fields = @{} }) }
        'state' { $null = Fetch "$server/~api/issues/$id/state-transitions" $auth 'POST' (Json @{ state = $form.state; fields = @{}; comment = [string]$form.body }) }
        'rebuild' { $null = Fetch "$server/~api/job-runs/rebuild" $auth 'POST' (Json @{ buildId = [long]$id; reason = 'Smooth' }) }
        'cancel' { $null = Fetch "$server/~api/job-runs/$id" $auth 'DELETE' }
    }
    Say 'Done'
    return
}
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
function New-Issue($Id) { Again "issue $Id" 'New issue' -Fields (Field 'title' 'Title'), (Field 'body' 'Description' -Optional) }
function Issue($i, [string]$Head) {
    $path = Project-Path $i.projectId; if (-not $path) { return }
    $url = "$server/$path/~issues/$($i.number)"
    $open = $i.state -ne 'Closed'
    $facts = (Fact 'Project' $path), (Fact 'Number' "#$($i.number)"), (Fact 'Created' (Moment $i.submitDate)), (Fact 'Last change' $i.lastActivity.description), (Fact 'Changed' (Moment $i.lastActivity.date)), (Fact 'Comments' $(if ($i.commentCount) { $i.commentCount })), (Fact 'Votes' $(if ($i.voteCount) { $i.voteCount }))
    $do = @(
        Open-It $url
        Again "state $($i.id)" 'Change the state' -Fields (Field 'state' 'New state' $(if ($open) { 'Closed' } else { 'Open' }) @(@('Open', 'Still open'), 'In Progress', 'Closed')), (Field 'body' 'Comment' -Optional)
        Go-It "project $($i.projectId) $path" 'Show the project'
        Copy-It $url 'Copy the address'
        Copy-It "$path#$($i.number)" 'Copy the number'
    )
    Item $i.title "$path #$($i.number)" 'todo' $do -Section $Head -Tag $(if ($i.state -eq 'Open') { 'Still open' } else { $i.state }) -Tone $(if ($i.state -eq 'Open') { 'good' } elseif ($open) { 'wait' }) -Facts $facts -Text $i.description
}
function Pull($r, [string]$Head) {
    $path = Project-Path $r.targetProjectId; if (-not $path) { return }
    $url = "$server/$path/~pulls/$($r.number)"
    $tag, $tone = switch ($r.status) { 'OPEN' { 'Still open', 'good' } 'MERGED' { 'Merged', 'accent' } default { 'Closed', 'bad' } }
    $facts = (Fact 'Project' $path), (Fact 'Number' "#$($r.number)"), (Fact 'Branch' "$($r.sourceBranch) > $($r.targetBranch)"), (Fact 'Created' (Moment $r.submitDate)), (Fact 'Last change' $r.lastActivity.description), (Fact 'Changed' (Moment $r.lastActivity.date))
    Item $r.title "$path #$($r.number)" 'code' @((Open-It $url), (Open-It "$url/changes" 'Show the changes'), (Go-It "project $($r.targetProjectId) $path" 'Show the project'), (Copy-It $url 'Copy the address')) -Section $Head -Tag $tag -Tone $tone -Facts $facts -Text $r.description
}
function Build($b, [string]$Head) {
    $path = Project-Path $b.projectId; if (-not $path) { return }
    $url = "$server/$path/~builds/$($b.number)"
    $tag, $tone = switch ($b.status) { 'SUCCESSFUL' { 'Passed', 'good' } 'CANCELLED' { 'Cancelled', '' } { $_ -in 'FAILED', 'TIMED_OUT' } { 'Failed', 'bad' } 'RUNNING' { 'Running', 'wait' } default { 'Waiting', 'wait' } }
    $done = $b.status -in 'SUCCESSFUL', 'CANCELLED', 'FAILED', 'TIMED_OUT'
    $took = if ($b.finishDate -and $b.submitDate) { Long ([datetime]$b.finishDate - [datetime]$b.submitDate).TotalSeconds }
    $facts = (Fact 'Project' $path), (Fact 'Number' "#$($b.number)"), (Fact 'Version' $b.version), (Fact 'Branch' ($b.refName -replace '^refs/(heads|tags)/')), (Fact 'Started' (Moment $b.submitDate)), (Fact 'Duration' $took), (Fact 'Commit' $(if ($b.commitHash) { $b.commitHash.Substring(0, 8) }))
    $do = @(Open-It $url; Open-It "$url/log" 'Show the log'; $(if ($done) { Again "rebuild $($b.id)" 'Run again' } else { Again "cancel $($b.id)" 'Stop' 'Stop it?' }); Go-It "project $($b.projectId) $path" 'Show the project'; Copy-It $url 'Copy the address')
    Item "$($b.jobName) $($b.version)".Trim() "$path #$($b.number)" 'bolt' $do -Section $Head -Tag $tag -Tone $tone -Facts $facts
}
$filter = if ($words) { "~$words~" } else { '' }
$kind, $of, $path = $page -split ' ', 3
if ($kind -eq 'project') {
    $paths[[long]$of] = $path
    $in = "`"Project`" is `"$path`""
    Item 'New issue' '' 'E710' @(New-Issue $of) -Own
    foreach ($i in Ask 'issues' "`"State`" is not `"Closed`" and $in order by `"Last Activity Date`" desc" 30) { Issue $i 'Issues' }
    foreach ($r in Ask 'pulls' "open and `"Target Project`" is `"$path`"" 15) { Pull $r 'Pull requests' }
    foreach ($b in Ask 'builds' $in 15) { Build $b 'Builds' }
    return
}
$alone = [bool]$kind
if (-not $alone -or $kind -eq 'issues') {
    # Without words what is open comes first, and after it what is done.
    if ($words -or -not $alone) { foreach ($i in Ask 'issues' $(if ($words) { "$filter order by `"Last Activity Date`" desc" } else { '"State" is not "Closed" order by "Last Activity Date" desc' }) $(if ($alone) { 50 } else { 10 })) { Issue $i 'Issues' } } else {
        foreach ($i in Ask 'issues' '"State" is not "Closed" order by "Last Activity Date" desc' 50) { Issue $i 'Still open' }
        foreach ($i in Ask 'issues' '"State" is "Closed" order by "Last Activity Date" desc' 15) { Issue $i 'Closed lately' }
    }
}
if (-not $alone -or $kind -eq 'pulls') { foreach ($r in Ask 'pulls' $(if ($words) { $filter } elseif ($alone) { '' } else { 'open' }) $(if ($alone) { 40 } else { 6 })) { Pull $r $(if ($alone) { '' } else { 'Pull requests' }) } }
if (-not $alone -or $kind -eq 'builds') { foreach ($b in Ask 'builds' $filter $(if ($alone) { 40 } else { 6 })) { Build $b $(if ($alone) { '' } else { 'Builds' }) } }
if (-not $alone -or $kind -eq 'projects') {
    foreach ($p in Ask 'projects' ("$filter order by `"Last Activity Date`" desc".Trim()) $(if ($alone) { 100 } else { 8 })) {
        $url = "$server/$($p.path)"
        $do = @(Go-It "project $($p.id) $($p.path)" 'Show what is in it'; Open-It $url 'Open in the browser'; $(if ($p.issueManagement) { New-Issue $p.id }); Open-It "$url/~files" 'Files'; Copy-It $url 'Copy the address')
        Item $p.path '' 'folder' $do -Section $(if ($alone) { '' } else { 'Projects' }) -Facts (Fact 'Name' $p.name), (Fact 'Short name' $p.key), (Fact 'Created' (Moment $p.createDate)) -Text $p.description
    }
}
if ($denied -and $paths.Count -eq 0) { throw $denied }
