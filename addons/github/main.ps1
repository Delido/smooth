# https://docs.github.com/graphql and /rest: repositories, pull requests and issues. Without words: what is open and concerns you.
$token = "$($settings.token)".Trim()
# Who uses the program of GitHub has signed in there already.
if (-not $token -and (Get-Command gh.exe -ErrorAction SilentlyContinue)) { $ErrorActionPreference = 'Continue'; $token = "$(gh.exe auth token 2>$null)".Trim(); $ErrorActionPreference = 'Stop' }
if (-not $token) { throw 'Settings are missing' }
$auth = @{ Authorization = "Bearer $token" }
$api = 'https://api.github.com'
function Json($What) { ConvertTo-Json -Compress -Depth 5 $What }

if ($act) {
    # 'issue owner/name', 'comment owner/name 12', 'close owner/name 12', 'merge owner/name 12', 'rerun owner/name 345', 'read 678'
    $what, $w = $act -split ' '; $w = @($w)
    switch ($what) {
        'issue' { $r = Fetch "$api/repos/$($w[0])/issues" $auth 'POST' (Json @{ title = $form.title; body = [string]$form.body }); Say "#$($r.number)"; return }
        'comment' { $null = Fetch "$api/repos/$($w[0])/issues/$($w[1])/comments" $auth 'POST' (Json @{ body = $form.body }) }
        'close' { $null = Fetch "$api/repos/$($w[0])/issues/$($w[1])" $auth 'PATCH' '{"state":"closed"}' }
        'reopen' { $null = Fetch "$api/repos/$($w[0])/issues/$($w[1])" $auth 'PATCH' '{"state":"open"}' }
        'merge' { $null = Fetch "$api/repos/$($w[0])/pulls/$($w[1])/merge" $auth 'PUT' (Json @{ merge_method = $form.how }) }
        'rerun' { $null = Fetch "$api/repos/$($w[0])/actions/runs/$($w[1])/rerun" $auth 'POST' }
        'read' { $null = Fetch "$api/notifications/threads/$($w[0])" $auth 'PATCH' }
    }
    Say 'Done'
    return
}
$words = ($query -replace '["\\]', ' ').Trim()
function Graph([string]$Question, [hashtable]$With) {
    $got = Fetch "$api/graphql" $auth 'POST' (Json @{ query = $Question + $parts; variables = $With })
    if (-not $got.data) { throw $(if ($got.errors) { $got.errors[0].message } else { 'It gave no answer' }) }
    $got.data
}
$parts = @'
fragment repo on Repository { nameWithOwner description url isPrivate isArchived isFork pushedAt stargazerCount forkCount primaryLanguage { name } licenseInfo { spdxId } defaultBranchRef { name } issues(states: OPEN) { totalCount } pullRequests(states: OPEN) { totalCount } latestRelease { tagName publishedAt } owner { avatarUrl(size: 96) } }
fragment pull on PullRequest { kind: __typename title number url state isDraft createdAt updatedAt bodyText additions deletions changedFiles headRefName baseRefName reviewDecision mergeable comments { totalCount } author { login } repository { nameWithOwner } labels(first: 6) { nodes { name } } commits(last: 1) { nodes { commit { statusCheckRollup { state } } } } }
fragment issue on Issue { kind: __typename title number url state createdAt updatedAt bodyText comments { totalCount } author { login } assignees(first: 4) { nodes { login } } repository { nameWithOwner } labels(first: 6) { nodes { name } } }
'@
$parts = "`n$parts"
$seen = @{}
function Work($w, [string]$Head) {
    if (-not $w.url -or $seen[$w.url]) { return }
    $seen[$w.url] = $true
    $repo = $w.repository.nameWithOwner; $at = "$repo $($w.number)"
    $pull = $w.kind -eq 'PullRequest'
    $tag, $tone = switch ("$(if ($w.isDraft -and $w.state -eq 'OPEN') { 'DRAFT' } else { $w.state })") { 'OPEN' { 'Still open', 'good' } 'MERGED' { 'Merged', 'accent' } 'DRAFT' { 'Draft', '' } default { 'Closed', $(if ($pull) { 'bad' } else { '' }) } }
    $checks = if ($pull) { @($w.commits.nodes)[0].commit.statusCheckRollup.state }
    $facts = @(Fact 'Repository' $repo; Fact 'Number' "#$($w.number)"; Fact 'By' $w.author.login)
    if ($pull) {
        $facts += Fact 'Branch' "$($w.headRefName) > $($w.baseRefName)"
        $facts += Fact 'Changes' "+$($w.additions)  -$($w.deletions)"
        $facts += Fact 'Checks' $(switch ("$checks") { 'SUCCESS' { 'Passed' } 'FAILURE' { 'Failed' } 'ERROR' { 'Failed' } 'PENDING' { 'Running' } })
        $facts += Fact 'Review' $(switch ("$($w.reviewDecision)") { 'APPROVED' { 'Approved' } 'CHANGES_REQUESTED' { 'Changes wanted' } 'REVIEW_REQUIRED' { 'Waiting' } })
    } else { $facts += Fact 'Assigned to' (@($w.assignees.nodes.login) -join ', ') }
    $facts += Fact 'Labels' (@($w.labels.nodes.name) -join ', ')
    $facts += Fact 'Comments' $(if ($w.comments.totalCount) { $w.comments.totalCount })
    $facts += Fact 'Changed' (Moment $w.updatedAt)
    $do = @(Open-It $w.url; Again "comment $at" 'Comment' -Fields (Field 'body' 'Comment'))
    if ($w.state -eq 'OPEN') {
        if ($pull -and -not $w.isDraft -and $w.mergeable -eq 'MERGEABLE') { $do += Again "merge $at" 'Merge' '' @(Field 'how' 'How' 'merge' @(@('merge', 'Merge commit'), @('squash', 'Squash'), @('rebase', 'Rebase'))) }
        $do += Again "close $at" 'Close' 'Close it?'
    } elseif ($w.state -eq 'CLOSED') { $do += Again "reopen $at" 'Open again' }
    $do += Go-It "repo $repo" 'Show the repository'
    $do += Copy-It $w.url 'Copy the address'
    $do += Copy-It "$repo#$($w.number)" 'Copy the number'
    $glyph = switch ("$checks") { 'SUCCESS' { 'ok' } 'FAILURE' { 'bad' } 'ERROR' { 'bad' } 'PENDING' { 'wait' } default { if ($pull) { 'code' } else { 'todo' } } }
    Item $w.title "$(($repo -split '/')[1]) #$($w.number)" $glyph $do -Section $Head -Tag $tag -Tone $tone -Facts $facts -Text $w.bodyText
}
function Repo($r, [string]$Head) {
    if (-not $r.url -or $seen[$r.url]) { return }
    $seen[$r.url] = $true
    $facts = @(
        Fact 'Language' $r.primaryLanguage.name
        Fact 'Stars' "$($r.stargazerCount)"
        Fact 'Open issues' "$($r.issues.totalCount)"
        Fact 'Open pull requests' "$($r.pullRequests.totalCount)"
        Fact 'Newest release' $r.latestRelease.tagName
        Fact 'Branch' $r.defaultBranchRef.name
        Fact 'Licence' $r.licenseInfo.spdxId
        Fact 'Changed' (Moment $r.pushedAt)
    )
    $do = @(
        Go-It "repo $($r.nameWithOwner)" 'Show what is in it'
        Open-It $r.url 'Open in the browser'
        Again "issue $($r.nameWithOwner)" 'New issue' -Fields (Field 'title' 'Title'), (Field 'body' 'Description' -Optional)
        Open-It "$($r.url)/releases" 'Releases'
        Open-It "$($r.url)/actions" 'Builds'
        Copy-It "$($r.url).git" 'Copy the address for git'
    )
    Item $r.nameWithOwner '' $(if ($r.isPrivate) { 'key' } else { 'folder' }) $do -Section $Head -Tag $(if ($r.isArchived) { 'Archived' } elseif ($r.isPrivate) { 'Private' } elseif ($r.isFork) { 'Fork' }) -Facts $facts -Text $r.description
}
function Run($r, [string]$Repo) {
    $tag, $tone = if ($r.status -ne 'completed') { 'Running', 'wait' } elseif ($r.conclusion -eq 'success') { 'Passed', 'good' } elseif ($r.conclusion -in 'cancelled', 'skipped') { 'Cancelled', '' } else { 'Failed', 'bad' }
    $do = @(Open-It $r.html_url)
    if ($r.status -eq 'completed') { $do += Again "rerun $Repo $($r.id)" 'Run again' }
    Item $r.display_title "$($r.name) #$($r.run_number)" 'bolt' ($do + (Copy-It $r.html_url 'Copy the address')) -Section 'Builds' -Tag $tag -Tone $tone -Facts (Fact 'Name' $r.name), (Fact 'Branch' $r.head_branch), (Fact 'Started' (Moment $r.created_at)), (Fact 'By' $r.actor.login), (Fact 'Commit' $r.head_sha.Substring(0, 8))
}

$kind, $of = $page -split ' '
if ($kind -eq 'repo') {
    $got = Graph 'query($i: String!, $p: String!) { i: search(type: ISSUE, first: 25, query: $i) { nodes { ...issue } } p: search(type: ISSUE, first: 15, query: $p) { nodes { ...pull } } r: search(type: REPOSITORY, first: 1, query: "x") { nodes { ...repo } } }' @{ i = "repo:$of is:issue is:open sort:updated"; p = "repo:$of is:pr is:open sort:updated" }
    Item 'New issue' '' 'E710' @(Again "issue $of" 'New issue' -Fields (Field 'title' 'Title'), (Field 'body' 'Description' -Optional)) -Own
    foreach ($w in $got.p.nodes) { Work $w 'Pull requests' }
    foreach ($w in $got.i.nodes) { Work $w 'Issues' }
    try { foreach ($r in (Fetch "$api/repos/$of/actions/runs?per_page=10" $auth).workflow_runs) { Run $r "$of" } } catch { }
    return
}
if ($kind -eq 'news') {
    foreach ($n in Fetch "$api/notifications?per_page=50" $auth) {
        $web = if ($n.subject.url) { $n.subject.url -replace '^https://api\.github\.com/repos/', 'https://github.com/' -replace '/pulls/(\d+)$', '/pull/$1' -replace '/releases/\d+$', '/releases' } else { $n.repository.html_url }
        Item $n.subject.title $n.repository.name $(switch ($n.subject.type) { 'PullRequest' { 'code' } 'Issue' { 'todo' } 'Release' { 'E7B8' } default { 'EA8F' } }) @((Open-It $web), (Again "read $($n.id)" 'Mark as read'), (Copy-It $web 'Copy the address')) -Section $n.repository.full_name -Facts (Fact 'Repository' $n.repository.full_name), (Fact 'Type' $n.subject.type), (Fact 'Reason' ($n.reason -replace '_', ' ')), (Fact 'Changed' (Moment $n.updated_at))
    }
    return
}
if ($kind -eq 'pulls' -or $kind -eq 'issues') {
    $is = if ($kind -eq 'pulls') { 'is:pr' } else { 'is:issue' }
    if ($words) {
        $got = Graph 'query($a: String!, $b: String!) { a: search(type: ISSUE, first: 20, query: $a) { nodes { ...pull ...issue } } b: search(type: ISSUE, first: 15, query: $b) { nodes { ...pull ...issue } } r: search(type: REPOSITORY, first: 1, query: "x") { nodes { ...repo } } }' @{ a = "$words $is involves:@me sort:updated"; b = "$words $is" }
        foreach ($w in $got.a.nodes) { Work $w 'Yours' }
        foreach ($w in $got.b.nodes) { Work $w 'Everywhere' }
    } else {
        $got = Graph 'query($a: String!, $b: String!, $c: String!) { a: search(type: ISSUE, first: 20, query: $a) { nodes { ...pull ...issue } } b: search(type: ISSUE, first: 20, query: $b) { nodes { ...pull ...issue } } c: search(type: ISSUE, first: 15, query: $c) { nodes { ...pull ...issue } } r: search(type: REPOSITORY, first: 1, query: "x") { nodes { ...repo } } }' @{ a = "$is is:open author:@me archived:false sort:updated"; b = "$is is:open $(if ($kind -eq 'pulls') { 'review-requested:@me' } else { 'assignee:@me' }) archived:false sort:updated"; c = "$is is:closed involves:@me sort:updated" }
        foreach ($w in $got.b.nodes) { Work $w 'Waiting for you' }
        foreach ($w in $got.a.nodes) { Work $w 'Yours' }
        foreach ($w in $got.c.nodes) { Work $w 'Closed lately' }
    }
    return
}
$own = 'viewer { repositories(first: 100, orderBy: {field: PUSHED_AT, direction: DESC}, affiliations: [OWNER, COLLABORATOR, ORGANIZATION_MEMBER], ownerAffiliations: [OWNER, COLLABORATOR, ORGANIZATION_MEMBER]) { nodes { ...repo } } }'
$got = Graph ('query($a: String!, $b: String!, $c: String!, $r: String!, $more: Boolean!) { ' + $own + ' a: search(type: ISSUE, first: 10, query: $a) { nodes { ...pull ...issue } } b: search(type: ISSUE, first: 10, query: $b) { nodes { ...pull ...issue } } c: search(type: ISSUE, first: 10, query: $c) { nodes { ...pull ...issue } } r: search(type: REPOSITORY, first: 15, query: $r) @include(if: $more) { nodes { ...repo } } }') $(if ($words) {
    @{ a = "$words is:pr involves:@me sort:updated"; b = "$words is:issue involves:@me sort:updated"; c = "$words is:issue user:@me sort:updated"; r = $words; more = $words.Length -ge 3 }
} else {
    @{ a = 'is:open is:pr author:@me archived:false sort:updated'; b = 'is:open is:pr review-requested:@me archived:false'; c = 'is:open is:issue assignee:@me archived:false sort:updated'; r = 'x'; more = $false }
})
$mine = @($got.viewer.repositories.nodes)
if ($words) {
    $each = $words -split '\s+'
    $mine = @($mine | Where-Object { $t = "$($_.nameWithOwner) $($_.description)"; -not ($each | Where-Object { $t.IndexOf($_, [StringComparison]::OrdinalIgnoreCase) -lt 0 }) })
}
if ($kind -ne 'repos') { foreach ($w in @($got.b.nodes) + @($got.a.nodes) + @($got.c.nodes)) { Work $w $(if ($words) { 'Found' } else { 'Waiting for you' }) } }
foreach ($r in $mine | Select-Object -First $(if ($kind -eq 'repos') { 100 } else { 15 })) { Repo $r 'Your repositories' }
foreach ($r in @($got.r.nodes)) { Repo $r 'Everywhere' }
