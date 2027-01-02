# https://api.jellyfin.org: films, series and collections that contain the words. Without words: what was added last.
$server = Address $settings.server
if (-not $server -or -not $settings.key) { throw 'Settings are missing' }
$auth = @{ Authorization = "MediaBrowser Token=`"$($settings.key.Trim())`"" }
# A key belongs to nobody, but the library is always the one of somebody.
function Who { $users = @(Fetch "$server/Users" $auth); (@($users | Where-Object { $_.Policy.IsAdministrator }) + $users | Select-Object -First 1).Id }

if ($act) {
    # 'seen 12', 'unseen 12', 'play PlayPause session', 'tell session', 'run task', 'stop task', 'scan'
    $what, $w = $act -split ' '; $w = @($w)
    switch ($what) {
        'seen' { $null = Fetch "$server/Users/$(Who)/PlayedItems/$($w[0])" $auth 'POST' }
        'unseen' { $null = Fetch "$server/Users/$(Who)/PlayedItems/$($w[0])" $auth 'DELETE' }
        'play' { $null = Fetch "$server/Sessions/$($w[1])/Playing/$($w[0])" $auth 'POST' }
        'tell' { $null = Fetch "$server/Sessions/$($w[0])/Message" $auth 'POST' (ConvertTo-Json -Compress @{ Header = 'Jellyfin'; Text = $form.text; TimeoutMs = 10000 }) }
        'run' { $null = Fetch "$server/ScheduledTasks/Running/$($w[0])" $auth 'POST' }
        'stop' { $null = Fetch "$server/ScheduledTasks/Running/$($w[0])" $auth 'DELETE' }
    }
    Say 'Done'
    return
}
Pictures $server $auth
function Clock($Ticks) { $t = [TimeSpan]::FromTicks([long]$Ticks); if ($t.TotalHours -ge 1) { '{0}:{1:00}:{2:00}' -f [Math]::Floor($t.TotalHours), $t.Minutes, $t.Seconds } else { '{0}:{1:00}' -f $t.Minutes, $t.Seconds } }
function Poster($i) {
    $id, $tag = if ($i.ImageTags.Primary) { $i.Id, $i.ImageTags.Primary } elseif ($i.SeriesId) { $i.SeriesId, $i.SeriesPrimaryImageTag }
    if ($tag) { "$server/Items/$id/Images/Primary?maxHeight=480&format=Jpg&tag=$tag" } else { '' }
}
function Title($i) { if ($i.Type -eq 'Episode') { 'S{0:00}E{1:00}  {2}' -f [int]$i.ParentIndexNumber, [int]$i.IndexNumber, $i.Name } else { $i.Name } }
function Line($i, [string]$Head = '', [switch]$Inside) {
    $long = if ($i.RunTimeTicks -and $i.Type -ne 'Series') { Long ($i.RunTimeTicks / 10000000) }
    $url = "$server/web/#/details?id=$($i.Id)&serverId=$($i.ServerId)"
    $played = [bool]$i.UserData.Played
    $far = [double]$i.UserData.PlayedPercentage / 100
    $do = @(
        if ($i.Type -eq 'Series') { Go-It "series $($i.Id)" 'Show the episodes' } elseif ($i.Type -eq 'BoxSet') { Go-It "set $($i.Id)" 'Show what is in it' }
        Open-It $url 'Open in Jellyfin'
        if ($played) { Again "unseen $($i.Id)" 'Mark as not watched' } elseif ($i.Type -ne 'BoxSet') { Again "seen $($i.Id)" 'Mark as watched' }
        if ($i.SeriesId -and -not $Inside) { Go-It "series $($i.SeriesId)" 'Show the episodes' }
        Copy-It $url 'Copy the address'
    )
    $facts = @(
        Fact 'Series' $i.SeriesName
        Fact 'Year' $i.ProductionYear
        Fact 'Duration' $long
        Fact 'Watched' $(if ($far) { "$([Math]::Round(100 * $far)) %" }) $far
        Fact 'Not watched yet' $(if ($i.UserData.UnplayedItemCount) { $i.UserData.UnplayedItemCount })
        Fact 'Rating' $(if ($i.CommunityRating) { "$([char]0x2605) $([Math]::Round($i.CommunityRating, 1))" })
        Fact 'Age' $i.OfficialRating
        Fact 'Genre' (@($i.Genres | Select-Object -First 3) -join ', ')
        Fact 'Added' (Day $i.DateCreated)
    )
    $sub = (@($(if (-not $Inside) { $i.SeriesName }), $(if ($i.Type -ne 'Episode') { $i.ProductionYear }), $long) | Where-Object { $_ }) -join ' · '
    $tag, $tone = if ($played) { 'Watched', 'good' } elseif ($far) { "$([Math]::Round(100 * $far)) %", 'accent' } elseif ($i.Type -eq 'Series') { 'Series', '' }
    Item (Title $i) $sub $(if ($i.Type -eq 'BoxSet') { 'folder' } else { 'E8B2' }) $do -Section $Head -Tag $tag -Tone $tone -Picture (Poster $i) -Facts $facts -Text $i.Overview
}
$more = 'fields=Overview,Genres,DateCreated&enableUserData=true&enableImageTypes=Primary'
$kind, $of = $page -split ' '
switch ($kind) {
    'now' {
        $watching = @(Fetch "$server/Sessions?activeWithinSeconds=900" $auth) | Sort-Object { -not $_.NowPlayingItem }
        foreach ($s in $watching) {
            $i = $s.NowPlayingItem
            $about = (Fact 'User' $s.UserName), (Fact 'Device' $s.DeviceName), (Fact 'App' "$($s.Client) $($s.ApplicationVersion)".Trim())
            $say = if ($s.SupportsRemoteControl) { Again "tell $($s.Id)" 'Send a message' -Fields (Field 'text' 'Message') }
            if (-not $i) {
                Item $(if ($s.UserName) { $s.UserName } else { $s.DeviceName }) "$($s.Client) · $($s.DeviceName)" 'person' @($say, (Copy-It $s.DeviceName 'Copy the name')) -Section 'Connected' -Facts ($about + (Fact 'Last seen' (Moment $s.LastActivityDate)))
                continue
            }
            $far = if ($i.RunTimeTicks) { [double]$s.PlayState.PositionTicks / $i.RunTimeTicks }
            $way = switch ($s.PlayState.PlayMethod) { 'Transcode' { 'Converted' } default { 'Direct' } }
            $facts = @(Fact 'Position' "$(Clock $s.PlayState.PositionTicks) / $(Clock $i.RunTimeTicks)" $far) + $about + (Fact 'Transfer' $way) + (Fact 'Series' $i.SeriesName)
            $do = @(Again "play PlayPause $($s.Id)" $(if ($s.PlayState.IsPaused) { 'Go on' } else { 'Pause' }); Again "play Stop $($s.Id)" 'Stop' 'Stop it?'; $say; Open-It "$server/web/#/details?id=$($i.Id)&serverId=$($s.ServerId)" 'Open in Jellyfin')
            Item (Title $i) "$($s.UserName) · $($s.DeviceName)" 'E768' $do -Section 'Playing now' -Tag $(if ($s.PlayState.IsPaused) { 'Paused' } else { 'Playing' }) -Tone $(if ($s.PlayState.IsPaused) { 'wait' } else { 'good' }) -Picture (Poster $i) -Facts $facts -Text $i.Overview
        }
        return
    }
    'tasks' {
        foreach ($t in @(Fetch "$server/ScheduledTasks?isHidden=false" $auth) | Sort-Object { $_.State -eq 'Idle' }, Category, Name) {
            $last = $t.LastExecutionResult
            $tag, $tone = if ($t.State -ne 'Idle') { "$([Math]::Round([double]$t.CurrentProgressPercentage)) %", 'wait' } elseif ($last.Status -eq 'Failed') { 'Failed', 'bad' } elseif ($last.Status -eq 'Completed') { 'OK', 'good' }
            $took = if ($last.EndTimeUtc) { Long ([datetime]$last.EndTimeUtc - [datetime]$last.StartTimeUtc).TotalSeconds }
            $do = if ($t.State -eq 'Idle') { Again "run $($t.Id)" 'Run' } else { Again "stop $($t.Id)" 'Stop' 'Stop it?' }
            Item $t.Name (Moment $last.StartTimeUtc) 'wait' @($do) -Section $t.Category -Tag $tag -Tone $tone -Facts (Fact 'Started' (Moment $last.StartTimeUtc)), (Fact 'Duration' $took) -Text "$($t.Description)`n$($last.ErrorMessage)".Trim()
        }
        return
    }
    'series' { foreach ($i in (Fetch "$server/Shows/$of/Episodes?userId=$(Who)&$more" $auth).Items) { Line $i $i.SeasonName -Inside }; return }
    'set' { foreach ($i in (Fetch "$server/Items?userId=$(Who)&parentId=$of&sortBy=PremiereDate&$more" $auth).Items) { Line $i }; return }
    'resume' { foreach ($i in (Fetch "$server/Users/$(Who)/Items/Resume?mediaTypes=Video&limit=40&$more" $auth).Items) { Line $i }; return }
    'next' { foreach ($i in (Fetch "$server/Shows/NextUp?userId=$(Who)&limit=40&$more" $auth).Items) { Line $i }; return }
}
$search = if ($query) { "searchTerm=$(Encode $query)&includeItemTypes=Movie,Series,BoxSet,Episode" } else { 'sortBy=DateCreated&sortOrder=Descending&includeItemTypes=Movie,Series' }
foreach ($i in @((Fetch "$server/Items?userId=$(Who)&recursive=true&limit=40&$search&$more" $auth).Items)) { Line $i }
