<?php

$selfT = [];
$incl = [];
$calls = [];
$names = [];
$fn = null;
$callee = null;

function resolve(string $s, array &$names): string
{
    if (\preg_match('/^\((\d+)\)(?: (.*))?$/', $s, $m)) {
        if (isset($m[2]) && $m[2] !== '') {
            $names[$m[1]] = $m[2];
        }
        return $names[$m[1]] ?? $s;
    }
    return $s;
}

foreach (\array_slice($argv, 2) as $file) {
    $names = [];
    $fh = \fopen('compress.zlib://' . $file, 'r');
    while (($line = \fgets($fh)) !== false) {
        $line = \rtrim($line, "\n");
        if (\str_starts_with($line, 'fn=')) {
            $fn = resolve(\substr($line, 3), $names);
            continue;
        }
        if (\str_starts_with($line, 'cfn=')) {
            $callee = resolve(\substr($line, 4), $names);
            continue;
        }
        if (\str_starts_with($line, 'calls=')) {
            $calls[$callee] = ($calls[$callee] ?? 0) + (int) \substr($line, 6);
            $next = \explode(' ', \trim((string) \fgets($fh)));
            $incl[$callee] = ($incl[$callee] ?? 0) + (int) ($next[1] ?? 0);
            continue;
        }
        if ($fn !== null && $line !== '' && \ctype_digit($line[0])) {
            $parts = \explode(' ', $line);
            $selfT[$fn] = ($selfT[$fn] ?? 0) + (int) ($parts[1] ?? 0);
        }
    }
}

$total = \array_sum($selfT);
\arsort($selfT);
$top = (int) $argv[1];
\printf("total self = %.1f ms\n%6s %9s %9s %9s  %s\n", $total / 1e5, 'self%', 'self_ms', 'incl_ms', 'calls', 'function');
foreach (\array_slice($selfT, 0, $top, true) as $f => $t) {
    \printf("%5.1f%% %9.1f %9.1f %9d  %s\n", 100 * $t / $total, $t / 1e5, ($incl[$f] ?? 0) / 1e5, $calls[$f] ?? 0, $f);
}
