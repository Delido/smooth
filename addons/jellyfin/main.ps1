# https://api.jellyfin.org: films, series and collections that contain the words. Without words: what was added last.
$server = Address $settings.server
if (-not $server -or -not $settings.key) { throw 'Settings are missing' }
$auth = @{ Authorization = "MediaBrowser Token=`"$($settings.key.Trim())`"" }
# A key belongs to nobody, but the library is always the one of somebody.
$users = @(Fetch "$server/Users" $auth)
$who = @($users | Where-Object { $_.Policy.IsAdministrator }) + $users | Select-Object -First 1
$search = if ($query) { "searchTerm=$(Encode $query)&includeItemTypes=Movie,Series,BoxSet,Episode" } else { 'sortBy=DateCreated&sortOrder=Descending&includeItemTypes=Movie,Series' }
foreach ($i in @((Fetch "$server/Items?userId=$($who.Id)&recursive=true&limit=30&$search" $auth).Items)) {
    $long = if ($i.RunTimeTicks) { "$([Math]::Round($i.RunTimeTicks / 600000000)) min" }
    $stars = if ($i.CommunityRating) { "$([char]0x2605) $([Math]::Round($i.CommunityRating, 1))" }
    $sub = (@($i.SeriesName, $i.ProductionYear, $long, $stars) | Where-Object { $_ }) -join ' · '
    $url = "$server/web/#/details?id=$($i.Id)&serverId=$($i.ServerId)"
    Item $i.Name $sub $(if ($i.UserData.Played) { 'ok' } elseif ($i.Type -eq 'BoxSet') { 'folder' } else { 'E8B2' }) @((Open-It $url), (Copy-It $url 'Copy the address'))
}
