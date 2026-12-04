<?php
$dir = $argv[1];
$rows = [];
foreach (\file("$dir/busy.log", FILE_IGNORE_NEW_LINES) as $line) {
    $rows[] = \array_map('intval', \explode(' ', $line));
}
$pids = [];
foreach ($rows as $r) { $pids[$r[0]] = ($pids[$r[0]] ?? 0) + 1; }
\arsort($pids);
\printf("pids: %s\n", \json_encode($pids));
\printf("%-16s %8s %8s %8s %7s %9s %9s %9s\n", 'scenario', 'wall_ms', 'busy_ms', 'batches', 'busy%', 'us/batch', 'mem_end', 'mem_max');
foreach (\file("$dir/phases.jsonl", FILE_IGNORE_NEW_LINES) as $line) {
    $p = \json_decode($line, true);
    $sum = 0; $n = 0; $memEnd = 0; $memMax = 0;
    foreach ($rows as $r) {
        if ($r[3] >= $p['start'] && $r[3] <= $p['end']) {
            $sum += $r[2]; $n++;
            $memMax = \max($memMax, $r[4] ?? 0);
            $memEnd = $r[4] ?? 0;
        }
    }
    \printf("%-16s %8d %8.0f %8d %6.1f%% %9.0f %8.1fM %8.1fM\n", $p['scenario'], $p['wall_ms'], $sum / 1e6, $n, 100 * $sum / ($p['end'] - $p['start']), $n ? $sum / $n / 1e3 : 0, $memEnd / 1048576, $memMax / 1048576);
}
