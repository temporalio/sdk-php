<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SortedKeysWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();
        $names = ['b' => 1, 'c' => 2, 'a' => 3];
        uksort($names, static fn(string $first, string $second): int => $second === 'a' ? 1 : -1);
        yield $shop->label();

        return $names['a'] > 1 ? 'yes' : 'no';
    }
}
