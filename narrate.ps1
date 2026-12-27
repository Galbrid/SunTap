$ErrorActionPreference = 'Stop'
$text = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String([Console]::ReadLine()))
$voice = New-Object -ComObject SAPI.SpVoice
$stream = New-Object -ComObject SAPI.SpMemoryStream
$format = $stream.Format
$format.Type = 22
$stream.Format = $format
$voice.AudioOutputStream = $stream
$null = $voice.Speak($text,16)
$samples = [byte[]]$stream.GetData()
$writer = [IO.BinaryWriter]::new([Console]::OpenStandardOutput())
$writer.Write([Text.Encoding]::ASCII.GetBytes('RIFF'))
$writer.Write([int](36 + $samples.Length))
$writer.Write([Text.Encoding]::ASCII.GetBytes('WAVEfmt '))
$writer.Write([int]16)
$writer.Write([int16]1)
$writer.Write([int16]1)
$writer.Write([int]22050)
$writer.Write([int]44100)
$writer.Write([int16]2)
$writer.Write([int16]16)
$writer.Write([Text.Encoding]::ASCII.GetBytes('data'))
$writer.Write([int]$samples.Length)
$writer.Write($samples)
$writer.Flush()
