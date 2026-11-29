<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\FeatureParity;

final class Shell
{
    public static function run(string $command, ?string $cwd = null): string
    {
        $stderr = \tmpfile();
        $process = \proc_open($command, [1 => ['pipe', 'w'], 2 => $stderr], $pipes, $cwd);
        $output = \stream_get_contents($pipes[1]);
        \fclose($pipes[1]);
        if (\proc_close($process) !== 0) {
            \rewind($stderr);
            throw new \RuntimeException("Command failed: $command\n" . \stream_get_contents($stderr));
        }

        return $output;
    }

    public static function succeeds(string $command): bool
    {
        try {
            self::run($command);
        } catch (\RuntimeException) {
            return false;
        }

        return true;
    }
}
