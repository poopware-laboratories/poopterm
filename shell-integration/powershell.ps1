# >>> poopterm shell integration >>>
# Poopterm loads this file when it starts PowerShell; dot-source it yourself
# to enable OSC 133 and OSC 7 in another terminal.
if ($env:__POOPTERM_INTEGRATION_LOADED -eq '1') {
    return
}
$env:__POOPTERM_INTEGRATION_LOADED = '1'

$global:__poopterm_osc = [char]27 + ']'
$global:__poopterm_bel = [char]7

# Percent-encodes the UTF-8 bytes of $Text outside the URI-unreserved set, so
# neither a space nor a control character can end an OSC sequence early.
function global:__poopterm_url_encode([string]$Text) {
    $unreserved = '/._~-'
    $out = New-Object System.Text.StringBuilder
    foreach ($byte in [System.Text.Encoding]::UTF8.GetBytes($Text)) {
        $char = [char]$byte
        if (($byte -ge 48 -and $byte -le 57) -or
            ($byte -ge 65 -and $byte -le 90) -or
            ($byte -ge 97 -and $byte -le 122) -or
            ($unreserved.IndexOf($char) -ge 0)) {
            [void]$out.Append($char)
        } else {
            [void]$out.Append(('%' + $byte.ToString('X2')))
        }
    }
    $out.ToString()
}

# The working directory as an OSC 7 file URI: a drive path keeps the leading
# slash a URI wants (/C:/Users), a UNC share becomes //server/share.
function global:__poopterm_cwd_uri {
    $path = $PWD.Path -replace '\\', '/'
    if ($path -match '^[A-Za-z]:') {
        $path = '/' + $path
    }
    'file://' + $env:COMPUTERNAME + (__poopterm_url_encode $path)
}

function global:__poopterm_write([string]$Text) {
    [Console]::Write($Text)
}

# The prompt the user had, so Prompt can wrap it.
$global:__poopterm_original_prompt = $function:Prompt

function global:Prompt {
    # The status of the command that just ran, read before anything else
    # changes $? and $LASTEXITCODE.
    $ok = $?
    $status = $global:LASTEXITCODE
    if ($ok) {
        $status = 0
    } elseif ($null -eq $status -or $status -eq 0) {
        $status = 1
    }
    __poopterm_write("$global:__poopterm_osc" + "133;D;$status" + $global:__poopterm_bel)
    if ($PWD.Provider.Name -eq 'FileSystem') {
        __poopterm_write("$global:__poopterm_osc" + '7;' + (__poopterm_cwd_uri) + $global:__poopterm_bel)
    }
    __poopterm_write("$global:__poopterm_osc" + '133;A' + $global:__poopterm_bel)
    if ($global:__poopterm_original_prompt) {
        $text = & $global:__poopterm_original_prompt
    } else {
        $text = "PS $($executionContext.SessionState.Path.CurrentLocation)> "
    }
    __poopterm_write("$global:__poopterm_osc" + '133;B' + $global:__poopterm_bel)
    $text
}

# Enter reports a complete command line as OSC 133 C (the parser finds no
# error), then runs it as usual. A console without PSReadLine keeps only the
# prompt markers.
if (Get-Module -Name PSReadLine) {
    try {
        Set-PSReadLineKeyHandler -Key Enter -ScriptBlock {
            $line = $null
            $cursor = $null
            [Microsoft.PowerShell.PSConsoleReadLine]::GetBufferState([ref]$line, [ref]$cursor)
            $tokens = $null
            $errors = $null
            [System.Management.Automation.Language.Parser]::ParseInput($line, [ref]$tokens, [ref]$errors) | Out-Null
            if ($errors.Count -eq 0 -and $line.Trim().Length -gt 0) {
                $encoded = __poopterm_url_encode $line
                [Console]::Write("$global:__poopterm_osc" + "133;C;cmdline_url=$encoded" + $global:__poopterm_bel)
            }
            [Microsoft.PowerShell.PSConsoleReadLine]::AcceptLine()
        }
    } catch {
        # Outside an interactive console PSReadLine has no key handlers.
    }
}
# <<< poopterm shell integration <<<
