<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\FeatureParity\Backtest;

final readonly class BacktestCase
{
    public function __construct(
        public string $sdk,
        public string $commit,
        public string $itemId,
        public string $feature,
    ) {}
}
