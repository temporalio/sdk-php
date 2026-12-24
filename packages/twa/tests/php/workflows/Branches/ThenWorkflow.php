<?php

declare(strict_types=1);

namespace App\Branches;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ThenWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $shop = Shop::activities();

        return yield $shop->price()->then(fn(float $price): string => $price > 99.5 ? 'high' : 'low');
    }
}
