param(
    [string]$FFmpeg = 'ffmpeg',
    [string]$InputFolder = 'work/master',
    [string]$Destination = 'outputs/VESPER-4K60-HDR.mp4',
    [string]$Preset = 'veryfast',
    [int]$MaxCLL = 0,
    [int]$MaxFALL = 0
)
$ErrorActionPreference = 'Stop'
$frames = Join-Path $InputFolder 'frames.yuv'
$audio = Join-Path $InputFolder 'score.wav'
if ((Get-Item -LiteralPath $frames).Length -ne (3840L*2160*3*60*56)) {
    throw 'Expected 3360 complete YUV420P10 frames at 3840 x 2160'
}
if ((Get-Item -LiteralPath $audio).Length -ne (44100*56*4+44)) {
    throw 'Expected exactly 56 seconds of stereo 16-bit PCM'
}
if ($MaxCLL -le 0 -or $MaxFALL -le 0) {
    $meter = Join-Path $InputFolder 'levels.exe'
    & rustc --edition 2021 -O (Join-Path $PSScriptRoot 'light_levels.rs') -o $meter
    if ($LASTEXITCODE -ne 0) { throw 'Could not build HDR meter' }
    $levels = & $meter $frames
    if ($LASTEXITCODE -ne 0 -or $levels -notmatch 'rounded up (\d+),(\d+)') {
        throw 'Could not determine content light levels'
    }
    $MaxCLL = [int]$Matches[1]
    $MaxFALL = [int]$Matches[2]
}
Write-Host "Mastering at 1000 nits, MaxCLL $MaxCLL, MaxFALL $MaxFALL"
# ST 2086 mastering volume in BT.2020 with a D65 white point and 1000-nit peak.
$master = 'G(8500,39850)B(6550,2300)R(35400,14600)WP(15635,16450)L(10000000,1)'
$hevc = "hdr10=1:hdr10-opt=1:repeat-headers=1:colorprim=9:transfer=16:colormatrix=9:range=limited:master-display=$master" +
    ":max-cll=$MaxCLL,$MaxFALL" + ':keyint=120:min-keyint=30:scenecut=40:open-gop=0'
& $FFmpeg -hide_banner -nostdin -n -f rawvideo -pix_fmt yuv420p10le -s:v 3840x2160 -r 60 -i $frames -i $audio `
    -map 0:v:0 -map 1:a:0 -c:v libx265 -profile:v main10 -pix_fmt yuv420p10le -preset $Preset -b:v 78M -maxrate 100M -bufsize 156M `
    -color_primaries bt2020 -color_trc smpte2084 -colorspace bt2020nc -color_range tv `
    -x265-params $hevc -tag:v hvc1 -c:a aac -ar 48000 -b:a 384k -movflags +faststart+write_colr `
    -metadata 'title=VESPER' $Destination
if ($LASTEXITCODE -ne 0) { throw "HDR encode failed ($LASTEXITCODE)" }
