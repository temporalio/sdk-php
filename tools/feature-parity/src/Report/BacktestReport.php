<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\FeatureParity\Report;

final class BacktestReport
{
    public function render(array $results): string
    {
        $out = "| commit | spec item | feature | trees | without the commit | with the commit | result |\n";
        $out .= "|---|---|---|---|---|---|---|\n";
        foreach ($results as $result) {
            $out .= \sprintf(
                "| %s | `%s` | %s | %s | %s | %s | %s |\n",
                $result->case->commit,
                $result->case->itemId,
                $result->case->feature,
                $result->trees,
                $result->gapWithoutCommit ? 'gap' : 'no gap',
                $result->gapWithCommit ? 'gap' : 'no gap',
                $result->passed() ? 'PASS' : 'FAIL',
            );
        }

        return $out;
    }
}
