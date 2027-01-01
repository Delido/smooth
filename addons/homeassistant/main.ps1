# https://developers.home-assistant.io/docs/api/rest: everything Home Assistant knows, with what can be done with it.
$server = Address $settings.server
if (-not $server -or -not $settings.token) { throw 'Settings are missing' }
$auth = @{ Authorization = "Bearer $($settings.token.Trim())" }

if ($act) {
    # 'light toggle light.kitchen'
    $domain, $service, $entity = $act -split ' ', 3
    $null = Fetch "$server/api/services/$domain/$service" $auth 'POST' (ConvertTo-Json -Compress @{ entity_id = $entity })
    Say 'Done'
    return
}
# The room is not among the states. Only an administrator may ask for it, and it is missed by nobody else.
$rooms = @{}
try {
    $ask = '{% set x = namespace(r=[]) %}{% for s in states %}{% set a = area_name(s.entity_id) %}{% if a %}{% set x.r = x.r + [[s.entity_id, a]] %}{% endif %}{% endfor %}{{ x.r | tojson }}'
    foreach ($p in Fetch "$server/api/template" $auth 'POST' (ConvertTo-Json -Compress @{ template = $ask })) { $rooms[$p[0]] = $p[1] }
} catch { }

$glyphs = @{ light = 'E793'; scene = 'picture'; script = 'bolt'; automation = 'bolt'; person = 'person'; lock = 'key'; media_player = 'E768'; button = 'bolt'; input_button = 'bolt'; climate = 'E9CA' }
$order = 'light', 'switch', 'input_boolean', 'fan', 'cover', 'climate', 'media_player', 'scene', 'script', 'vacuum', 'lock', 'button', 'input_button', 'automation', 'person', 'sensor', 'binary_sensor', 'input_text', 'input_select', 'select', 'timer'
$all = foreach ($s in Fetch "$server/api/states" $auth) {
    $domain = $s.entity_id.Split('.')[0]
    $at = [array]::IndexOf($order, $domain)
    if ($at -ge 0) { [pscustomobject]@{ at = $at; domain = $domain; id = $s.entity_id; is = $s; name = $(if ($s.attributes.friendly_name) { [string]$s.attributes.friendly_name } else { $s.entity_id }) } }
}
foreach ($e in $all | Sort-Object at, name) {
    $id = $e.id
    $state = [string]$e.is.state
    $page = Open-It "$server/history?entity_id=$id" 'Show the history'
    $copy = Copy-It $id 'Copy the name'
    $do = switch -Regex ($e.domain) {
        '^(light|switch|input_boolean|fan)$' { (Again "$_ toggle $id" $(if ($state -eq 'on') { 'Off' } else { 'On' })); break }
        '^cover$' {
            $move = @((Again "cover open_cover $id" 'Open'), (Again "cover close_cover $id" 'Close'))
            if ($state -eq 'open') { [array]::Reverse($move) }
            # Nobody opens the garage by pressing Enter too soon.
            if ($e.is.attributes.device_class -in 'garage', 'gate', 'door') { $page }
            $move; Again "cover stop_cover $id" 'Stop'; break
        }
        '^lock$' { $page; (Again "lock lock $id" 'Lock'); (Again "lock unlock $id" 'Unlock'); break }
        '^media_player$' { (Again "media_player media_play_pause $id" 'Play or pause'); (Again "media_player turn_off $id" 'Off'); break }
        '^scene$' { (Again "scene turn_on $id" 'Start now'); break }
        '^script$' { (Again "script turn_on $id" 'Start now'); break }
        '^vacuum$' { (Again "vacuum start $id" 'Start now'); (Again "vacuum return_to_base $id" 'Back to its base'); break }
        '^(button|input_button)$' { $page; (Again "$_ press $id" 'Press'); break }
        '^automation$' { $page; (Again "automation trigger $id" 'Start now'); (Again "automation toggle $id" $(if ($state -eq 'on') { 'Off' } else { 'On' })); break }
    }
    $do = @($do | Where-Object { $_ })
    if (-not ($do | Where-Object { $_.open })) { $do += $page }
    # A scene has the time it was last used for its state, and a button the time it was pressed.
    if ($e.domain -in 'scene', 'button', 'input_button') { $state = '' }
    if ($state -and $e.is.attributes.unit_of_measurement) { $state += " $($e.is.attributes.unit_of_measurement)" }
    $sub = (@($state, $rooms[$id], $id) | Where-Object { $_ }) -join ' · '
    $glyph = if ($glyphs[$e.domain]) { $glyphs[$e.domain] } elseif ($state -eq 'on') { 'ok' } else { 'E7E8' }
    if ($e.domain -like '*sensor') { $glyph = 'E9D9' }
    # Scenes and buttons have no state worth looking at.
    Item $e.name $sub $glyph @($do + $copy) $(if ($state) { $id })
}
