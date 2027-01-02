# Runs the main.ps1 of an add-on for Smooth: reads the question, offers a few words to answer with, and passes the answer on.
# Whatever main.ps1 returns with Item is shown in the search. Works in Windows PowerShell 5.1 and in PowerShell 7.
param([Parameter(Mandatory)][string]$Main)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$utf8 = [Text.UTF8Encoding]::new($false)

function Send-Answer($Answer) {
    $bytes = $utf8.GetBytes((ConvertTo-Json -InputObject $Answer -Depth 12 -Compress))
    $out = [Console]::OpenStandardOutput()
    $out.Write($bytes, 0, $bytes.Length)
    $out.Flush()
}
# A line in the search. -Do takes what can be done with it; the first is what Enter does.
# -Section is the heading it stands under, -Tag a word at its end with -Tone good, bad, wait or accent. While it is chosen,
# -Own says that the title is a word of the add-on, which Smooth may translate, and not one of the user.
# -Picture (a file or an address), -Facts (made with Fact and Gap) and -Text are shown next to the list.
function Item([string]$Title, [string]$Sub = '', [string]$Glyph = '', [object[]]$Do = @(), [string]$Watch = '', [string]$Section = '', [string]$Tag = '', [string]$Tone = '', [string]$Picture = '', [object[]]$Facts = @(), [string]$Text = '', [switch]$Own) {
    $i = @{ title = $Title; sub = $Sub; glyph = $Glyph; do = @($Do | Where-Object { $_ }) }
    if ($Watch) { $i.watch = $Watch }
    if ($Section) { $i.section = $Section }
    if ($Tag) { $i.tag = $Tag; $i.tone = $Tone }
    if ($Picture) { $i.picture = $Picture }
    if ($Facts) { $i.facts = @($Facts | Where-Object { $_ }) }
    if ($Text) { $i.text = $Text }
    if ($Own) { $i.own = $true }
    [pscustomobject]$i
}
# A line of what is known about an item; nothing if there is no value. -Part, 0 to 1, is drawn as a bar.
function Fact([string]$Name, [string]$Value, $Part = $null) {
    if ($Value) { if ($null -ne $Part) { @{ name = $Name; value = $Value; part = [double]$Part } } else { @{ name = $Name; value = $Value } } }
}
function Gap { @{ name = '' } }
# A page, a file or a folder.
function Open-It([string]$What, [string]$Name = 'Open') { [pscustomobject]@{ name = $Name; open = $What } }
function Copy-It([string]$Text, [string]$Name = 'Copy') { [pscustomobject]@{ name = $Name; copy = $Text } }
function Run-It([string]$Program, [string[]]$Arguments = @(), [string]$Name = 'Run') { [pscustomobject]@{ name = $Name; run = $Program; args = @($Arguments) } }
# Opens another list: the script is called with these words in $page.
function Go-It([string]$Page, [string]$Name = 'Open') { [pscustomobject]@{ name = $Name; page = $Page } }
# Calls this script again, with these words in $act. -Sure is a question that is asked before, and -Fields, made with Field,
# are filled in before; then they are in $form.
function Again([string]$Words, [string]$Name, [string]$Sure = '', [object[]]$Fields = @()) {
    $d = @{ name = $Name; again = $Words }
    if ($Sure) { $d.sure = $Sure }
    if ($Fields) { $d.fields = @($Fields) }
    [pscustomobject]$d
}
# -Options are values, or pairs of a value and what it is called: @(@('1', 'One'), @('2', 'Two')).
function Field([string]$Key, [string]$Name, [string]$Value = '', [object[]]$Options = @(), [switch]$Optional) {
    $f = @{ key = $Key; name = $Name; value = $Value; optional = [bool]$Optional }
    if ($Options) { $f.options = @($Options) }
    [pscustomobject]$f
}
# Pictures whose address begins with $Base are asked for with these headers.
function Pictures([string]$Base, [hashtable]$Headers) { $script:smoothShown = @{ base = $Base.TrimEnd('/') + '/'; headers = $Headers } }
# After something was done: a sentence for the user.
function Say([string]$Text) { $script:smoothSaid = $Text }
# Asks a web service and returns what its JSON says. -Fingerprint (SHA-256) is for one with a certificate of its own making:
# then that certificate is taken, and no other.
function Fetch([string]$Url, [hashtable]$Headers = @{}, [string]$Method = 'GET', $Body = '', [string]$Fingerprint = '', [string]$Type = 'application/json') {
    # Whatever Windows thinks right: some servers speak nothing older than TLS 1.3.
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::SystemDefault
    $r = [Net.HttpWebRequest]::Create($Url)
    $r.Method = $Method
    $r.Timeout = 10000
    $r.Accept = 'application/json'
    $r.UserAgent = 'Smooth'
    $print = ($Fingerprint -replace '[^0-9A-Fa-f]').ToUpper()
    $seen = @{ other = $false }
    if ($print) {
        $r.ServerCertificateValidationCallback = {
            param($from, $certificate, $chain, $errors)
            $sha = [Security.Cryptography.SHA256]::Create()
            $seen.other = [BitConverter]::ToString($sha.ComputeHash($certificate.GetRawCertData())).Replace('-', '') -ne $print
            -not $seen.other
        }.GetNewClosure()
    }
    foreach ($h in $Headers.Keys) { $r.Headers[$h] = $Headers[$h] }
    try {
        if ($Body) {
            $r.ContentType = $Type
            $b = if ($Body -is [byte[]]) { $r.Timeout = 120000; $Body } else { $utf8.GetBytes([string]$Body) }
            $s = $r.GetRequestStream(); $s.Write($b, 0, $b.Length); $s.Close()
        }
        $a = $r.GetResponse()
    } catch {
        if ($seen.other) { throw 'The certificate has another fingerprint' }
        # The reason itself, without what PowerShell says around it.
        $e = $_.Exception
        while ($e.InnerException -and $e -isnot [Net.WebException]) { $e = $e.InnerException }
        if ($e.Response) { throw "$([int]$e.Response.StatusCode) $($e.Response.StatusDescription)" }
        throw $e.Message
    }
    $text = [IO.StreamReader]::new($a.GetResponseStream(), $utf8).ReadToEnd()
    $a.Close()
    if ($text) {
        # By way of a variable: PowerShell 5.1 would hand a list on as one thing.
        $json = ConvertFrom-Json $text
        $json
    }
}
# The address from the settings, without what does not belong there.
function Address([string]$From) {
    $u = $From.Trim().TrimEnd('/')
    if (-not $u) { return '' }
    if ($u -notmatch '^https?://') { $u = "https://$u" }
    $u
}
function Encode([string]$Text) { [Uri]::EscapeDataString($Text) }
# What goes with what, as web forms send it: @{ a = 1; b = 'x y' } is 'a=1&b=x%20y'.
function Pairs([hashtable]$Of) { (@($Of.Keys | ForEach-Object { "$_=$(Encode $Of[$_])" }) -join '&') }
# Sends a file as a web form does, with the values of $With next to it. $Name is what the form calls the file.
function Send-File([string]$Url, [hashtable]$Headers, [string]$File, [string]$Name, [hashtable]$With = @{}) {
    $line = [Guid]::NewGuid().ToString('N')
    $all = [IO.MemoryStream]::new()
    $add = { param($bytes) $all.Write($bytes, 0, $bytes.Length) }
    foreach ($k in $With.Keys) { & $add $utf8.GetBytes("--$line`r`nContent-Disposition: form-data; name=`"$k`"`r`n`r`n$($With[$k])`r`n") }
    & $add $utf8.GetBytes("--$line`r`nContent-Disposition: form-data; name=`"$Name`"; filename=`"$([IO.Path]::GetFileName($File))`"`r`nContent-Type: application/octet-stream`r`n`r`n")
    & $add ([IO.File]::ReadAllBytes($File))
    & $add $utf8.GetBytes("`r`n--$line--`r`n")
    Fetch $Url $Headers 'POST' $all.ToArray() '' "multipart/form-data; boundary=$line"
}
# 1610612736 is '1.5 GB'.
function Size($Bytes) {
    $b = [double]$Bytes; $n = 0
    while ($b -ge 1000 -and $n -lt 5) { $b /= 1024; $n++ }
    '{0:0.#} {1}' -f $b, ('B', 'KB', 'MB', 'GB', 'TB', 'PB')[$n]
}
# 93784 seconds are '1d 2h'.
function Long($Seconds) {
    $t = [TimeSpan]::FromSeconds([double]$Seconds)
    if ($t.TotalDays -ge 1) { '{0}d {1}h' -f [Math]::Floor($t.TotalDays), $t.Hours } elseif ($t.TotalHours -ge 1) { '{0}h {1}m' -f $t.Hours, $t.Minutes } elseif ($t.TotalMinutes -ge 1) { '{0}m' -f $t.Minutes } else { '{0}s' -f $t.Seconds }
}
# A moment, in text or in seconds since 1970, as day and time in the usual form.
function Moment($When) {
    if (-not $When) { return '' }
    try { $(if ($When -is [ValueType] -and $When -isnot [datetime]) { [DateTimeOffset]::FromUnixTimeSeconds([long]$When).LocalDateTime } else { ([datetime]$When).ToLocalTime() }).ToString('g') } catch { '' }
}
# What is left of a page when its tags are gone.
function Plain([string]$Html) {
    $t = $Html -replace '(?s)<(script|style)\b.*?</\1>' -replace '(?i)<(br|/p|/div|/li|/h\d|/tr)\b[^>]*>', "`n" -replace '(?i)<li\b[^>]*>', '- ' -replace '<[^>]+>'
    ([Net.WebUtility]::HtmlDecode($t) -replace '[ \t]+', ' ' -replace '\s*\n\s*\n\s*', "`n`n").Trim()
}
# '2026-12-30T10:00:00Z' as a day in the usual form.
function Day($When) {
    if (-not $When) { return '' }
    try { ([datetime]$When).ToString('d') } catch { '' }
}

try {
    $in = [IO.StreamReader]::new([Console]::OpenStandardInput(), $utf8).ReadToEnd() | ConvertFrom-Json
    $query = [string]$in.query
    $page = [string]$in.page
    $act = [string]$in.act
    $form = $in.form
    $settings = $in.settings
    $smoothSaid = ''
    $smoothShown = $null
    # Read here, because PowerShell 5.1 takes a file without a mark at its beginning for something other than UTF-8.
    $code = [scriptblock]::Create([IO.File]::ReadAllText($Main))
    $items = @(. $code | Where-Object { $_ -and $_.title })
    Send-Answer ([pscustomobject]@{ items = $items; say = $smoothSaid; pictures = $smoothShown })
} catch {
    # What a method of .NET says, without what PowerShell says around it.
    $e = $_.Exception
    if ($e -is [Management.Automation.MethodInvocationException] -and $e.InnerException) { $e = $e.InnerException }
    Send-Answer ([pscustomobject]@{ error = [string]$e.Message })
}
