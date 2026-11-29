<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

const CASES = [
    ['854d509f', 'enums.v1.WorkflowExecutionStatus.WORKFLOW_EXECUTION_STATUS_PAUSED', 'Paused status (#860)'],
    ['345592f6', 'workflowservice.v1.RequestCancelWorkflowExecutionRequest.reason', 'client cancel reason (#567)'],
    ['7170f159', 'common.v1.Priority.fairness_key', 'priority fairness'],
    ['7170f159', 'common.v1.Priority.fairness_weight', 'priority fairness'],
    ['d14d66c1', 'workflowservice.v1.StartWorkflowExecutionRequest.versioning_override', 'versioning override'],
    ['d14d66c1', 'workflow.v1.VersioningOverride.pinned', 'versioning override'],
    ['1c72bc7b', 'failure.v1.ApplicationFailureInfo.category', 'application failure category'],
    ['65244964', 'enums.v1.ApplicationErrorCategory.APPLICATION_ERROR_CATEGORY_BENIGN', 'application error category enum'],
    ['7d47f33c', 'WorkflowService.StartActivityExecution', 'standalone activities (#844)'],
];

function run(string $command, ?string $cwd = null): string
{
    $process = \proc_open($command, [1 => ['pipe', 'w'], 2 => ['pipe', 'w']], $pipes, $cwd);
    $output = \stream_get_contents($pipes[1]);
    $error = \stream_get_contents($pipes[2]);
    if (\proc_close($process) !== 0) {
        throw new RuntimeException("Command failed: $command\n$error");
    }

    return $output;
}

function exportSource(string $repo, string $revision, string $target): void
{
    \mkdir($target, recursive: true);
    run('git -C ' . \escapeshellarg($repo) . ' archive ' . \escapeshellarg($revision) . ' src | tar -x -C ' . \escapeshellarg($target));
}

function prepareTrees(string $repo, string $commit, string $workDir): array
{
    $before = "$workDir/$commit-before";
    $after = "$workDir/$commit-after";
    $isMerged = \proc_close(\proc_open(
        'git -C ' . \escapeshellarg($repo) . ' merge-base --is-ancestor ' . \escapeshellarg($commit) . ' HEAD',
        [],
        $pipes,
    )) === 0;

    if ($isMerged) {
        exportSource($repo, 'HEAD', $before);
        exportSource($repo, 'HEAD', $after);
        $patch = "$workDir/$commit.patch";
        \file_put_contents($patch, run('git -C ' . \escapeshellarg($repo) . " diff $commit^ $commit -- src"));
        try {
            run('git apply -R ' . \escapeshellarg($patch), $before);

            return [$before, $after, 'HEAD without the commit'];
        } catch (RuntimeException) {
            run('rm -rf ' . \escapeshellarg($before) . ' ' . \escapeshellarg($after));
        }
    }

    exportSource($repo, "$commit^", $before);
    exportSource($repo, $commit, $after);

    return [$before, $after, 'parent and commit'];
}

function isGap(string $report, string $id): bool
{
    $start = \strpos($report, "\n## Gaps in php\n");
    $end = \strpos($report, "\n## ", $start + 1);
    $section = \substr($report, $start, $end === false ? null : $end - $start);
    $group = \substr($id, 0, \strrpos($id, '.'));

    return \str_contains($section, "- `$id`") || \str_contains($section, "- `$group` (all");
}

$repo = \dirname(__DIR__, 2);
$peers = \array_slice($argv, 1);
$workDir = \sys_get_temp_dir() . '/feature-parity-backtest-' . \getmypid();
$reports = [];
$failed = 0;

echo "| commit | spec item | feature | trees | without the commit | with the commit | result |\n";
echo "|---|---|---|---|---|---|---|\n";
foreach (CASES as [$commit, $id, $feature]) {
    if (!isset($reports[$commit])) {
        [$before, $after, $mode] = prepareTrees($repo, $commit, $workDir);
        $script = \escapeshellarg(__DIR__ . '/feature-parity.php');
        $arguments = \implode(' ', \array_map('escapeshellarg', $peers));
        $reports[$commit] = [
            'mode' => $mode,
            'before' => run("php $script $arguments php=" . \escapeshellarg($before)),
            'after' => run("php $script $arguments php=" . \escapeshellarg($after)),
        ];
    }
    $gapBefore = isGap($reports[$commit]['before'], $id);
    $gapAfter = isGap($reports[$commit]['after'], $id);
    $passed = $gapBefore && !$gapAfter;
    $failed += $passed ? 0 : 1;
    \printf(
        "| %s | `%s` | %s | %s | %s | %s | %s |\n",
        $commit,
        $id,
        $feature,
        $reports[$commit]['mode'],
        $gapBefore ? 'gap' : 'no gap',
        $gapAfter ? 'gap' : 'no gap',
        $passed ? 'PASS' : 'FAIL',
    );
}

run('rm -rf ' . \escapeshellarg($workDir));
exit($failed === 0 ? 0 : 1);
