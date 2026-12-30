# https://docs.github.com/graphql: repositories, pull requests and issues in one question. Without words: what is open and concerns you.
$token = "$($settings.token)".Trim()
# Who uses the program of GitHub has signed in there already.
if (-not $token -and (Get-Command gh.exe -ErrorAction SilentlyContinue)) { $ErrorActionPreference = 'Continue'; $token = "$(gh.exe auth token 2>$null)".Trim(); $ErrorActionPreference = 'Stop' }
if (-not $token) { throw 'Settings are missing' }
$words = ($query -replace '["\\]', ' ').Trim()

$fields = @'
query($a: String!, $b: String!, $c: String!, $r: String!, $more: Boolean!) {
  viewer { repositories(first: 100, orderBy: {field: PUSHED_AT, direction: DESC}, affiliations: [OWNER, COLLABORATOR, ORGANIZATION_MEMBER], ownerAffiliations: [OWNER, COLLABORATOR, ORGANIZATION_MEMBER]) { nodes { ...repo } } }
  a: search(type: ISSUE, first: 10, query: $a) { nodes { ...pull ...issue } }
  b: search(type: ISSUE, first: 10, query: $b) { nodes { ...pull ...issue } }
  c: search(type: ISSUE, first: 10, query: $c) { nodes { ...pull ...issue } }
  r: search(type: REPOSITORY, first: 6, query: $r) @include(if: $more) { nodes { ...repo } }
}
fragment repo on Repository { nameWithOwner description url isPrivate isArchived pushedAt }
fragment pull on PullRequest { kind: __typename title number url state isDraft updatedAt repository { nameWithOwner } commits(last: 1) { nodes { commit { statusCheckRollup { state } } } } }
fragment issue on Issue { kind: __typename title number url state updatedAt repository { nameWithOwner } }
'@
$ask = if ($words) {
    @{ a = "$words is:pr involves:@me sort:updated"; b = "$words is:issue involves:@me sort:updated"; c = "$words is:issue user:@me sort:updated"; r = $words; more = $words.Length -ge 3 }
} else {
    @{ a = 'is:open is:pr author:@me archived:false sort:updated'; b = 'is:open is:pr review-requested:@me archived:false'; c = 'is:open is:issue assignee:@me archived:false sort:updated'; r = 'x'; more = $false }
}
$got = Fetch 'https://api.github.com/graphql' @{ Authorization = "Bearer $token" } 'POST' (ConvertTo-Json -Compress @{ query = $fields; variables = $ask })
if (-not $got.data) { throw $(if ($got.errors) { $got.errors[0].message } else { 'It gave no answer' }) }

$seen = @{}
function Repo($r) {
    if (-not $r.url -or $seen[$r.url]) { return }
    $seen[$r.url] = $true
    $sub = (@($r.description, (Day $r.pushedAt)) | Where-Object { $_ }) -join ' · '
    Item $r.nameWithOwner $sub $(if ($r.isPrivate) { 'key' } else { 'folder' }) @((Open-It $r.url), (Open-It "$($r.url)/issues" 'Issues'), (Open-It "$($r.url)/pulls" 'Pull requests'), (Open-It "$($r.url)/actions" 'Builds'), (Open-It "$($r.url)/releases" 'Releases'), (Copy-It "$($r.url).git" 'Copy the address for git'))
}
function Work($w) {
    if (-not $w.url -or $seen[$w.url]) { return }
    $seen[$w.url] = $true
    $checks = if ($w.kind -eq 'PullRequest') { @($w.commits.nodes)[0].commit.statusCheckRollup.state }
    $glyph = switch ("$checks") { 'SUCCESS' { 'ok' } 'FAILURE' { 'bad' } 'ERROR' { 'bad' } 'PENDING' { 'wait' } default { if ($w.kind -eq 'PullRequest') { 'code' } else { 'todo' } } }
    $state = if ($w.isDraft) { 'draft' } else { "$($w.state)".ToLower() }
    Item $w.title "$($w.repository.nameWithOwner) #$($w.number) · $state · $(Day $w.updatedAt)" $glyph @((Open-It $w.url), (Copy-It $w.url 'Copy the address'), (Copy-It "$($w.repository.nameWithOwner)#$($w.number)" 'Copy the number'))
}
$own = @($got.data.viewer.repositories.nodes)
if ($words) {
    $parts = $words -split '\s+'
    $own = @($own | Where-Object { $t = "$($_.nameWithOwner) $($_.description)"; -not ($parts | Where-Object { $t.IndexOf($_, [StringComparison]::OrdinalIgnoreCase) -lt 0 }) })
    foreach ($r in $own | Select-Object -First 8) { Repo $r }
}
foreach ($w in @($got.data.a.nodes) + @($got.data.b.nodes) + @($got.data.c.nodes)) { Work $w }
if (-not $words) { foreach ($r in $own | Select-Object -First 12) { Repo $r } }
foreach ($r in @($got.data.r.nodes)) { Repo $r }
