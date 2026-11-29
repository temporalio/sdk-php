<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\FeatureParity\Backtest;

final readonly class BacktestResult
{
    public function __construct(
        public BacktestCase $case,
        public string $trees,
        public bool $gapWithoutCommit,
        public bool $gapWithCommit,
    ) {}

    public function passed(): bool
    {
        return $this->gapWithoutCommit && !$this->gapWithCommit;
    }
}
