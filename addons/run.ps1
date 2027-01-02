# Runs the main.ps1 of an add-on for Smooth: reads the question, offers a few words to answer with, and passes the answer on.
# Whatever main.ps1 returns with Item is shown in the search. Works in Windows PowerShell 5.1 and in PowerShell 7.
param([Parameter(Mandatory)][string]$Main)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$utf8 = [Text.UTF8Encoding]::new($false)

function Send-Answer($Answer) {
    $bytes = $utf8.GetBytes((ConvertTo-Json -InputObject $Answer -Depth 6 -Compress))
    $out = [Console]::OpenStandardOutput()
    $out.Write($bytes, 0, $bytes.Length)
    $out.Flush()
}
# A line in the search. -Do takes what can be done with it; the first is what Enter does.
function Item([string]$Title, [string]$Sub = '', [string]$Glyph = '', [object[]]$Do = @(), [string]$Watch = '') {
    [pscustomobject]@{ title = $Title; sub = $Sub; glyph = $Glyph; watch = $Watch; do = @($Do) }
}
# A page, a file or a folder.
function Open-It([string]$What, [string]$Name = 'Open') { [pscustomobject]@{ name = $Name; open = $What } }
function Copy-It([string]$Text, [string]$Name = 'Copy') { [pscustomobject]@{ name = $Name; copy = $Text } }
function Run-It([string]$Program, [string[]]$Arguments = @(), [string]$Name = 'Run') { [pscustomobject]@{ name = $Name; run = $Program; args = @($Arguments) } }
# Calls this script again, with these words in $act.
function Again([string]$Words, [string]$Name) { [pscustomobject]@{ name = $Name; again = $Words } }
# After something was done: a sentence for the user.
function Say([string]$Text) { $script:said = $Text }
# Asks a web service and returns what its JSON says. -Fingerprint (SHA-256) is for one with a certificate of its own making:
# then that certificate is taken, and no other.
function Fetch([string]$Url, [hashtable]$Headers = @{}, [string]$Method = 'GET', [string]$Body = '', [string]$Fingerprint = '') {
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
            $r.ContentType = 'application/json'
            $b = $utf8.GetBytes($Body)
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
# '2026-12-30T10:00:00Z' as a day in the usual form.
function Day($When) {
    if (-not $When) { return '' }
    try { ([datetime]$When).ToString('d') } catch { '' }
}

try {
    $in = [IO.StreamReader]::new([Console]::OpenStandardInput(), $utf8).ReadToEnd() | ConvertFrom-Json
    $query = [string]$in.query
    $act = [string]$in.act
    $settings = $in.settings
    $said = ''
    # Read here, because PowerShell 5.1 takes a file without a mark at its beginning for something other than UTF-8.
    $code = [scriptblock]::Create([IO.File]::ReadAllText($Main))
    $items = @(. $code | Where-Object { $_ -and $_.title })
    Send-Answer ([pscustomobject]@{ items = $items; say = $said })
} catch {
    # What a method of .NET says, without what PowerShell says around it.
    $e = $_.Exception
    if ($e -is [Management.Automation.MethodInvocationException] -and $e.InnerException) { $e = $e.InnerException }
    Send-Answer ([pscustomobject]@{ error = [string]$e.Message })
}
