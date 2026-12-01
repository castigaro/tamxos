#Requires -Version 5.1
<#
.SYNOPSIS
    Builds one episode of the TamXL course videos from its episode file.
.DESCRIPTION
    Renders the slides with headless Edge from template.html, narrates them with the Edge neural
    voices through edge-tts (or offline with the Windows speech voices), assembles and encodes an
    MP4 with Windows.Media.Editing and writes subtitles and a thumbnail. Runs under Windows
    PowerShell 5.1; see README.md in this folder.
.EXAMPLE
    powershell.exe -NoProfile -ExecutionPolicy Bypass -File scripts/course-video/build-episode.ps1 -Episode scripts/course-video/episodes/de/01-das-erste-programm.json
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true, Position = 0)][string]$Episode,
    [string]$OutDir = '',
    [ValidateSet('edge', 'windows')][string]$Engine = 'edge',
    [string]$Voice = '',
    [ValidateRange(0.5, 2.0)][double]$Rate = 1.0,
    [switch]$KeepWork,
    [switch]$ValidateOnly
)

. (Join-Path $PSScriptRoot "..\site.ps1")
if ($OutDir -eq '') { $OutDir = Get-SiteValue "TAMXOS_VIDEO_DIR" (Join-Path $PSScriptRoot "..\..\build\videos") }

$ErrorActionPreference = 'Stop'

$PauseBeforeMs = 400
$PauseAfterMs = 800
$ExtraHoldMs = 1500
$SubLineChars = 42
$Kinds = @('title', 'agenda', 'points', 'code', 'table', 'exercise', 'summary', 'outro')
# Filled from languages.json for the episode's language before the episode is checked.
$Lang = $null
$FixedTitles = @{}
$AllowedKeys = @{
    title    = @('kind', 'say')
    outro    = @('kind', 'say')
    agenda   = @('kind', 'title', 'points', 'say')
    points   = @('kind', 'title', 'points', 'say')
    exercise = @('kind', 'title', 'points', 'say')
    summary  = @('kind', 'title', 'points', 'say')
    code     = @('kind', 'title', 'lang', 'code', 'result', 'steps', 'say')
    table    = @('kind', 'title', 'header', 'rows', 'say')
}
$Inv = [Globalization.CultureInfo]::InvariantCulture
$Utf8NoBom = New-Object Text.UTF8Encoding $false
$Utf8Bom = New-Object Text.UTF8Encoding $true
$DataMarker = '<script id="slide-data" type="application/json">null</script>'
$EdgeVoices = @{
    Florian = 'de-DE-FlorianMultilingualNeural'; Conrad = 'de-DE-ConradNeural'; Killian = 'de-DE-KillianNeural'
    Katja = 'de-DE-KatjaNeural'; Seraphina = 'de-DE-SeraphinaMultilingualNeural'; Amala = 'de-DE-AmalaNeural'
    Andrew = 'en-US-AndrewMultilingualNeural'; Brian = 'en-US-BrianMultilingualNeural'; Ryan = 'en-GB-RyanNeural'
    Christopher = 'en-US-ChristopherNeural'
}
$EdgeTtsPin = '7.3.1'
$EdgeTtsJobs = 4
$EdgeTtsAttempts = 4

function Write-Warn([string]$Message) { Write-Host "warning: $Message" -ForegroundColor Yellow }
function Write-Fail([string]$Message) { Write-Host "error: $Message" -ForegroundColor Red }
function Format-Sec([double]$Ms) { ($Ms / 1000).ToString('0.0', $Inv) }
function Format-Clock([double]$Ms) {
    $t = [TimeSpan]::FromMilliseconds($Ms)
    '{0}:{1:00}' -f [int][math]::Floor($t.TotalMinutes), $t.Seconds
}
function Resolve-UserPath([string]$Path) { $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Path) }

Add-Type -AssemblyName System.Web.Extensions

# Parses a UTF-8 JSON file into dictionaries and object arrays; keys stay case-sensitive.
# Returns a copy of the language entry with the keys of a series entry laid over it; the ui texts are merged one by one.
function Merge-Series($Base, $Over) {
    $m = New-Object 'System.Collections.Generic.Dictionary[string,object]'
    foreach ($k in $Base.Keys) { $m[$k] = $Base[$k] }
    foreach ($k in $Over.Keys) {
        if ($k -ceq 'ui') {
            $ui = New-Object 'System.Collections.Generic.Dictionary[string,object]'
            foreach ($u in $Base['ui'].Keys) { $ui[$u] = $Base['ui'][$u] }
            foreach ($u in $Over['ui'].Keys) { $ui[$u] = $Over['ui'][$u] }
            $m['ui'] = $ui
        } else {
            $m[$k] = $Over[$k]
        }
    }
    return $m
}

function Read-JsonFile([string]$Path) {
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) { throw "file not found: $Path" }
    $text = Get-Content -LiteralPath $Path -Raw -Encoding UTF8
    if ($null -eq $text -or $text.Trim().Length -eq 0) { throw "file is empty: $Path" }
    $ser = New-Object System.Web.Script.Serialization.JavaScriptSerializer
    $ser.MaxJsonLength = 64MB
    try {
        return , $ser.DeserializeObject($text)
    } catch {
        $msg = $_.Exception.GetBaseException().Message
        $where = ''
        $m = [regex]::Match($msg, '\((\d+)\)')
        if ($m.Success) {
            $offset = [math]::Min([int]$m.Groups[1].Value, $text.Length)
            $before = $text.Substring(0, $offset)
            $line = ([regex]::Matches($before, "`n")).Count + 1
            $col = $offset - $before.LastIndexOf("`n")
            $where = " near line $line, column $col"
        }
        $short = ($msg -split "`r?`n")[0]
        if ($short.Length -gt 120) { $short = $short.Substring(0, 120) + '...' }
        throw "invalid JSON in $Path${where}: $short"
    }
}

function ConvertTo-JsonString([string]$Text) {
    $s = $Text.Replace('\', '\\').Replace('"', '\"')
    $s = [regex]::Replace($s, '[\x00-\x1f<>&\u2028\u2029]', { param($m) '\u{0:x4}' -f [int][char]$m.Value })
    '"' + $s + '"'
}

# Serialises dictionaries, arrays, strings, numbers and booleans; <, > and & are escaped for script tags.
function ConvertTo-JsonText($Value) {
    if ($null -eq $Value) { return 'null' }
    if ($Value -is [string]) { return ConvertTo-JsonString $Value }
    if ($Value -is [bool]) { if ($Value) { return 'true' } else { return 'false' } }
    if ($Value -is [int] -or $Value -is [long] -or $Value -is [double] -or $Value -is [decimal] -or $Value -is [single]) {
        return [Convert]::ToString($Value, $Inv)
    }
    if ($Value -is [System.Collections.IDictionary]) {
        $parts = foreach ($k in $Value.Keys) { (ConvertTo-JsonString ([string]$k)) + ':' + (ConvertTo-JsonText $Value[$k]) }
        return '{' + ($parts -join ',') + '}'
    }
    if ($Value -is [System.Collections.IEnumerable]) {
        $parts = foreach ($x in $Value) { ConvertTo-JsonText $x }
        return '[' + ($parts -join ',') + ']'
    }
    return ConvertTo-JsonString ([string]$Value)
}

function Test-Prop($Obj, [string]$Name) {
    if ($Obj -is [System.Collections.Generic.Dictionary[string, object]]) { return $Obj.ContainsKey($Name) }
    return ($Obj -is [System.Collections.Specialized.OrderedDictionary] -and $Obj.Contains($Name))
}
function Get-Prop($Obj, [string]$Name) {
    if (Test-Prop $Obj $Name) { return , $Obj[$Name] }
    return $null
}
function Test-Int($Value) { return ($Value -is [int] -or $Value -is [long] -or ($Value -is [decimal] -and $Value -eq [math]::Floor($Value))) }
function Test-Text($Value) { return ($Value -is [string] -and $Value.Trim().Length -gt 0) }
function Test-List($Value) { return ($Value -is [System.Array]) }
function Test-Cell($Value) { return ($Value -is [string] -or (Test-Int $Value) -or $Value -is [decimal] -or $Value -is [double]) }
function ConvertTo-CellText($Value) { if ($Value -is [string]) { return $Value } return [Convert]::ToString($Value, $Inv) }

function Get-CodeLines([string]$Code) {
    $t = $Code.Replace("`r`n", "`n").Replace("`r", "`n").TrimEnd([char[]]"`n")
    return , ([string[]]($t -split "`n"))
}

function Get-VisibleLength([string]$Text) { return $Text.Replace('`', '').Length }

function Get-Head([string]$Text) {
    if ($Text.Length -le 60) { return $Text }
    return $Text.Substring(0, 57) + '...'
}

function Get-WordCount([string]$Text) {
    if (-not $Text) { return 0 }
    return @($Text -split '\s+' | Where-Object { $_ -match '[\p{L}\p{N}]' }).Count
}

# Cuts narration into sentences; common German abbreviations do not end a sentence.
function Split-Sentences([string]$Text) {
    $t = ($Text -replace '\s+', ' ').Trim()
    if (-not $t) { return , @() }
    $dot = [string][char]0xE000
    $gap = [string][char]0xE001
    foreach ($a in @('z. B.', 'd. h.', 'u. a.', 'z.B.', 'd.h.', 'u.a.', 'bzw.', 'usw.', 'ca.', 'vgl.', 'Nr.', 'evtl.', 'ggf.', 'inkl.', 'bzgl.', 'etc.', 'e.g.', 'i.e.', 'vs.', 'approx.')) {
        $t = $t.Replace($a, $a.Replace('.', $dot).Replace(' ', $gap))
    }
    $parts = [regex]::Split($t, '(?<=[.!?…])\s+') | Where-Object { $_ } | ForEach-Object { $_.Replace($dot, '.').Replace($gap, ' ') }
    return , ([string[]]@($parts))
}

# Breaks text into lines of at most the given width without splitting words.
function Split-Lines([string]$Text, [int]$Width) {
    $lines = New-Object System.Collections.Generic.List[string]
    $cur = ''
    foreach ($w in ($Text -split ' ' | Where-Object { $_ })) {
        if ($cur.Length -eq 0) { $cur = $w }
        elseif ($cur.Length + 1 + $w.Length -le $Width) { $cur = "$cur $w" }
        else { $lines.Add($cur); $cur = $w }
    }
    if ($cur.Length -gt 0) { $lines.Add($cur) }
    return , ([string[]]$lines.ToArray())
}

# Cuts a sentence that needs more than two subtitle lines into pieces of similar length, preferring cuts after punctuation.
function Split-Balanced([string]$Sentence) {
    $words = [string[]]@($Sentence -split ' ' | Where-Object { $_ })
    $lineCount = (Split-Lines $Sentence $SubLineChars).Count
    if ($lineCount -le 2) { return , ([string[]]@($Sentence)) }
    for ($b = [int][math]::Ceiling($lineCount / 2); $b -le $words.Count; $b++) {
        $chunks = New-Object System.Collections.Generic.List[string]
        $start = 0
        $ok = $true
        for ($k = 0; $k -lt $b - 1; $k++) {
            $target = ($words[$start..($words.Count - 1)] -join ' ').Length / ($b - $k)
            $best = -1
            $bestScore = [double]::MaxValue
            for ($i = $start; $i -lt $words.Count - 1; $i++) {
                $piece = $words[$start..$i] -join ' '
                if ((Split-Lines $piece $SubLineChars).Count -gt 2) { break }
                $score = [math]::Abs($piece.Length - $target)
                if ($words[$i] -match '[,;:]$' -or $words[$i] -eq '–') { $score -= 10 }
                if ($score -lt $bestScore) { $bestScore = $score; $best = $i }
            }
            if ($best -lt 0) { $ok = $false; break }
            $chunks.Add(($words[$start..$best] -join ' '))
            $start = $best + 1
        }
        if (-not $ok) { continue }
        $rest = $words[$start..($words.Count - 1)] -join ' '
        if ((Split-Lines $rest $SubLineChars).Count -gt 2) { continue }
        $chunks.Add($rest)
        return , ([string[]]$chunks.ToArray())
    }
    return , ([string[]]@(Split-Lines $Sentence $SubLineChars))
}

# Wraps text into one line, or into two lines of similar length that prefer a break after punctuation.
function Format-SubtitleLines([string]$Text) {
    if ($Text.Length -le $SubLineChars) { return , ([string[]]@($Text)) }
    $words = [string[]]@($Text -split ' ' | Where-Object { $_ })
    $best = $null
    $bestScore = [int]::MaxValue
    for ($i = 0; $i -lt $words.Count - 1; $i++) {
        $a = $words[0..$i] -join ' '
        $b = $words[($i + 1)..($words.Count - 1)] -join ' '
        if ($a.Length -gt $SubLineChars -or $b.Length -gt $SubLineChars) { continue }
        $score = [math]::Max($a.Length, $b.Length)
        if ($words[$i] -match '[,;:]$' -or $words[$i] -eq '–') { $score -= 6 }
        if ($score -lt $bestScore) { $bestScore = $score; $best = [string[]]@($a, $b) }
    }
    if ($best) { return , $best }
    return , (Split-Lines $Text $SubLineChars)
}

# Groups the sentences of one narration into subtitle blocks of at most two lines, joined by LF.
function Get-SubtitleBlocks([string]$Text) {
    $blocks = New-Object System.Collections.Generic.List[string]
    $cur = New-Object System.Collections.Generic.List[string]
    foreach ($s in (Split-Sentences $Text)) {
        if ($s.Length -le $SubLineChars -and $cur.Count -gt 0) {
            $joined = $cur[$cur.Count - 1] + ' ' + $s
            if ($joined.Length -le $SubLineChars) { $cur[$cur.Count - 1] = $joined; continue }
            if ($cur.Count -eq 1) { $cur.Add($s); continue }
        }
        if ($cur.Count -gt 0) { $blocks.Add($cur -join "`n"); $cur.Clear() }
        $pieces = Split-Balanced $s
        for ($i = 0; $i -lt $pieces.Count - 1; $i++) { $blocks.Add((Format-SubtitleLines $pieces[$i]) -join "`n") }
        foreach ($l in (Format-SubtitleLines $pieces[$pieces.Count - 1])) { $cur.Add($l) }
    }
    if ($cur.Count -gt 0) { $blocks.Add($cur -join "`n") }
    return , ([string[]]$blocks.ToArray())
}

function Test-Say($Value, [string]$At, $Errors, $Warnings) {
    if (-not (Test-Text $Value)) { $Errors.Add("${At}: 'say' must be a non-empty string"); return }
    if ($Value.Contains('`')) { $Errors.Add("${At}: 'say' contains a backtick; write code names as plain words") }
    if ($Value -match '\*\*|__|(?m)^\s*#|\[[^\]]*\]\([^)]*\)|(?m)^\s*[-*]\s') { $Errors.Add("${At}: 'say' contains Markdown") }
    if ($Value -match '[\uD800-\uDFFF\u2600-\u27BF\uFE0F]') { $Errors.Add("${At}: 'say' contains an emoji or symbol") }
    foreach ($sent in (Split-Sentences $Value)) {
        $w = Get-WordCount $sent
        if ($w -gt 25) { $Warnings.Add("${At}: sentence of $w words (aim for about 20): '$(Get-Head $sent)'") }
    }
}

function Test-Points($Value, [string]$At, $Errors, $Warnings, [int]$Min, [int]$Max) {
    if (-not (Test-List $Value) -or $Value.Count -eq 0) { $Errors.Add("${At}: 'points' must be a non-empty array of strings"); return }
    if ($Value.Count -gt 6) { $Errors.Add("${At}: $($Value.Count) points, at most 6 fit") }
    elseif ($Value.Count -lt $Min -or $Value.Count -gt $Max) { $Warnings.Add("${At}: $($Value.Count) points, the README asks for $Min to $Max") }
    for ($j = 0; $j -lt $Value.Count; $j++) {
        $p = $Value[$j]
        if (-not (Test-Text $p)) { $Errors.Add("${At}: point $($j + 1) must be a non-empty string"); continue }
        $len = Get-VisibleLength $p
        if ($len -gt 120) { $Errors.Add("${At}: point $($j + 1) has $len characters, at most about 70 fit well") }
        elseif ($len -gt 75) { $Warnings.Add("${At}: point $($j + 1) has $len characters (aim for at most about 70)") }
        if (([regex]::Matches($p, '`')).Count % 2 -ne 0) { $Warnings.Add("${At}: point $($j + 1) has an unmatched backtick") }
    }
}

function Test-SlideTitle($Slide, [string]$Kind, [string]$At, $Errors, $Warnings) {
    $hasTitle = Test-Prop $Slide 'title'
    $t = Get-Prop $Slide 'title'
    if ($FixedTitles.ContainsKey($Kind)) {
        if (-not $hasTitle) { return }
        if (-not (Test-Text $t)) { $Errors.Add("${At}: 'title' must be a non-empty string"); return }
        if ($t -cne $FixedTitles[$Kind]) { $Warnings.Add("${At}: the README fixes the title '$($FixedTitles[$Kind])'") }
        return
    }
    if (-not (Test-Text $t)) { $Errors.Add("${At}: missing 'title'"); return }
    if ((Get-VisibleLength $t) -gt 50) { $Warnings.Add("${At}: title of $((Get-VisibleLength $t)) characters may be shrunk to fit one line") }
}

function Test-CodeSlide($Slide, [string]$At, $Errors, $Warnings) {
    $lang = Get-Prop $Slide 'lang'
    if (@('tamxl', 'shell') -cnotcontains $lang) { $Errors.Add("${At}: 'lang' must be 'tamxl' or 'shell'") }
    $code = Get-Prop $Slide 'code'
    $lineCount = 0
    if (-not (Test-Text $code)) {
        $Errors.Add("${At}: 'code' must be a non-empty string")
    } else {
        $lines = Get-CodeLines $code
        $lineCount = $lines.Count
        if ($lineCount -gt 16) { $Errors.Add("${At}: $lineCount code lines, at most 16 fit") }
        $long = @()
        for ($j = 0; $j -lt $lines.Count; $j++) { if ($lines[$j].Length -gt 60) { $long += "line $($j + 1) ($($lines[$j].Length))" } }
        if ($long.Count) { $Errors.Add("${At}: code lines longer than 60 characters: $($long -join ', ')") }
        if ($code.Contains("`t")) { $Errors.Add("${At}: code contains tab characters; indent with spaces") }
    }
    if (Test-Prop $Slide 'result') {
        $r = Get-Prop $Slide 'result'
        if (-not (Test-Text $r)) { $Errors.Add("${At}: 'result' must be a non-empty string") }
        else {
            $rl = Get-CodeLines $r
            if ($rl.Count -gt 3) { $Errors.Add("${At}: 'result' has $($rl.Count) lines, at most 3 fit") }
            foreach ($x in $rl) {
                if ($x.Length -gt 80) { $Errors.Add("${At}: 'result' line of $($x.Length) characters, at most 80 fit") }
                elseif ($x.Length -gt 60) { $Warnings.Add("${At}: 'result' line of $($x.Length) characters is wider than the code (60)") }
            }
        }
    }
    if (Test-Prop $Slide 'steps') {
        $steps = Get-Prop $Slide 'steps'
        if (-not (Test-List $steps) -or $steps.Count -eq 0) { $Errors.Add("${At}: 'steps' must be a non-empty array"); return }
        for ($k = 0; $k -lt $steps.Count; $k++) {
            $st = $steps[$k]
            $sat = "$At step $($k + 1)"
            if ($st -isnot [System.Collections.IDictionary]) { $Errors.Add("${sat}: must be an object with 'lines' and 'say'"); continue }
            foreach ($key in $st.Keys) { if (@('lines', 'say') -cnotcontains $key) { $Warnings.Add("${sat}: key '$key' is ignored") } }
            if (-not (Test-Prop $st 'lines')) { $Errors.Add("${sat}: missing 'lines' (use [] for the whole code without a frame)") }
            else {
                $ls = Get-Prop $st 'lines'
                if (-not (Test-List $ls)) { $Errors.Add("${sat}: 'lines' must be an array of line numbers") }
                else {
                    foreach ($x in $ls) {
                        if (-not (Test-Int $x)) { $Errors.Add("${sat}: '$x' in 'lines' is not a line number") }
                        elseif ($lineCount -gt 0 -and ($x -lt 1 -or $x -gt $lineCount)) { $Errors.Add("${sat}: line $x does not exist (the code has $lineCount lines)") }
                    }
                }
            }
            if (-not (Test-Prop $st 'say')) { $Errors.Add("${sat}: missing 'say'") }
            else { Test-Say (Get-Prop $st 'say') $sat $Errors $Warnings }
        }
    }
}

function Test-TableSlide($Slide, [string]$At, $Errors, $Warnings) {
    $header = Get-Prop $Slide 'header'
    $cols = 0
    if (-not (Test-List $header) -or $header.Count -eq 0) { $Errors.Add("${At}: 'header' must be a non-empty array of strings") }
    else {
        $cols = $header.Count
        if ($cols -gt 4) { $Warnings.Add("${At}: $cols columns may get narrow") }
        foreach ($c in $header) { if (-not (Test-Cell $c)) { $Errors.Add("${At}: header cells must be strings") ; break } }
    }
    $rows = Get-Prop $Slide 'rows'
    if (-not (Test-List $rows) -or $rows.Count -eq 0) { $Errors.Add("${At}: 'rows' must be a non-empty array of rows"); return }
    if ($rows.Count -gt 6) { $Errors.Add("${At}: $($rows.Count) rows, at most 6 fit") }
    for ($r = 0; $r -lt $rows.Count; $r++) {
        $row = $rows[$r]
        if (-not (Test-List $row)) { $Errors.Add("${At}: row $($r + 1) must be an array of cells"); continue }
        if ($cols -and $row.Count -ne $cols) { $Errors.Add("${At}: row $($r + 1) has $($row.Count) cells, the header has $cols") }
        foreach ($c in $row) {
            if (-not (Test-Cell $c)) { $Errors.Add("${At}: row $($r + 1) has a cell that is not a string"); break }
            if ((Get-VisibleLength (ConvertTo-CellText $c)) -gt 70) { $Warnings.Add("${At}: row $($r + 1) has a cell longer than 70 characters") }
        }
    }
}

# Checks an episode file against the schema of README.md; returns errors, warnings and totals.
function Test-EpisodeData($Ep, [string]$Path, [string]$RepoRoot, [string]$LangCode, $Languages) {
    $errs = New-Object System.Collections.Generic.List[string]
    $warns = New-Object System.Collections.Generic.List[string]
    $result = [pscustomobject]@{ Errors = $errs; Warnings = $warns; Slides = 0; Pictures = 0; Words = 0 }
    if ($Ep -isnot [System.Collections.IDictionary]) { $errs.Add('the file must hold one JSON object'); return $result }

    if (Test-Prop $Ep 'language') {
        $l = Get-Prop $Ep 'language'
        if ($l -isnot [string] -or -not $Languages.ContainsKey($l)) { $errs.Add("'language' must be one of: $(($Languages.Keys | Sort-Object) -join ', ')") }
    }
    $folder = Split-Path (Split-Path $Path -Parent) -Leaf
    if ($Languages.ContainsKey($folder) -and $folder -cne $LangCode) { $warns.Add("the file lies in episodes/$folder/ but its language is '$LangCode'") }
    $num = Get-Prop $Ep 'episode'
    if (-not (Test-Int $num) -or $num -lt 1 -or $num -gt 99) { $errs.Add("'episode' must be a whole number from 1 to 99") }
    $slug = Get-Prop $Ep 'slug'
    if (-not ($slug -is [string] -and $slug -cmatch '^[a-z0-9]+(-[a-z0-9]+)*$')) { $errs.Add("'slug' must be lower case letters, digits and single hyphens, without umlauts") }
    if (-not (Test-Text (Get-Prop $Ep 'title'))) { $errs.Add("'title' must be a non-empty string") }
    $lesson = Get-Prop $Ep 'lesson'
    if (-not (Test-Text $lesson)) { $errs.Add("'lesson' must name the lesson file, for example docs/de/course/01-first-program.md") }
    else {
        if (-not (Test-Path -LiteralPath (Join-Path $RepoRoot $lesson))) { $warns.Add("lesson file not found: $lesson") }
        $german = $lesson.Replace('\', '/') -like 'docs/de/*'
        if ($LangCode -ceq 'de' -and -not $german) { $warns.Add("the language is 'de' but the lesson is not under docs/de/") }
        if ($LangCode -cne 'de' -and $german) { $warns.Add("the language is '$LangCode' but the lesson is under docs/de/") }
    }
    $next = Get-Prop $Ep 'next'
    if ($null -ne $next -and $next -isnot [string]) { $errs.Add("'next' must be a string") }
    elseif (-not (Test-Text $next)) { $warns.Add("no 'next': the outro says '$($Lang.ui.end)' (right only for the last episode)") }
    if ((Test-Int $num) -and $slug -is [string]) {
        $expected = '{0:D2}-{1}.json' -f [int]$num, $slug
        if ([IO.Path]::GetFileName($Path) -cne $expected) { $warns.Add("the file should be named $expected") }
    }
    foreach ($k in $Ep.Keys) {
        if (@('language', 'series', 'episode', 'slug', 'title', 'lesson', 'next', 'slides') -cnotcontains $k) { $warns.Add("unknown key '$k' is ignored") }
    }

    $slides = Get-Prop $Ep 'slides'
    if (-not (Test-List $slides) -or $slides.Count -eq 0) { $errs.Add("'slides' must be a non-empty array"); return $result }
    $result.Slides = $slides.Count
    $kindList = New-Object System.Collections.Generic.List[string]
    $words = 0
    $pictures = 0
    for ($i = 0; $i -lt $slides.Count; $i++) {
        $s = $slides[$i]
        $n = $i + 1
        if ($s -isnot [System.Collections.IDictionary]) { $errs.Add("slide ${n}: must be a JSON object"); $kindList.Add('?'); continue }
        $kind = Get-Prop $s 'kind'
        if ($kind -isnot [string] -or $Kinds -cnotcontains $kind) {
            $errs.Add("slide ${n}: unknown kind '$kind' (expected one of: $($Kinds -join ', '))")
            $kindList.Add('?')
            continue
        }
        $kindList.Add($kind)
        $at = "slide $n ($kind)"
        foreach ($k in $s.Keys) {
            if ($AllowedKeys[$kind] -cnotcontains $k) { $warns.Add("${at}: key '$k' is not used by this kind and is ignored") }
        }
        $hasSteps = ($kind -ceq 'code') -and (Test-Prop $s 'steps')
        if ($hasSteps) {
            if (Test-Prop $s 'say') { $errs.Add("${at}: has both 'say' and 'steps'; give one of them") }
            foreach ($st in (Get-Prop $s 'steps')) {
                $pictures++
                $words += Get-WordCount ([string](Get-Prop $st 'say'))
            }
        } else {
            $pictures++
            if (-not (Test-Prop $s 'say')) {
                $hint = ''
                if ($kind -ceq 'code') { $hint = " (or 'steps')" }
                $errs.Add("${at}: missing 'say'$hint")
            } else {
                Test-Say (Get-Prop $s 'say') $at $errs $warns
                $words += Get-WordCount ([string](Get-Prop $s 'say'))
            }
        }
        switch -CaseSensitive ($kind) {
            'agenda' { Test-SlideTitle $s $kind $at $errs $warns; Test-Points (Get-Prop $s 'points') $at $errs $warns 3 5 }
            'points' { Test-SlideTitle $s $kind $at $errs $warns; Test-Points (Get-Prop $s 'points') $at $errs $warns 1 6 }
            'exercise' { Test-SlideTitle $s $kind $at $errs $warns; Test-Points (Get-Prop $s 'points') $at $errs $warns 1 6 }
            'summary' { Test-SlideTitle $s $kind $at $errs $warns; Test-Points (Get-Prop $s 'points') $at $errs $warns 3 6 }
            'code' { Test-SlideTitle $s $kind $at $errs $warns; Test-CodeSlide $s $at $errs $warns }
            'table' { Test-SlideTitle $s $kind $at $errs $warns; Test-TableSlide $s $at $errs $warns }
        }
    }
    $result.Words = $words
    $result.Pictures = $pictures

    # The order of slide kinds is fixed by the README.
    $c = $kindList.Count
    if ($kindList[0] -cne 'title') { $errs.Add("slide 1 must be the title slide (kind 'title')") }
    if ($c -lt 2 -or $kindList[1] -cne 'agenda') { $errs.Add("slide 2 must be the agenda (kind 'agenda')") }
    if ($kindList[$c - 1] -cne 'outro') { $errs.Add("the last slide must be the outro (kind 'outro')") }
    if ($c -lt 2 -or $kindList[$c - 2] -cne 'summary') { $errs.Add("the slide before the outro must be the summary (kind 'summary')") }
    $e = $c - 3
    $exercises = 0
    while ($e -ge 2 -and $kindList[$e] -ceq 'exercise') { $exercises++; $e-- }
    if ($c -ge 3 -and $exercises -eq 0) { $errs.Add("the slide before the summary must be an exercise slide (kind 'exercise')") }
    for ($j = 2; $j -le $e; $j++) {
        if (@('points', 'code', 'table', '?') -cnotcontains $kindList[$j]) {
            $errs.Add("slide $($j + 1): kind '$($kindList[$j])' is out of order; between the agenda and the exercises come only points, code and table slides")
        }
    }

    if ($c -lt 15 -or $c -gt 30) { $warns.Add("$c slides; an episode should have 15 to 30") }
    $wmin = $Lang.words[0]
    $wmax = $Lang.words[1]
    if ($words -lt $wmin -or $words -gt $wmax) { $warns.Add("the narration has $words words; an episode should have about $wmin to $wmax") }
    return $result
}

# Turns the slides into pictures: one per slide, one per step on code slides with steps.
function Get-Pictures($Ep, [string]$LangCode) {
    $slides = Get-Prop $Ep 'slides'
    $next = Get-Prop $Ep 'next'
    if (-not (Test-Text $next)) { $next = $null }
    $list = New-Object System.Collections.Generic.List[object]
    for ($i = 0; $i -lt $slides.Count; $i++) {
        $s = $slides[$i]
        $kind = Get-Prop $s 'kind'
        $base = [ordered]@{
            kind = $kind; episode = [int](Get-Prop $Ep 'episode'); episodeTitle = [string](Get-Prop $Ep 'title'); next = $next
            number = $i + 1; total = $slides.Count; progress = 0; language = $LangCode; ui = $Lang.ui
        }
        $title = ''
        if ($kind -cne 'title' -and $kind -cne 'outro') {
            $title = Get-Prop $s 'title'
            if (-not (Test-Text $title)) { $title = $FixedTitles[$kind] }
            $base.title = $title
        }
        if (@('agenda', 'points', 'exercise', 'summary') -ccontains $kind) { $base.points = Get-Prop $s 'points' }
        if ($kind -ceq 'table') {
            $base.header = @(foreach ($c in (Get-Prop $s 'header')) { ConvertTo-CellText $c })
            $base.rows = @(foreach ($row in (Get-Prop $s 'rows')) { , @(foreach ($c in $row) { ConvertTo-CellText $c }) })
        }
        $hold = 0
        if ($kind -ceq 'title' -or $kind -ceq 'outro') { $hold = $ExtraHoldMs }
        $label = $kind
        if ($title) { $label = "$kind '$(Get-Head $title)'" }
        if ($kind -ceq 'code') {
            $base.lang = Get-Prop $s 'lang'
            $base.code = (Get-CodeLines (Get-Prop $s 'code')) -join "`n"
            $r = Get-Prop $s 'result'
            if (Test-Text $r) { $base.result = (Get-CodeLines $r) -join "`n" }
            $base.frame = @()
            $base.step = 0
            $base.steps = 0
            if (Test-Prop $s 'steps') {
                $steps = Get-Prop $s 'steps'
                for ($k = 0; $k -lt $steps.Count; $k++) {
                    $d = [ordered]@{}
                    foreach ($key in $base.Keys) { $d[$key] = $base[$key] }
                    $d.frame = @(foreach ($x in (Get-Prop $steps[$k] 'lines')) { [int]$x })
                    $d.step = $k + 1
                    $d.steps = $steps.Count
                    $list.Add([pscustomobject]@{
                            Slide = $i + 1; Kind = $kind; Label = "$label step $($k + 1)/$($steps.Count)"
                            Say = [string](Get-Prop $steps[$k] 'say'); Data = $d; HoldMs = $hold
                            Wav = ''; Png = ''; NarrMs = 0; StartMs = 0; DurMs = 0
                        })
                }
                continue
            }
        }
        $list.Add([pscustomobject]@{
                Slide = $i + 1; Kind = $kind; Label = $label
                Say = [string](Get-Prop $s 'say'); Data = $base; HoldMs = $hold
                Wav = ''; Png = ''; NarrMs = 0; StartMs = 0; DurMs = 0
            })
    }
    return , $list
}

function Initialize-WinRT {
    Add-Type -AssemblyName System.Runtime.WindowsRuntime
    $null = [Windows.Media.SpeechSynthesis.SpeechSynthesizer, Windows.Media.SpeechSynthesis, ContentType = WindowsRuntime]
    $null = [Windows.Storage.StorageFile, Windows.Storage, ContentType = WindowsRuntime]
    $null = [Windows.Storage.StorageFolder, Windows.Storage, ContentType = WindowsRuntime]
    $null = [Windows.Storage.Streams.DataReader, Windows.Storage.Streams, ContentType = WindowsRuntime]
    $null = [Windows.Media.Editing.MediaComposition, Windows.Media.Editing, ContentType = WindowsRuntime]
    $null = [Windows.Media.Editing.MediaClip, Windows.Media.Editing, ContentType = WindowsRuntime]
    $null = [Windows.Media.Editing.BackgroundAudioTrack, Windows.Media.Editing, ContentType = WindowsRuntime]
    $null = [Windows.Media.MediaProperties.MediaEncodingProfile, Windows.Media.MediaProperties, ContentType = WindowsRuntime]
    $null = [Windows.Media.Transcoding.TranscodeFailureReason, Windows.Media.Transcoding, ContentType = WindowsRuntime]
    $null = [Windows.Media.Transcoding.MediaTranscoder, Windows.Media.Transcoding, ContentType = WindowsRuntime]
    $methods = [System.WindowsRuntimeSystemExtensions].GetMethods()
    $script:AsTaskOp = $methods | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' } | Select-Object -First 1
    $script:AsTaskActionProgress = $methods | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncActionWithProgress`1' } | Select-Object -First 1
    $script:AsTaskProgress = $methods | Where-Object {
        $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 2 -and
        $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperationWithProgress`2' -and $_.GetParameters()[1].ParameterType.Name -eq 'IProgress`1'
    } | Select-Object -First 1
    $script:AddClip = [System.Collections.Generic.ICollection[Windows.Media.Editing.MediaClip]].GetMethod('Add')
    $script:AddTrack = [System.Collections.Generic.ICollection[Windows.Media.Editing.BackgroundAudioTrack]].GetMethod('Add')
    if (-not ('TamxlRenderProgress' -as [type])) {
        Add-Type -TypeDefinition 'public sealed class TamxlRenderProgress : System.IProgress<double> { public double Value; public void Report(double value) { Value = value; } }'
    }
}

function Invoke-Await($Operation, [Type]$Type) {
    $task = $script:AsTaskOp.MakeGenericMethod($Type).Invoke($null, @($Operation))
    try { $null = $task.Wait(-1) } catch { throw ('Windows Runtime call failed: ' + $_.Exception.GetBaseException().Message) }
    return , $task.Result
}

function Get-StorageFile([string]$Path) {
    return Invoke-Await ([Windows.Storage.StorageFile]::GetFileFromPathAsync($Path)) ([Windows.Storage.StorageFile])
}

# Maps -Engine and -Voice to the voice name the engine expects; without -Voice the language's default applies.
function Resolve-Voice([string]$Engine, [string]$Name, [string]$LangCode) {
    if ($Engine -eq 'edge') {
        $full = $Name
        if (-not $Name) { $full = $Lang.voice.edge }
        elseif ($EdgeVoices.ContainsKey($Name)) { $full = $EdgeVoices[$Name] }
        elseif ($Name -cnotmatch '^[a-z]{2,3}-[A-Z]{2}-\w+Neural$') {
            throw "unknown edge voice '$Name'; use $(($EdgeVoices.Keys | Sort-Object) -join ', ') or a full name such as en-US-AndrewMultilingualNeural"
        }
        if (-not $full.StartsWith("$LangCode-")) { Write-Warn "the voice $full does not match the episode language '$LangCode'" }
        return $full
    }
    if (-not $Name) { return $Lang.voice.windows }
    return ($Name -replace '^Microsoft\s+', '')
}

function Get-ClipKey([string]$Text) {
    $sha = [Security.Cryptography.SHA256]::Create()
    try { $hash = $sha.ComputeHash($Utf8NoBom.GetBytes($Text)) } finally { $sha.Dispose() }
    return ((($hash | ForEach-Object { $_.ToString('x2') }) -join '').Substring(0, 20))
}

# Starts a console program with redirected output and returns the process with its pending stdout and stderr.
function Start-Native([string]$Exe, [string]$Arguments) {
    $psi = New-Object Diagnostics.ProcessStartInfo
    $psi.FileName = $Exe
    $psi.Arguments = $Arguments
    $psi.UseShellExecute = $false
    $psi.CreateNoWindow = $true
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true
    $psi.StandardOutputEncoding = $Utf8NoBom
    $psi.StandardErrorEncoding = $Utf8NoBom
    $psi.EnvironmentVariables['PYTHONIOENCODING'] = 'utf-8'
    $proc = [Diagnostics.Process]::Start($psi)
    return [pscustomobject]@{
        Process = $proc; Out = $proc.StandardOutput.ReadToEndAsync(); Err = $proc.StandardError.ReadToEndAsync()
        Started = [DateTime]::UtcNow
    }
}

# Finds a Python 3 that can import edge_tts and returns its executable, argument prefix and edge-tts version.
function Find-EdgeTts {
    $candidates = New-Object System.Collections.Generic.List[object]
    foreach ($name in @('python', 'py')) {
        foreach ($cmd in @(Get-Command $name -CommandType Application -ErrorAction SilentlyContinue)) {
            if ($cmd.Source -like '*\WindowsApps\*') { continue }
            $prefix = ''
            if ($name -eq 'py') { $prefix = '-3 ' }
            $candidates.Add([pscustomobject]@{ Exe = $cmd.Source; Prefix = $prefix })
        }
    }
    if ($candidates.Count -eq 0) { throw "Python 3 was not found; install it, then run: pip install --user edge-tts==$EdgeTtsPin (or build offline with -Engine windows)" }
    foreach ($c in $candidates) {
        $run = Start-Native $c.Exe ($c.Prefix + '-c "import sys, edge_tts; print(sys.version_info[0], edge_tts.__version__)"')
        if (-not $run.Process.WaitForExit(60000)) { try { $run.Process.Kill() } catch { }; continue }
        $run.Process.WaitForExit()
        if ($run.Process.ExitCode -ne 0) { continue }
        $parts = $run.Out.Result.Trim() -split '\s+'
        if ($parts.Count -ge 2 -and $parts[0] -eq '3') { return [pscustomobject]@{ Exe = $c.Exe; Prefix = $c.Prefix; Version = $parts[1] } }
    }
    throw "edge-tts is missing; run: pip install --user edge-tts==$EdgeTtsPin (or build offline with -Engine windows)"
}

# Synthesises clips with edge-tts, a few at a time, and retries each failed clip up to three times.
function Invoke-EdgeTtsBatch($Tts, $Clips, [string]$VoiceName, [string]$RateText) {
    $pending = New-Object System.Collections.Generic.Queue[object]
    foreach ($c in $Clips) { $pending.Enqueue($c) }
    $running = New-Object System.Collections.Generic.List[object]
    $done = 0
    while ($pending.Count -gt 0 -or $running.Count -gt 0) {
        while ($running.Count -lt $EdgeTtsJobs -and $pending.Count -gt 0) {
            $c = $pending.Dequeue()
            $c.Attempts++
            if ($c.Attempts -gt 1) { Start-Sleep -Seconds (2 * ($c.Attempts - 1)) }
            if (Test-Path -LiteralPath $c.Mp3) { Remove-Item -LiteralPath $c.Mp3 -Force }
            $arguments = '{0}-m edge_tts --voice {1} --rate={2} --file "{3}" --write-media "{4}"' -f $Tts.Prefix, $VoiceName, $RateText, $c.Txt, $c.Mp3
            $running.Add([pscustomobject]@{ Clip = $c; Run = (Start-Native $Tts.Exe $arguments) })
        }
        Start-Sleep -Milliseconds 100
        for ($i = $running.Count - 1; $i -ge 0; $i--) {
            $r = $running[$i]
            $timedOut = (-not $r.Run.Process.HasExited) -and ([DateTime]::UtcNow - $r.Run.Started).TotalSeconds -gt 120
            if (-not $r.Run.Process.HasExited -and -not $timedOut) { continue }
            $running.RemoveAt($i)
            $msg = 'no answer within 120 s'
            if ($timedOut) {
                try { $r.Run.Process.Kill() } catch { }
            } else {
                $r.Run.Process.WaitForExit()
                $ok = $r.Run.Process.ExitCode -eq 0 -and (Test-Path -LiteralPath $r.Clip.Mp3) -and (Get-Item -LiteralPath $r.Clip.Mp3).Length -gt 0
                if ($ok) {
                    $done++
                    if ($done % 5 -eq 0 -or $done -eq $Clips.Count) { Write-Host "  synthesised $done/$($Clips.Count)" }
                    continue
                }
                $msg = (($r.Run.Err.Result.Trim() -split "`r?`n") | Where-Object { $_ } | Select-Object -Last 1)
                if (-not $msg) { $msg = "exit code $($r.Run.Process.ExitCode)" }
            }
            if ($r.Clip.Attempts -ge $EdgeTtsAttempts) {
                foreach ($x in $running) { try { $x.Run.Process.Kill() } catch { } }
                throw "edge-tts failed for slide $($r.Clip.Slide) after $EdgeTtsAttempts attempts: $msg"
            }
            Write-Warn "edge-tts failed for slide $($r.Clip.Slide) (attempt $($r.Clip.Attempts)), trying again: $msg"
            $pending.Enqueue($r.Clip)
        }
    }
}

# Decodes an audio file (the MP3 of edge-tts) into a 24 kHz mono 16-bit WAV with Windows.Media.Transcoding.
function Convert-ToWav([string]$Source, [string]$Target) {
    $src = Get-StorageFile $Source
    $folder = Invoke-Await ([Windows.Storage.StorageFolder]::GetFolderFromPathAsync((Split-Path $Target -Parent))) ([Windows.Storage.StorageFolder])
    $dst = Invoke-Await ($folder.CreateFileAsync((Split-Path $Target -Leaf), [Windows.Storage.CreationCollisionOption]::ReplaceExisting)) ([Windows.Storage.StorageFile])
    $wavProfile = [Windows.Media.MediaProperties.MediaEncodingProfile]::CreateWav([Windows.Media.MediaProperties.AudioEncodingQuality]::High)
    $wavProfile.Audio.SampleRate = 24000
    $wavProfile.Audio.ChannelCount = 1
    $wavProfile.Audio.BitsPerSample = 16
    $wavProfile.Audio.Bitrate = 24000 * 16
    $transcoder = New-Object Windows.Media.Transcoding.MediaTranscoder
    $prep = Invoke-Await ($transcoder.PrepareFileTranscodeAsync($src, $dst, $wavProfile)) ([Windows.Media.Transcoding.PrepareTranscodeResult])
    if (-not $prep.CanTranscode) { throw "cannot convert $([IO.Path]::GetFileName($Source)) to WAV: $($prep.FailureReason)" }
    $task = $script:AsTaskActionProgress.MakeGenericMethod([double]).Invoke($null, @($prep.TranscodeAsync()))
    try { $null = $task.Wait(-1) } catch { throw ('converting to WAV failed: ' + $_.Exception.GetBaseException().Message) }
}

function Get-WavMs([string]$Path) {
    $b = New-Object byte[] 44
    $fs = [IO.File]::OpenRead($Path)
    try { $null = $fs.Read($b, 0, 44) } finally { $fs.Dispose() }
    return [int][math]::Ceiling([BitConverter]::ToInt32($b, 40) * 1000.0 / [BitConverter]::ToInt32($b, 28))
}

function New-Speaker([string]$Name, [double]$SpeakingRate) {
    $all = @([Windows.Media.SpeechSynthesis.SpeechSynthesizer]::AllVoices)
    $v = $all | Where-Object { $_.DisplayName -eq "Microsoft $Name" } | Select-Object -First 1
    if (-not $v) { throw "Windows voice 'Microsoft $Name' is not installed; pick one with -Voice from: $(($all | ForEach-Object { "$($_.DisplayName -replace '^Microsoft ', '') ($($_.Language))" }) -join ', ')" }
    $synth = New-Object Windows.Media.SpeechSynthesis.SpeechSynthesizer
    $synth.Voice = $v
    $synth.Options.SpeakingRate = $SpeakingRate
    try { $synth.Options.AppendedSilence = [Windows.Media.SpeechSynthesis.SpeechAppendedSilence]::Min } catch { }
    return $synth
}

# Loads pronounce.<language>.json and the language's speech rules from languages.json.
function Get-PronounceRule([string]$Path) {
    $name = [IO.Path]::GetFileName($Path)
    $map = New-Object 'System.Collections.Generic.Dictionary[string,string]' ([StringComparer]::Ordinal)
    if (Test-Path -LiteralPath $Path) {
        $obj = Read-JsonFile $Path
        if ($obj -isnot [System.Collections.IDictionary]) { throw "$name must hold one flat JSON object" }
        foreach ($k in $obj.Keys) {
            if ($obj[$k] -isnot [string]) { throw "${name}: the value of '$k' must be a string" }
            if ($k.Length -gt 0) { $map[$k] = $obj[$k] }
        }
    } else {
        Write-Warn "$name not found; the narration is spoken without replacements"
    }
    $regex = $null
    if ($map.Count -gt 0) {
        $alts = ($map.Keys | Sort-Object { $_.Length } -Descending | ForEach-Object { [regex]::Escape($_) }) -join '|'
        $regex = New-Object regex ('(?<![\p{L}\p{N}_])(?:' + $alts + ')(?![\p{L}\p{N}_])')
    }
    $rules = New-Object System.Collections.Generic.List[object]
    $ruleList = Get-Prop $Lang 'speechRules'
    foreach ($r in $ruleList) {
        if ($r -isnot [System.Collections.IDictionary]) { continue }
        $rules.Add([pscustomobject]@{ Regex = (New-Object regex ([string](Get-Prop $r 'pattern'))); Replace = [string](Get-Prop $r 'replace'); Lower = [bool](Get-Prop $r 'lowercase') })
    }
    return [pscustomobject]@{ Map = $map; Regex = $regex; Rules = $rules }
}

# Applies the language's speech rules (exercise numbers, file names), then the word replacements.
function Convert-Pronunciation([string]$Text, $Rule) {
    $out = $Text
    foreach ($r in $Rule.Rules) {
        if ($r.Lower) {
            # A lowercase rule speaks the match in small letters with spaces for underscores.
            $out = $r.Regex.Replace($out, [System.Text.RegularExpressions.MatchEvaluator] { param($m) $m.Value.ToLowerInvariant().Replace('_', ' ') })
        } else {
            $out = $r.Regex.Replace($out, $r.Replace)
        }
    }
    if ($Rule.Regex) {
        $sb = New-Object System.Text.StringBuilder
        $last = 0
        foreach ($m in $Rule.Regex.Matches($out)) {
            $null = $sb.Append($out, $last, $m.Index - $last)
            $null = $sb.Append($Rule.Map[$m.Value])
            $last = $m.Index + $m.Length
        }
        $null = $sb.Append($out, $last, $out.Length - $last)
        $out = $sb.ToString()
    }
    return $out
}

function Invoke-Speech($Synth, [string]$Text) {
    $stream = Invoke-Await ($Synth.SynthesizeTextToStreamAsync($Text)) ([Windows.Media.SpeechSynthesis.SpeechSynthesisStream])
    try {
        $size = [uint32]$stream.Size
        $reader = New-Object Windows.Storage.Streams.DataReader($stream.GetInputStreamAt(0))
        $null = Invoke-Await ($reader.LoadAsync($size)) ([uint32])
        $bytes = New-Object byte[] $size
        $reader.ReadBytes($bytes)
        $reader.Dispose()
        return , $bytes
    } finally {
        $stream.Dispose()
    }
}

# Writes the speech WAV without leading and trailing silence and returns its length in milliseconds.
function Save-TrimmedWav([byte[]]$Bytes, [string]$Path) {
    $ascii = [Text.Encoding]::ASCII
    if ($Bytes.Length -lt 44 -or $ascii.GetString($Bytes, 0, 4) -ne 'RIFF' -or $ascii.GetString($Bytes, 8, 4) -ne 'WAVE') { throw 'the speech output is not a WAV file' }
    $pos = 12
    $fmt = $null
    $dataOff = -1
    $dataLen = 0
    while ($pos + 8 -le $Bytes.Length) {
        $id = $ascii.GetString($Bytes, $pos, 4)
        $len = [BitConverter]::ToUInt32($Bytes, $pos + 4)
        if ($id -eq 'fmt ') {
            $fmt = @{
                Format = [BitConverter]::ToUInt16($Bytes, $pos + 8); Channels = [BitConverter]::ToUInt16($Bytes, $pos + 10)
                Rate = [BitConverter]::ToInt32($Bytes, $pos + 12); ByteRate = [BitConverter]::ToInt32($Bytes, $pos + 16)
                Align = [BitConverter]::ToUInt16($Bytes, $pos + 20); Bits = [BitConverter]::ToUInt16($Bytes, $pos + 22)
            }
        } elseif ($id -eq 'data') {
            $dataOff = $pos + 8
            $dataLen = [int][math]::Min([double]$len, [double]($Bytes.Length - $dataOff))
            break
        }
        $pos += 8 + [int]$len + ([int]$len % 2)
    }
    if (-not $fmt -or $dataOff -lt 0) { throw 'the speech WAV has no fmt or data chunk' }
    if ($fmt.Format -eq 0xFFFE -and $fmt.Bits -eq 16) { $fmt.Format = 1 }
    $start = 0
    $end = $dataLen
    if ($fmt.Format -eq 1 -and $fmt.Bits -eq 16) {
        $align = [int]$fmt.Align
        $threshold = 250
        $frames = [int][math]::Floor($dataLen / $align)
        $first = 0
        while ($first -lt $frames) {
            $v = [BitConverter]::ToInt16($Bytes, $dataOff + $first * $align)
            if ([math]::Abs([int]$v) -gt $threshold) { break }
            $first++
        }
        $lastFrame = $frames - 1
        while ($lastFrame -gt $first) {
            $v = [BitConverter]::ToInt16($Bytes, $dataOff + $lastFrame * $align)
            if ([math]::Abs([int]$v) -gt $threshold) { break }
            $lastFrame--
        }
        if ($first -lt $frames) {
            $lead = [int]($fmt.Rate * 0.03)
            $tail = [int]($fmt.Rate * 0.08)
            $start = [math]::Max(0, $first - $lead) * $align
            $end = [math]::Min($frames, $lastFrame + 1 + $tail) * $align
        }
    }
    $len = $end - $start
    $ms = New-Object IO.MemoryStream
    $w = New-Object IO.BinaryWriter($ms)
    $w.Write($ascii.GetBytes('RIFF')); $w.Write([int](36 + $len)); $w.Write($ascii.GetBytes('WAVE'))
    $w.Write($ascii.GetBytes('fmt ')); $w.Write([int]16); $w.Write([uint16]$fmt.Format); $w.Write([uint16]$fmt.Channels)
    $w.Write([int]$fmt.Rate); $w.Write([int]$fmt.ByteRate); $w.Write([uint16]$fmt.Align); $w.Write([uint16]$fmt.Bits)
    $w.Write($ascii.GetBytes('data')); $w.Write([int]$len); $w.Write($Bytes, $dataOff + $start, $len)
    $w.Flush()
    [IO.File]::WriteAllBytes($Path, $ms.ToArray())
    $w.Dispose()
    return [int][math]::Ceiling($len * 1000.0 / $fmt.ByteRate)
}

function Find-Edge {
    $candidates = @(
        (Join-Path ${env:ProgramFiles(x86)} 'Microsoft\Edge\Application\msedge.exe'),
        (Join-Path $env:ProgramFiles 'Microsoft\Edge\Application\msedge.exe')
    )
    try {
        $reg = (Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\msedge.exe' -ErrorAction Stop).'(default)'
        if ($reg) { $candidates += $reg }
    } catch { }
    foreach ($c in $candidates) { if ($c -and (Test-Path -LiteralPath $c)) { return $c } }
    throw 'Microsoft Edge (msedge.exe) was not found'
}

function Test-PngSize([string]$Path, [int]$Width, [int]$Height) {
    if (-not (Test-Path -LiteralPath $Path)) { return $false }
    $fs = [IO.File]::OpenRead($Path)
    try {
        $b = New-Object byte[] 24
        if ($fs.Read($b, 0, 24) -lt 24) { return $false }
    } finally { $fs.Dispose() }
    $w = ([int]$b[16] -shl 24) -bor ([int]$b[17] -shl 16) -bor ([int]$b[18] -shl 8) -bor [int]$b[19]
    $h = ([int]$b[20] -shl 24) -bor ([int]$b[21] -shl 16) -bor ([int]$b[22] -shl 8) -bor [int]$b[23]
    return ($b[1] -eq 0x50 -and $w -eq $Width -and $h -eq $Height)
}

# Renders one HTML page to a 1920x1080 PNG and returns the page's DOM after its scripts ran.
function Invoke-EdgeShot([string]$Edge, [string]$UserData, [string]$Html, [string]$Png) {
    $url = ([Uri]$Html).AbsoluteUri
    $edgeArgs = @(
        '--headless=new', '--disable-gpu', '--hide-scrollbars', '--no-first-run', '--no-default-browser-check',
        '--disable-extensions', '--disable-sync', '--mute-audio', "--user-data-dir=`"$UserData`"",
        '--window-size=1920,1080', '--force-device-scale-factor=1', '--virtual-time-budget=5000',
        '--dump-dom', "--screenshot=`"$Png`"", "`"$url`""
    ) -join ' '
    $lastErr = ''
    for ($attempt = 1; $attempt -le 3; $attempt++) {
        if (Test-Path -LiteralPath $Png) { Remove-Item -LiteralPath $Png -Force }
        $psi = New-Object Diagnostics.ProcessStartInfo
        $psi.FileName = $Edge
        $psi.Arguments = $edgeArgs
        $psi.UseShellExecute = $false
        $psi.CreateNoWindow = $true
        $psi.RedirectStandardOutput = $true
        $psi.RedirectStandardError = $true
        $psi.StandardOutputEncoding = $Utf8NoBom
        $proc = [Diagnostics.Process]::Start($psi)
        $outTask = $proc.StandardOutput.ReadToEndAsync()
        $errTask = $proc.StandardError.ReadToEndAsync()
        if (-not $proc.WaitForExit(90000)) {
            try { $proc.Kill() } catch { }
            $lastErr = 'Edge did not finish within 90 s'
            continue
        }
        $proc.WaitForExit()
        $dom = $outTask.Result
        $lastErr = $errTask.Result
        if ((Test-PngSize $Png 1920 1080) -and $dom -match 'data-ready="1"') { return $dom }
    }
    throw "Edge could not render $([IO.Path]::GetFileName($Html)): $lastErr"
}

function Format-SrtTime([long]$Ms) {
    $t = [TimeSpan]::FromMilliseconds($Ms)
    '{0:00}:{1:00}:{2:00},{3:000}' -f [int][math]::Floor($t.TotalHours), $t.Minutes, $t.Seconds, $t.Milliseconds
}

function New-SrtText($Pictures) {
    $sb = New-Object System.Text.StringBuilder
    $n = 0
    foreach ($p in $Pictures) {
        $blocks = Get-SubtitleBlocks $p.Say
        if ($blocks.Count -eq 0) { continue }
        $total = 0
        foreach ($b in $blocks) { $total += $b.Length }
        $clipStart = $p.StartMs + $PauseBeforeMs
        $acc = 0
        foreach ($b in $blocks) {
            $from = $clipStart + [long][math]::Round($p.NarrMs * $acc / $total)
            $acc += $b.Length
            $to = $clipStart + [long][math]::Round($p.NarrMs * $acc / $total)
            $n++
            $null = $sb.Append("$n`r`n")
            $null = $sb.Append((Format-SrtTime $from) + ' --> ' + (Format-SrtTime $to) + "`r`n")
            $null = $sb.Append($b.Replace("`n", "`r`n") + "`r`n`r`n")
        }
    }
    return $sb.ToString()
}

$work = $null
$exitCode = 0
$clock = [Diagnostics.Stopwatch]::StartNew()
try {
    $scriptDir = $PSScriptRoot
    $repoRoot = Split-Path (Split-Path $scriptDir -Parent) -Parent
    $episodePath = Resolve-UserPath $Episode
    $ep = Read-JsonFile $episodePath
    $languages = Read-JsonFile (Join-Path $scriptDir 'languages.json')
    $langCode = 'de'
    $l = Get-Prop $ep 'language'
    if ($l -is [string] -and $languages.ContainsKey($l)) { $langCode = $l }
    $Lang = $languages[$langCode]
    # A series other than the course takes its file prefix, lengths and texts from the language's entry under series.
    $series = Get-Prop $ep 'series'
    if ($series -is [string] -and $series -cne 'course') {
        if (-not $Lang.ContainsKey('series') -or -not $Lang['series'].ContainsKey($series)) { throw "languages.json has no series '$series' for '$langCode'" }
        $Lang = Merge-Series $Lang $Lang['series'][$series]
    }
    foreach ($k in @('agenda', 'exercise', 'summary')) { $FixedTitles[$k] = [string]$Lang.ui[$k] }

    $check = Test-EpisodeData $ep $episodePath $repoRoot $langCode $languages
    foreach ($w in $check.Warnings) { Write-Warn $w }
    if ($check.Errors.Count -gt 0) {
        foreach ($e in $check.Errors) { Write-Fail $e }
        throw "$([IO.Path]::GetFileName($episodePath)) has $($check.Errors.Count) error(s); nothing was built"
    }
    Write-Host ("{0}: {1} slides, {2} pictures, {3} words, {4} warning(s)" -f [IO.Path]::GetFileName($episodePath), $check.Slides, $check.Pictures, $check.Words, $check.Warnings.Count)
    if ($ValidateOnly) { Write-Host 'episode file is valid' -ForegroundColor Green; exit 0 }

    $epNum = [int](Get-Prop $ep 'episode')
    $baseName = '{0}-{1:D2}-{2}' -f $Lang.filePrefix, $epNum, (Get-Prop $ep 'slug')
    # Each language has its own subfolder below the output folder.
    $outPath = Join-Path (Resolve-UserPath $OutDir) $langCode
    $null = New-Item -ItemType Directory -Force -Path $outPath
    $template = Get-Content -LiteralPath (Join-Path $scriptDir 'template.html') -Raw -Encoding UTF8
    if (-not $template.Contains($DataMarker)) { throw "template.html lacks the data marker $DataMarker" }
    $rule = Get-PronounceRule (Join-Path $scriptDir "pronounce.$langCode.json")
    $voiceName = Resolve-Voice $Engine $Voice $langCode
    $edge = Find-Edge

    # The work folder has a fixed name, so a run with -KeepWork leaves its clip cache for the next build.
    $work = Join-Path ([IO.Path]::GetTempPath()) $baseName
    $clipDir = Join-Path $work 'clips'
    $edgeProfile = Join-Path $work 'edge-profile'
    $null = New-Item -ItemType Directory -Force -Path $clipDir
    $null = New-Item -ItemType Directory -Force -Path $edgeProfile
    Get-ChildItem -LiteralPath $work -File | Remove-Item -Force
    Get-ChildItem -LiteralPath $clipDir -File | Where-Object { $_.Extension -ne '.wav' -or $_.Name -like '*.raw.wav' } | Remove-Item -Force

    Initialize-WinRT
    $pictures = Get-Pictures $ep $langCode
    $count = $pictures.Count
    $slideTotal = $check.Slides

    # Narration first: its lengths decide the timeline and the progress bar.
    $rateText = ([int][math]::Round(($Rate - 1) * 100)).ToString('+0;-0;+0', $Inv) + '%'
    if ($Engine -eq 'edge') { Write-Host "narration with $voiceName (edge-tts), rate $rateText" }
    else { Write-Host "narration with Microsoft $voiceName (Windows), rate $($Rate.ToString('0.0#', $Inv))" }
    $clips = [ordered]@{}
    foreach ($p in $pictures) {
        $spoken = Convert-Pronunciation $p.Say $rule
        $key = Get-ClipKey "$Engine|$voiceName|$rateText|$spoken"
        $p.Wav = Join-Path $clipDir "$key.wav"
        if (-not $clips.Contains($key)) {
            $clips[$key] = [pscustomobject]@{
                Key = $key; Text = $spoken; Slide = $p.Slide; Wav = $p.Wav; Attempts = 0
                Txt = Join-Path $clipDir "$key.txt"; Mp3 = Join-Path $clipDir "$key.mp3"; Raw = Join-Path $clipDir "$key.raw.wav"
            }
        }
    }
    $missing = @($clips.Values | Where-Object { -not (Test-Path -LiteralPath $_.Wav) })
    Write-Host "  $($clips.Count) clips, $($clips.Count - $missing.Count) from the cache"
    if ($missing.Count -gt 0) {
        if ($Engine -eq 'edge') {
            $tts = Find-EdgeTts
            if ($tts.Version -ne $EdgeTtsPin) { Write-Warn "edge-tts $($tts.Version) found, the recipe pins $EdgeTtsPin" }
            foreach ($c in $missing) { [IO.File]::WriteAllText($c.Txt, $c.Text, $Utf8NoBom) }
            Invoke-EdgeTtsBatch $tts $missing $voiceName $rateText
            foreach ($c in $missing) {
                Convert-ToWav $c.Mp3 $c.Raw
                $null = Save-TrimmedWav ([IO.File]::ReadAllBytes($c.Raw)) $c.Wav
            }
            # The Windows Runtime releases its file handles only when its objects are collected.
            [GC]::Collect()
            [GC]::WaitForPendingFinalizers()
            foreach ($c in $missing) {
                try { Remove-Item -LiteralPath $c.Txt, $c.Mp3, $c.Raw -Force -ErrorAction Stop } catch { }
            }
        } else {
            $synth = New-Speaker $voiceName $Rate
            foreach ($c in $missing) { $null = Save-TrimmedWav (Invoke-Speech $synth $c.Text) $c.Wav }
            $synth.Dispose()
        }
    }
    $t = 0
    foreach ($p in $pictures) {
        $p.NarrMs = Get-WavMs $p.Wav
        $p.StartMs = $t
        $p.DurMs = $PauseBeforeMs + $p.NarrMs + $PauseAfterMs + $p.HoldMs
        $t += $p.DurMs
        Write-Host ("  [{0,2}/{1}] {2}  {3} s" -f $p.Slide, $slideTotal, $p.Label, (Format-Sec $p.NarrMs))
    }
    $totalMs = $t
    $mmin = $Lang.minutes[0]
    $mmax = $Lang.minutes[1]
    if ($totalMs -lt $mmin * 60000 -or $totalMs -gt $mmax * 60000) { Write-Warn "the episode runs $(Format-Clock $totalMs) min; the README asks for $mmin to $mmax minutes" }

    Write-Host "slides with $edge"
    $scaled = New-Object System.Collections.Generic.List[string]
    for ($i = 0; $i -lt $count; $i++) {
        $p = $pictures[$i]
        $p.Data.progress = [math]::Round(($p.StartMs + $p.DurMs) / $totalMs, 5)
        $html = Join-Path $work ('slide-{0:D3}.html' -f ($i + 1))
        $p.Png = Join-Path $work ('slide-{0:D3}.png' -f ($i + 1))
        $page = $template.Replace($DataMarker, '<script id="slide-data" type="application/json">' + (ConvertTo-JsonText $p.Data) + '</script>')
        [IO.File]::WriteAllText($html, $page, $Utf8NoBom)
        $dom = Invoke-EdgeShot $edge $edgeProfile $html $p.Png
        $note = ''
        $fit = [regex]::Match($dom, 'data-fit="([0-9.]+)"')
        $titleFit = [regex]::Match($dom, 'data-title-fit="([0-9.]+)"')
        if ($titleFit.Success -and [double]::Parse($titleFit.Groups[1].Value, $Inv) -lt 0.995) {
            $note += '  (title at {0} %)' -f [int]([double]::Parse($titleFit.Groups[1].Value, $Inv) * 100)
        }
        if ($fit.Success -and [double]::Parse($fit.Groups[1].Value, $Inv) -lt 0.995) {
            $note += '  (content at {0} %)' -f [int]([double]::Parse($fit.Groups[1].Value, $Inv) * 100)
            $scaled.Add("slide $($p.Slide)")
        }
        Write-Host ("  [{0,2}/{1}] {2}{3}" -f $p.Slide, $slideTotal, $p.Label, $note)
        if ($dom -match 'data-overflow="1"') { Write-Warn "slide $($p.Slide): content does not fit even when scaled down; shorten it" }
    }
    if ($scaled.Count) { Write-Warn ("content was scaled down to fit on " + (($scaled | Select-Object -Unique) -join ', ')) }

    Write-Host ("assembling {0} pictures, {1} min" -f $count, (Format-Clock $totalMs))
    $comp = New-Object Windows.Media.Editing.MediaComposition
    foreach ($p in $pictures) {
        $img = Get-StorageFile $p.Png
        $clip = Invoke-Await ([Windows.Media.Editing.MediaClip]::CreateFromImageFileAsync($img, [TimeSpan]::FromMilliseconds($p.DurMs))) ([Windows.Media.Editing.MediaClip])
        $null = $script:AddClip.Invoke($comp.Clips, @($clip))
        $wav = Get-StorageFile $p.Wav
        $track = Invoke-Await ([Windows.Media.Editing.BackgroundAudioTrack]::CreateFromFileAsync($wav)) ([Windows.Media.Editing.BackgroundAudioTrack])
        $track.Delay = [TimeSpan]::FromMilliseconds($p.StartMs + $PauseBeforeMs)
        $null = $script:AddTrack.Invoke($comp.BackgroundAudioTracks, @($track))
    }
    $folder = Invoke-Await ([Windows.Storage.StorageFolder]::GetFolderFromPathAsync($work)) ([Windows.Storage.StorageFolder])
    $mp4File = Invoke-Await ($folder.CreateFileAsync('episode.mp4', [Windows.Storage.CreationCollisionOption]::ReplaceExisting)) ([Windows.Storage.StorageFile])
    $encoding = [Windows.Media.MediaProperties.MediaEncodingProfile]::CreateMp4([Windows.Media.MediaProperties.VideoEncodingQuality]::HD1080p)
    $encoding.Video.Width = 1920
    $encoding.Video.Height = 1080
    # A fixed rate keeps the size independent of the encoder Windows picks; slides need little.
    $encoding.Video.Bitrate = 1500000
    $op = $comp.RenderToFileAsync($mp4File, [Windows.Media.Editing.MediaTrimmingPreference]::Precise, $encoding)
    $progress = [TamxlRenderProgress]::new()
    $task = $script:AsTaskProgress.MakeGenericMethod([Windows.Media.Transcoding.TranscodeFailureReason], [double]).Invoke($null, [object[]]@($op, $progress.PSObject.BaseObject))
    $shown = 0
    $encodeClock = [Diagnostics.Stopwatch]::StartNew()
    try {
        while (-not $task.Wait(1000)) {
            $pct = [int][math]::Floor($progress.Value)
            if ($pct -ge $shown + 10) { $shown = $pct - $pct % 10; Write-Host "  encoding $shown %" }
        }
    } catch {
        throw ('encoding failed: ' + $_.Exception.GetBaseException().Message)
    }
    if ($task.Result -ne [Windows.Media.Transcoding.TranscodeFailureReason]::None) { throw "encoding failed: $($task.Result)" }
    Write-Host "  encoded in $(Format-Sec $encodeClock.ElapsedMilliseconds) s"

    $mp4Out = Join-Path $outPath "$baseName.mp4"
    $srtOut = Join-Path $outPath "$baseName.srt"
    $pngOut = Join-Path $outPath "$baseName.png"
    Copy-Item -LiteralPath (Join-Path $work 'episode.mp4') -Destination $mp4Out -Force
    [IO.File]::WriteAllText($srtOut, (New-SrtText $pictures), $Utf8Bom)
    Copy-Item -LiteralPath $pictures[0].Png -Destination $pngOut -Force

    $size = (Get-Item -LiteralPath $mp4Out).Length / 1MB
    Write-Host ("done in {0}: {1} min video, {2} MB" -f (Format-Clock $clock.ElapsedMilliseconds), (Format-Clock $totalMs), $size.ToString('0.0', $Inv)) -ForegroundColor Green
    Write-Host "  $mp4Out"
    Write-Host "  $srtOut"
    Write-Host "  $pngOut"
} catch {
    Write-Fail $_.Exception.Message
    $exitCode = 1
} finally {
    if ($work -and (Test-Path -LiteralPath $work)) {
        if ($KeepWork) {
            Write-Host "work files kept in $work"
        } else {
            $removed = $false
            for ($attempt = 0; $attempt -lt 10 -and -not $removed; $attempt++) {
                try { Remove-Item -LiteralPath $work -Recurse -Force -ErrorAction Stop; $removed = $true } catch { Start-Sleep -Milliseconds 500 }
            }
            if (-not $removed) { Write-Warn "could not remove the work folder $work" }
        }
    }
}
exit $exitCode
