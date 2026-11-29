<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\FeatureParity;

final class Git
{
    public static function head(string $dir): string
    {
        return \trim((string) \shell_exec('git -C ' . \escapeshellarg($dir) . ' log -1 --format="%h %cs" 2>/dev/null'));
    }

    public static function isAncestor(string $repository, string $commit): bool
    {
        return Shell::succeeds(self::git($repository) . ' merge-base --is-ancestor ' . \escapeshellarg($commit) . ' HEAD');
    }

    public static function archive(string $repository, string $revision, array $paths, string $target): void
    {
        \mkdir($target, recursive: true);
        Shell::run(
            self::git($repository) . ' archive ' . \escapeshellarg($revision) . ' ' . self::paths($paths)
            . ' | tar -x -C ' . \escapeshellarg($target),
        );
    }

    public static function diff(string $repository, string $from, string $to, array $paths): string
    {
        return Shell::run(
            self::git($repository) . ' diff ' . \escapeshellarg($from) . ' ' . \escapeshellarg($to) . ' -- ' . self::paths($paths),
        );
    }

    public static function applyReverse(string $patch, string $dir): void
    {
        Shell::run('git apply -R ' . \escapeshellarg($patch), $dir);
    }

    private static function git(string $repository): string
    {
        return 'git -C ' . \escapeshellarg($repository);
    }

    private static function paths(array $paths): string
    {
        return \implode(' ', \array_map('escapeshellarg', $paths));
    }
}
