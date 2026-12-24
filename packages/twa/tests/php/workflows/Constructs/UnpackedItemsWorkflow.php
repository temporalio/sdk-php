<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnpackedItemsWorkflow
{
    #[WorkflowMethod('UnpackedItems')]
    public function run(string $text)
    {
        yield Workflow::timer(1);
        $items = [1, 2];
        $items[] = 3;
        $words = explode(',', $text);

        return [self::sum(...$items), self::sum(4, ...$items), self::first(...$items), self::last('a', ...$words), array_merge(...array_map(fn(string $word) => [$word], $words))];
    }

    private static function sum(int ...$items): int
    {
        $sum = 0;
        foreach ($items as $item) {
            $sum += $item;
        }

        return $sum;
    }

    private static function first(int $first, int $second = 0, int $third = 0): int
    {
        return $first;
    }

    private static function last(string $first, string ...$others): array
    {
        return $others;
    }
}
