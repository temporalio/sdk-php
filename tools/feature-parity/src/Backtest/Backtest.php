<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\FeatureParity\Backtest;

use Temporal\FeatureParity\Analysis\Matcher;
use Temporal\FeatureParity\Parity\GapFinder;
use Temporal\FeatureParity\Source\Sdk;
use Temporal\FeatureParity\Source\TokenIndex;
use Temporal\FeatureParity\Spec\SpecItem;

final readonly class Backtest
{
    public function __construct(
        private array $items,
        private Matcher $matcher,
        private GapFinder $gapFinder,
        private Trees $trees,
    ) {}

    public function run(array $cases, array $sdks, array $columns): array
    {
        $itemsById = [];
        foreach ($this->items as $item) {
            $itemsById[$item->id] = $item;
        }

        $results = [];
        $gapsByCommit = [];
        try {
            foreach ($cases as $case) {
                if (!isset($sdks[$case->sdk], $itemsById[$case->itemId])) {
                    throw new \InvalidArgumentException("Backtest case needs SDK {$case->sdk} and spec item {$case->itemId}");
                }
                $key = "{$case->sdk}@{$case->commit}";
                $gapsByCommit[$key] ??= $this->gaps($sdks[$case->sdk], $case->commit, $columns);
                $item = $itemsById[$case->itemId];
                $results[] = new BacktestResult(
                    $case,
                    $gapsByCommit[$key]['mode'],
                    $this->isGap($gapsByCommit[$key]['without'], $item),
                    $this->isGap($gapsByCommit[$key]['with'], $item),
                );
            }
        } finally {
            $this->trees->removeAll();
        }

        return $results;
    }

    private function gaps(Sdk $sdk, string $commit, array $columns): array
    {
        $trees = $this->trees->prepare($sdk, $commit);

        return [
            'mode' => $trees->mode,
            'without' => $this->gapsOf($sdk->withDir($trees->withoutCommit), $columns),
            'with' => $this->gapsOf($sdk->withDir($trees->withCommit), $columns),
        ];
    }

    private function gapsOf(Sdk $sdk, array $columns): array
    {
        $columns[$sdk->name] = $this->matcher->column($this->items, $sdk, TokenIndex::fromSdk($sdk));

        return $this->gapFinder->find($this->items, $columns, $sdk->name);
    }

    private function isGap(array $gaps, SpecItem $item): bool
    {
        foreach ($gaps as $gap) {
            if ($gap->concerns($item)) {
                return true;
            }
        }

        return false;
    }
}
