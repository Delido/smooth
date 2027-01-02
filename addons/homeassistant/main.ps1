# https://developers.home-assistant.io/docs/api/rest: everything Home Assistant knows, with what can be done with it.
$server = Address $settings.server
if (-not $server -or -not $settings.token) { throw 'Settings are missing' }
$auth = @{ Authorization = "Bearer $($settings.token.Trim())" }
Pictures $server $auth
function Json($What) { ConvertTo-Json -Compress -Depth 5 $What }
# What a thermostat does, in words.
$modes = @{ heat = 'Heating'; heating = 'Heating'; preheating = 'Heating'; cool = 'Cooling'; cooling = 'Cooling'; heat_cool = 'Automatic'; auto = 'Automatic'; dry = 'Drying'; drying = 'Drying'; fan_only = 'Only the fan'; fan = 'Only the fan'; off = 'Off'; idle = 'Idle'; defrosting = 'Defrosting' }
function Mode([string]$Of) { if ($modes[$Of]) { $modes[$Of] } else { $Of } }
# What is done later: a service, and what it is told besides the name of the thing.
function Call([string]$Service, [string]$Id, [string]$Name, [hashtable]$With = @{}, [string]$Sure = '', [object[]]$Fields = @()) {
    $With.entity_id = $Id
    Again "call $Service $(Json $With)" $Name $Sure $Fields
}

if ($act) {
    # 'call light.turn_on {"entity_id":"light.kitchen"}' or 'say Turn on the light'
    $what, $rest = $act -split ' ', 2
    if ($what -eq 'say') {
        $r = Fetch "$server/api/conversation/process" $auth 'POST' (Json @{ text = $rest; language = $in.language })
        $t = [string]$r.response.speech.plain.speech
        Say $(if ($t) { $t } else { 'Done' })
        return
    }
    $service, $with = $rest -split ' ', 2
    if ($form -and $null -ne $form.value) {
        $with = $with | ConvertFrom-Json
        $number = 0.0
        $v = ([string]$form.value).Replace(',', '.')
        $v = if ($service -like '*number.*' -and [double]::TryParse($v, 'Float', [cultureinfo]::InvariantCulture, [ref]$number)) { $number } else { [string]$form.value }
        $with | Add-Member value $v
        $with = Json $with
    }
    $null = Fetch "$server/api/services/$($service.Replace('.', '/'))" $auth 'POST' $with
    Say 'Done'
    return
}
if ($page -eq 'assist') {
    if ($query) { Item $query '' 'E720' @(Again "say $query" 'Say it') } else { Item 'Write what you would say to your home' '' 'E720' -Own }
    return
}

# One thing and what it can be set to: 'set light.kitchen brightness'.
$way, $id, $what = $page -split ' '
if ($way -eq 'set') {
    $s = Fetch "$server/api/states/$id" $auth
    $a = $s.attributes
    $domain = $id.Split('.')[0]
    function Choice([string]$Title, [string]$Service, [hashtable]$With, [bool]$Now, [string]$Sub = '') {
        Item $Title $Sub $(if ($Now) { 'ok' } else { 'E7E8' }) @(Call $Service $id 'Choose' $With) -Tag $(if ($Now) { 'Now' }) -Tone 'accent' -Own
    }
    switch ($what) {
        'brightness' { $now = [Math]::Round([double]$a.brightness / 2.55); foreach ($n in 100, 90, 80, 70, 60, 50, 40, 30, 20, 10, 5, 1) { Choice "$n %" 'light.turn_on' @{ brightness_pct = $n } ($now -eq $n) } }
        'warmth' { foreach ($k in @('Candle light', 2200), @('Warm', 2700), @('Neutral', 4000), @('Cool', 5000), @('Daylight', 6500)) { Choice $k[0] 'light.turn_on' @{ color_temp_kelvin = $k[1] } ([Math]::Abs([double]$a.color_temp_kelvin - $k[1]) -lt 150) "$($k[1]) K" } }
        'colour' { foreach ($c in @('Red', 255, 0, 0), @('Orange', 255, 120, 0), @('Yellow', 255, 210, 0), @('Green', 0, 255, 0), @('Turquoise', 0, 255, 200), @('Blue', 0, 0, 255), @('Purple', 150, 0, 255), @('Pink', 255, 60, 160), @('White', 255, 255, 255)) { Choice $c[0] 'light.turn_on' @{ rgb_color = $c[1..3] } ((@($a.rgb_color) -join ',') -eq ($c[1..3] -join ',')) } }
        'temperature' {
            $step = if ($a.target_temp_step) { [double]$a.target_temp_step } else { 0.5 }
            $low = if ($a.min_temp) { [double]$a.min_temp } else { 5 }; $high = if ($a.max_temp) { [double]$a.max_temp } else { 30 }
            # Near to what it is now: nobody goes through all of them from the top.
            foreach ($t in @(for ($t = $low; $t -le $high -and $t -lt $low + 400 * $step; $t += $step) { $t }) | Sort-Object { [Math]::Abs($_ - [double]$a.temperature) }, { $_ }) { Choice ('{0:0.#} °' -f $t) 'climate.set_temperature' @{ temperature = $t } ($t -eq $a.temperature) }
        }
        'mode' { foreach ($m in $a.hvac_modes) { Choice (Mode $m) 'climate.set_hvac_mode' @{ hvac_mode = $m } ($m -eq $s.state) } }
        'preset' { foreach ($m in $a.preset_modes) { Choice $m "$domain.set_preset_mode" @{ preset_mode = $m } ($m -eq $a.preset_mode) } }
        'position' { foreach ($n in 100, 90, 80, 75, 70, 60, 50, 40, 30, 25, 20, 10, 0) { Choice "$n %" 'cover.set_cover_position' @{ position = $n } ($a.current_position -eq $n) } }
        'speed' { foreach ($n in 100, 80, 66, 50, 33, 20, 10) { Choice "$n %" 'fan.set_percentage' @{ percentage = $n } ($a.percentage -eq $n) } }
        'volume' { foreach ($n in 100, 90, 80, 70, 60, 50, 40, 30, 25, 20, 15, 10, 5, 0) { Choice "$n %" 'media_player.volume_set' @{ volume_level = $n / 100 } ([Math]::Round(100 * [double]$a.volume_level) -eq $n) } }
        'source' { foreach ($m in $a.source_list) { Choice $m 'media_player.select_source' @{ source = $m } ($m -eq $a.source) } }
        'option' { foreach ($m in $a.options) { Choice $m "$domain.select_option" @{ option = $m } ($m -eq $s.state) } }
    }
    return
}

# The room is not among the states. Only an administrator may ask for it, and it is missed by nobody else.
$rooms = @{}
try {
    $ask = '{% set x = namespace(r=[]) %}{% for s in states %}{% set a = area_name(s.entity_id) %}{% if a %}{% set x.r = x.r + [[s.entity_id, a]] %}{% endif %}{% endfor %}{{ x.r | tojson }}'
    foreach ($p in Fetch "$server/api/template" $auth 'POST' (Json @{ template = $ask })) { $rooms[$p[0]] = $p[1] }
} catch { }

$glyphs = @{ light = 'E793'; scene = 'picture'; script = 'bolt'; automation = 'bolt'; person = 'person'; lock = 'key'; media_player = 'E768'; button = 'bolt'; input_button = 'bolt'; climate = 'E9CA'; sensor = 'E9D9'; binary_sensor = 'E9D9'; update = 'E896'; timer = 'wait' }
$heads = [ordered]@{ light = 'Lights'; switch = 'Switches'; input_boolean = 'Switches'; fan = 'Fans'; cover = 'Blinds'; climate = 'Climate'; media_player = 'Media'; scene = 'Scenes'; script = 'Scripts'; vacuum = 'Vacuum cleaners'; lock = 'Locks'; button = 'Buttons'; input_button = 'Buttons'; input_select = 'Choices'; select = 'Choices'; input_number = 'Numbers'; number = 'Numbers'; input_text = 'Texts'; text = 'Texts'; timer = 'Timers'; automation = 'Automations'; person = 'People'; update = 'Updates'; binary_sensor = 'Sensors'; sensor = 'Sensors' }
$order = @($heads.Keys)
$lists = @{ light = @('light'); climate = @('climate', 'fan'); cover = @('cover', 'lock'); media = @('media_player'); scene = @('scene', 'script', 'automation'); sensor = @('sensor', 'binary_sensor'); battery = @('sensor') }
$wanted = if ($lists[$page]) { $lists[$page] } else { $order }

$all = foreach ($s in Fetch "$server/api/states" $auth) {
    $domain = $s.entity_id.Split('.')[0]
    if ($domain -notin $wanted -or ($page -eq 'battery' -and $s.attributes.device_class -ne 'battery') -or ($domain -eq 'update' -and $s.state -ne 'on')) { continue }
    $room = [string]$rooms[$s.entity_id]
    $sort = if ($page -eq 'battery') { $n = 101.0; $null = [double]::TryParse($s.state, 'Float', [cultureinfo]::InvariantCulture, [ref]$n); $n } elseif ($page -and $page -ne 'scene') { if ($room) { $room } else { [string][char]0xFFFF } } else { [array]::IndexOf($order, $domain) }
    [pscustomobject]@{ sort = $sort; domain = $domain; room = $room; id = $s.entity_id; is = $s; name = $(if ($s.attributes.friendly_name) { [string]$s.attributes.friendly_name } else { $s.entity_id }) }
}
$comma = [cultureinfo]::CurrentCulture.NumberFormat.NumberDecimalSeparator
foreach ($e in $all | Sort-Object sort, name) {
    $id = $e.id; $a = $e.is.attributes
    $state = [string]$e.is.state
    $gone = $state -in 'unavailable', 'unknown'
    $flip = if ($state -eq 'on') { 'Off' } else { 'On' }
    $history = Open-It "$server/history?entity_id=$id" 'Show the history'
    $do = switch -Regex ($e.domain) {
        '^light$' {
            Call 'light.toggle' $id $flip
            $can = @($a.supported_color_modes)
            if ($can | Where-Object { $_ -ne 'onoff' }) { Go-It "set $id brightness" 'Brightness' }
            if ($can -contains 'color_temp') { Go-It "set $id warmth" 'Warm or cool' }
            if ($can | Where-Object { $_ -in 'hs', 'rgb', 'rgbw', 'rgbww', 'xy' }) { Go-It "set $id colour" 'Colour' }
            break
        }
        '^(switch|input_boolean)$' { Call "$($e.domain).toggle" $id $flip; break }
        '^fan$' { Call 'fan.toggle' $id $flip; if ($null -ne $a.percentage) { Go-It "set $id speed" 'Speed' }; if ($a.preset_modes) { Go-It "set $id preset" 'Programme' }; break }
        '^climate$' { Go-It "set $id temperature" 'Temperature'; Go-It "set $id mode" 'Mode'; if ($a.preset_modes) { Go-It "set $id preset" 'Programme' }; break }
        '^cover$' {
            $move = @((Call 'cover.open_cover' $id 'Open'), (Call 'cover.close_cover' $id 'Close'))
            if ($state -eq 'open') { [array]::Reverse($move) }
            # Nobody opens the garage by pressing Enter too soon.
            if ($a.device_class -in 'garage', 'gate', 'door') { $history }
            $move; Call 'cover.stop_cover' $id 'Stop'
            if ($null -ne $a.current_position) { Go-It "set $id position" 'Position' }
            break
        }
        '^lock$' { $history; Call 'lock.lock' $id 'Lock'; Call 'lock.unlock' $id 'Unlock' @{} 'Unlock it?'; break }
        '^media_player$' {
            Call 'media_player.media_play_pause' $id 'Play or pause'; Call 'media_player.media_next_track' $id 'Next'; Call 'media_player.media_previous_track' $id 'Previous'
            if ($null -ne $a.volume_level) { Go-It "set $id volume" 'Volume' }
            if ($a.source_list) { Go-It "set $id source" 'Source' }
            Call 'media_player.toggle' $id $(if ($state -eq 'off') { 'On' } else { 'Off' }); break
        }
        '^(scene|script)$' { Call "$($e.domain).turn_on" $id 'Start now'; break }
        '^vacuum$' { Call 'vacuum.start' $id 'Start now'; Call 'vacuum.pause' $id 'Pause'; Call 'vacuum.return_to_base' $id 'Back to its base'; break }
        '^(button|input_button)$' { $history; Call "$($e.domain).press" $id 'Press'; break }
        '^automation$' { $history; Call 'automation.trigger' $id 'Start now'; Call 'automation.toggle' $id $flip; break }
        '^(select|input_select)$' { Go-It "set $id option" 'Choose'; break }
        '^(number|input_number|text|input_text)$' { Call "$($e.domain).set_value" $id 'Change' @{} '' @(Field 'value' 'New value' ($state -replace '\.', $comma)); break }
        '^timer$' { Call 'timer.start' $id 'Start now'; Call 'timer.cancel' $id 'Stop'; break }
        '^update$' { if ($a.release_url) { Open-It $a.release_url 'What is new' }; Call 'update.install' $id 'Update now' @{} 'Install the update?'; Call 'update.skip' $id 'Skip this version'; break }
    }
    if (-not ($do | Where-Object { $_.open -eq $history.open })) { $do = @($do) + $history }
    # A scene has the time it was last used for its state, and a button the time it was pressed.
    $quiet = $e.domain -in 'scene', 'button', 'input_button'
    $number = 0.0
    $said = if ($quiet) { '' } elseif ([double]::TryParse($state, 'Float', [cultureinfo]::InvariantCulture, [ref]$number)) { ("$('{0:0.##}' -f $number) $($a.unit_of_measurement)").Trim() } else { $state }
    $opens = $a.device_class -in 'door', 'window', 'garage_door', 'opening'
    $tag = switch ($state) { 'on' { if ($opens) { 'Opened' } else { 'On' } } 'off' { if ($opens) { 'Closed' } else { 'Off' } } 'open' { 'Opened' } 'closed' { 'Closed' } 'home' { 'At home' } 'not_home' { 'Away' } 'unavailable' { 'Not reachable' } 'unknown' { 'Unknown' } 'playing' { 'Playing' } 'paused' { 'Paused' } 'idle' { 'Idle' } 'locked' { 'Locked' } 'unlocked' { 'Unlocked' } default { if ($e.domain -eq 'climate') { Mode $state } else { $said } } }
    if ($quiet) { $tag = '' }
    if ($tag.Length -gt 22) { $tag = $tag.Substring(0, 21) + [char]0x2026 }
    $tone = if ($gone) { 'bad' } elseif ($page -eq 'battery') { if ($number -le 15) { 'bad' } elseif ($number -le 30) { 'wait' } else { 'good' } } elseif ($state -in 'on', 'playing', 'home', 'heat', 'cool', 'heat_cool', 'auto') { 'good' } elseif ($state -in 'open', 'unlocked') { 'wait' } else { '' }

    $facts = @(Fact 'State' $tag $(if ($a.device_class -eq 'battery' -and $number) { $number / 100 }))
    if ($a.brightness) { $facts += Fact 'Brightness' "$([Math]::Round($a.brightness / 2.55)) %" ($a.brightness / 255) }
    if ($a.color_temp_kelvin) { $facts += Fact 'Colour temperature' "$($a.color_temp_kelvin) K" }
    if ($null -ne $a.current_temperature) { $facts += Fact 'Measured' "$('{0:0.#}' -f $a.current_temperature) °" }
    if ($e.domain -eq 'climate' -and $null -ne $a.temperature) { $facts += Fact 'Wanted' "$('{0:0.#}' -f $a.temperature) °" }
    if ($a.hvac_action) { $facts += Fact 'Right now' (Mode $a.hvac_action) }
    if ($null -ne $a.current_humidity) { $facts += Fact 'Humidity' "$($a.current_humidity) %" }
    if ($null -ne $a.current_position) { $facts += Fact 'Position' "$($a.current_position) %" ($a.current_position / 100) }
    if ($null -ne $a.percentage) { $facts += Fact 'Speed' "$($a.percentage) %" ($a.percentage / 100) }
    if ($e.domain -eq 'media_player') { $facts += @(Fact 'Title' $a.media_title; Fact 'Artist' $a.media_artist; Fact 'Source' $a.source); if ($null -ne $a.volume_level) { $facts += Fact 'Volume' "$([Math]::Round(100 * $a.volume_level)) %" $a.volume_level } }
    if ($e.domain -eq 'update') { $facts += @(Fact 'Installed' $a.installed_version; Fact 'Newest' $a.latest_version) }
    $facts += Gap
    $facts += Fact 'Room' $e.room
    $facts += Fact 'Changed' (Moment $e.is.last_changed)
    if ($a.last_triggered) { $facts += Fact 'Last started' (Moment $a.last_triggered) }
    $facts += Fact 'Name' $id
    $picture = [string]$a.entity_picture
    if ($picture.StartsWith('/')) { $picture = "$server$picture" }
    $glyph = if ($glyphs[$e.domain]) { $glyphs[$e.domain] } elseif ($state -eq 'on') { 'ok' } else { 'E7E8' }
    $head = if ($page -eq 'battery') { '' } elseif ($page -and $page -ne 'scene') { if ($e.room) { $e.room } else { 'Without a room' } } else { $heads[$e.domain] }
    $sub = if ($e.domain -eq 'media_player' -and $a.media_title) { $a.media_title } elseif (-not $head -or $head -ne $e.room) { $e.room }
    # Scenes and buttons have no state worth looking at.
    Item $e.name $sub $glyph ($do + (Copy-It $id 'Copy the name')) $(if (-not $quiet) { $id }) -Section $head -Tag $tag -Tone $tone -Picture $(if ($e.domain -in 'media_player', 'person') { $picture }) -Facts $facts -Text $(if ($e.domain -eq 'update') { $a.release_summary })
}
